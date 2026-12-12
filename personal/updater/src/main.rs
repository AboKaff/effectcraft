//! محدّث EffectCraft: Abdullah's updater for his personal EffectCraft build.
//!
//! Shows the newest official EffectCraft release, the newest personal build (GitHub Actions on
//! AboKaff/effectcraft) and what is installed; installs a build after the user agrees, verified
//! against SHA256SUMS.txt. `--background` (at Windows sign-in) checks quietly and opens the window
//! only when a new build is ready.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod changes;
mod install;
mod net;
mod notes;
mod notes_ui;
mod text;

use notes_ui::NotesUi;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Vec2};
use std::sync::mpsc::{Receiver, Sender, channel};
use text::{ar, styled, wrapped};

pub const BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x19);
pub const CARD: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x24);
pub const LINE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x33);
pub const FG: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xec);
pub const DIM: Color32 = Color32::from_rgb(0x8d, 0x8d, 0x98);
pub const ACCENT: Color32 = Color32::from_rgb(0x5b, 0x8d, 0xef);
pub const GOOD: Color32 = Color32::from_rgb(0x4a, 0xd6, 0x80);
pub const WARN: Color32 = Color32::from_rgb(0xf5, 0xb0, 0x41);
pub const BAD: Color32 = Color32::from_rgb(0xef, 0x5b, 0x5b);

enum Msg {
    Checked(Box<net::Remote>),
    Progress(f32, String),
    Installed(Result<String, String>),
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Status,
    DevNotes,
    Log,
    Changes,
}

pub struct App {
    state: install::State,
    remote: Option<net::Remote>,
    checking: bool,
    busy: Option<(f32, String)>,
    pub message: Option<(Color32, String)>,
    confirm_close: bool,
    tab: Tab,
    notes_md: String,
    pub notes: changes::Notes,
    pub nui: NotesUi,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

enum Status {
    Unknown,
    Error(String),
    Ready(String),
    Building,
    Failed(String),
    Waiting(String),
    UpToDate,
    NothingYet,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, first: Option<net::Remote>) -> Self {
        setup(&cc.egui_ctx);
        let (tx, rx) = channel();
        let mut app = App {
            state: install::load(),
            remote: None,
            checking: false,
            busy: None,
            message: None,
            confirm_close: false,
            tab: Tab::Status,
            notes_md: notes::BUNDLED.to_owned(),
            notes: changes::Notes::load(),
            nui: NotesUi::default(),
            tx,
            rx,
        };
        match first {
            Some(r) => app.got(r),
            None => app.check(&cc.egui_ctx),
        }
        if std::env::args().any(|a| a == "--notes") {
            app.tab = Tab::DevNotes;
        }
        #[cfg(debug_assertions)]
        match std::env::var("EFFECTCRAFT_UPDATER_TAB").as_deref() {
            Ok("notes") => app.tab = Tab::DevNotes,
            Ok("log") => app.tab = Tab::Log,
            Ok("changes") => app.tab = Tab::Changes,
            _ => {}
        }
        app
    }

    fn check(&mut self, ctx: &egui::Context) {
        if self.checking {
            return;
        }
        self.checking = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Checked(Box::new(net::check())));
            ctx.request_repaint();
        });
    }

    fn got(&mut self, r: net::Remote) {
        self.checking = false;
        if let Some(md) = r.build.as_ref().and_then(|b| b.notes.clone()) {
            self.notes_md = md;
        }
        self.remote = Some(r);
    }

    fn status(&self) -> Status {
        let Some(r) = &self.remote else { return Status::Unknown };
        if let Some(net::Run::Failed { url }) = &r.run {
            return Status::Failed(url.clone());
        }
        if let Some(b) = &r.build
            && self.state.installed.as_deref() != Some(b.tag.as_str())
        {
            return Status::Ready(b.tag.clone());
        }
        if r.run == Some(net::Run::Running) {
            return Status::Building;
        }
        let built_on = r.build.as_ref().map(|b| b.info.as_ref().map_or(b.tag.clone(), |i| i.upstream.clone()));
        if let (Some(o), Some(b)) = (&r.official, &built_on)
            && net::version(o) > net::version(b)
        {
            return Status::Waiting(o.clone());
        }
        if let Some(e) = &r.error
            && r.build.is_none()
        {
            return Status::Error(e.clone());
        }
        if r.build.is_none() {
            return Status::NothingYet;
        }
        Status::UpToDate
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let Some(b) = self.remote.as_ref().and_then(|r| r.build.clone()) else { return };
        if install::app_running() {
            self.confirm_close = true;
            return;
        }
        self.busy = Some((0.0, "يجهّز التحميل…".into()));
        self.message = None;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = do_install(&b, &tx, &ctx);
            let _ = tx.send(Msg::Installed(r.map(|_| b.tag.clone())));
            ctx.request_repaint();
        });
    }
}

fn do_install(b: &net::Build, tx: &Sender<Msg>, ctx: &egui::Context) -> Result<(), String> {
    let sums = net::text(&b.sums_url)?;
    let want = install::expected_sum(&sums, net::ZIP).ok_or("SHA256SUMS.txt لا يذكر ملف النسخة")?;
    let tmp = std::env::temp_dir().join(format!("{}-{}", b.tag, net::ZIP));
    net::download(&b.zip_url, &tmp, |done, total| {
        let f = if total > 0 { done as f32 / total as f32 } else { 0.0 };
        let _ = tx.send(Msg::Progress(f * 0.85, format!("يحمّل… {} / {} م.ب", done / 1_048_576, total / 1_048_576)));
        ctx.request_repaint();
    })?;
    let _ = tx.send(Msg::Progress(0.88, "يتحقق من سلامة الملف…".into()));
    ctx.request_repaint();
    let got = install::sha256_file(&tmp)?;
    if got != want {
        let _ = std::fs::remove_file(&tmp);
        return Err("الملف المحمّل لا يطابق البصمة (SHA-256)، لم يُثبَّت شيء".into());
    }
    let _ = tx.send(Msg::Progress(0.93, "يثبّت…".into()));
    ctx.request_repaint();
    install::unpack(&tmp)?;
    let _ = std::fs::remove_file(&tmp);
    let _ = install::shortcuts();
    Ok(())
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Checked(r) => self.got(*r),
                Msg::Progress(f, s) => self.busy = Some((f, s)),
                Msg::Installed(Ok(tag)) => {
                    self.busy = None;
                    self.state.installed = Some(tag.clone());
                    self.state.info = self.remote.as_ref().and_then(|r| r.build.as_ref()).and_then(|b| b.info.clone());
                    self.state.later = None;
                    install::save(&self.state);
                    self.message = Some((GOOD, format!("تم تثبيت {tag}")));
                }
                Msg::Installed(Err(e)) => {
                    self.busy = None;
                    self.message = Some((BAD, format!("فشل التثبيت: {e}")));
                }
            }
        }

        egui::Panel::top("head").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(18, 14))).show(root, |ui| {
            rtl(ui, |ui| {
                ui.label(styled("محدّث EffectCraft", 22.0, FG, false));
                ui.add_space(8.0);
                ui.label(styled("نسخة عبدالله", 13.0, DIM, false));
            });
            ui.add_space(10.0);
            rtl(ui, |ui| {
                for (t, label) in [(Tab::Status, "الحالة"), (Tab::DevNotes, "ملاحظات التطوير"), (Tab::Log, "سجل التحديثات"), (Tab::Changes, "تعديلاتي")]
                {
                    let on = self.tab == t;
                    let b = egui::Button::new(styled(label, 15.0, if on { FG } else { DIM }, false))
                        .fill(if on { CARD } else { Color32::TRANSPARENT })
                        .stroke(if on { Stroke::new(1.0, LINE) } else { Stroke::NONE })
                        .corner_radius(CornerRadius::same(8));
                    if ui.add(b).clicked() {
                        self.tab = t;
                    }
                }
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(18, 6))).show(root, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Status => self.status_tab(ui, ctx),
                Tab::DevNotes => self.dev_notes_tab(ui, ctx),
                Tab::Log => log_tab(ui, &self.notes_md),
                Tab::Changes => self.changes_tab(ui),
            });
        });

        if self.confirm_close {
            egui::Window::new(ar("EffectCraft مفتوح")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                rtl_label(ui, "أغلق EffectCraft قبل التثبيت (احفظ عملك أولاً).", FG);
                ui.add_space(8.0);
                rtl(ui, |ui| {
                    if ui.button(ar("أغلقه وثبّت")).clicked() {
                        install::close_app();
                        std::thread::sleep(std::time::Duration::from_millis(1200));
                        self.confirm_close = false;
                        self.start_install(ctx);
                    }
                    if ui.button(ar("أغلقته بنفسي")).clicked() {
                        self.confirm_close = false;
                        self.start_install(ctx);
                    }
                    if ui.button(ar("إلغاء")).clicked() {
                        self.confirm_close = false;
                    }
                });
            });
        }
    }
}

impl App {
    fn status_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let r = self.remote.clone().unwrap_or_default();
        card(ui, |ui| {
            row(ui, "آخر نسخة رسمية", r.official.as_deref().unwrap_or("…"));
            row(ui, "آخر نسخة مبنية لك", r.build.as_ref().map_or("—", |b| b.tag.as_str()));
            row(ui, "المثبّتة على جهازك", self.state.installed.as_deref().unwrap_or("لا شيء بعد"));
        });
        ui.add_space(10.0);

        let st = self.status();
        let (color, msg, hint) = match &st {
            Status::Unknown => (DIM, "يتحقق…".to_string(), None),
            Status::Error(e) => (BAD, format!("تعذّر الاتصال بـ GitHub: {e}"), None),
            Status::Ready(t) => (ACCENT, format!("تحديث جاهز: {t}"), Some("اضغط «ثبّت التحديث» عندما تريد.")),
            Status::Building => (WARN, "يتم بناء نسختك الآن على GitHub…".into(), Some("يأخذ البناء عادةً ساعة تقريباً.")),
            Status::Failed(_) => (BAD, "تعذّر دمج تعديلاتك مع آخر نسخة رسمية".into(), Some("اكتب لـ Claude: «حدّثت البرنامج»")),
            Status::Waiting(o) => (WARN, format!("صدرت نسخة رسمية جديدة {o}"), Some("ستُبنى نسختك منها تلقائياً خلال اليوم.")),
            Status::UpToDate => (GOOD, "نسختك محدّثة".into(), None),
            Status::NothingYet => (DIM, "لا توجد نسخة مبنية بعد".into(), Some("يظهر أول بناء بعد تشغيل البناء على GitHub.")),
        };
        card(ui, |ui| {
            rtl(ui, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.0, color);
                ui.label(styled(&msg, 16.0, FG, false));
            });
            if let Some(h) = hint {
                rtl_label(ui, h, DIM);
            }
            if let Status::Failed(url) = &st {
                rtl(ui, |ui| ui.hyperlink_to(styled("سجل البناء", 15.0, ACCENT, false), url));
            }
        });

        // The developers may have added one of Abdullah's changes themselves.
        let overlap = r.build.as_ref().and_then(|b| b.info.as_ref()).map(|i| i.overlap.clone()).unwrap_or_default();
        if !overlap.is_empty() {
            ui.add_space(10.0);
            card(ui, |ui| {
                rtl(ui, |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 5.0, WARN);
                    ui.label(styled("قد يكون المطوّرون أضافوا رسمياً ما يشبه تعديلك", 16.0, FG, false));
                });
                for o in &overlap {
                    bullet(ui, o);
                }
                rtl_label(ui, "اكتب لـ Claude: «حدّثت البرنامج» ليقارن معك ويقرّر: نُبقي تعديلك أم نعتمد الرسمي.", DIM);
            });
        }

        if let Some((f, s)) = &self.busy {
            ui.add_space(10.0);
            ui.add(egui::ProgressBar::new(*f).fill(ACCENT).desired_height(8.0));
            rtl_label(ui, s, DIM);
        }
        if let Some((c, m)) = &self.message {
            ui.add_space(6.0);
            rtl_label(ui, m, *c);
        }

        ui.add_space(14.0);
        let idle = self.busy.is_none();
        rtl(ui, |ui| {
            if matches!(st, Status::Ready(_)) {
                let b = egui::Button::new(styled("ثبّت التحديث", 15.0, Color32::WHITE, false))
                    .fill(ACCENT)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(130.0, 34.0));
                if ui.add_enabled(idle, b).clicked() {
                    self.start_install(ctx);
                }
                if ui.add_enabled(idle, pill("لاحقاً")).clicked() {
                    self.state.later = self.remote.as_ref().and_then(|r| r.build.as_ref()).map(|b| b.tag.clone());
                    install::save(&self.state);
                    self.message = Some((DIM, "لن أذكّرك بهذه النسخة عند بدء التشغيل.".into()));
                }
            }
            if install::app_path().exists()
                && ui.add_enabled(idle, pill("تشغيل EffectCraft")).clicked()
                && let Err(e) = install::launch_app()
            {
                self.message = Some((BAD, format!("تعذّر التشغيل: {e}")));
            }
            if ui.add_enabled(idle && !self.checking, pill(if self.checking { "يتحقق…" } else { "تحقّق الآن" })).clicked() {
                self.check(ctx);
            }
        });

        ui.add_space(16.0);
        rtl(ui, |ui| {
            let mut on = self.state.autostart;
            if ui.checkbox(&mut on, "").changed() {
                match install::set_autostart(on) {
                    Ok(()) => {
                        self.state.autostart = on;
                        install::save(&self.state);
                    }
                    Err(e) => self.message = Some((BAD, format!("تعذّر ضبط التشغيل التلقائي: {e}"))),
                }
            }
            ui.label(styled("تحقّق عند تشغيل Windows، وأخبرني فقط إذا وُجد تحديث", 15.0, DIM, false));
        });
        ui.add_space(8.0);
        rtl(ui, |ui| {
            ui.hyperlink_to(styled("صفحة نسخك على GitHub", 15.0, ACCENT, false), format!("https://github.com/{}/releases", net::FORK));
            ui.label(RichText::new("·").color(DIM));
            ui.hyperlink_to(styled("النسخ الرسمية", 15.0, ACCENT, false), format!("https://github.com/{}/releases", net::OFFICIAL));
        });
        ui.add_space(4.0);
        rtl_label(ui, &format!("مكان التثبيت: {}", install::install_dir().display()), DIM);
    }

    fn changes_tab(&self, ui: &mut egui::Ui) {
        let info = self.remote.as_ref().and_then(|r| r.build.as_ref()).and_then(|b| b.info.clone()).or_else(|| self.state.info.clone());
        let Some(info) = info else {
            rtl_label(ui, "لا توجد معلومات عن تعديلاتك قبل أول بناء.", DIM);
            return;
        };
        card(ui, |ui| {
            row(ui, "مبنية على النسخة الرسمية", &info.upstream);
            row(ui, "النسخة", &info.release);
            if let Some(b) = self.remote.as_ref().and_then(|r| r.build.as_ref()) {
                rtl(ui, |ui| ui.hyperlink_to(styled("صفحة هذه النسخة على GitHub", 15.0, ACCENT, false), &b.page));
            }
        });
        ui.add_space(10.0);
        rtl_label(ui, "التعديلات الموجودة فيها:", FG);
        ui.add_space(4.0);
        for c in &info.personal {
            let c = c.trim_start_matches("personal:").trim();
            bullet(ui, c);
        }
        if !info.overlap.is_empty() {
            ui.add_space(10.0);
            rtl_label(ui, "قد تكون النسخة الرسمية أضافت ما يشبه:", WARN);
            for o in &info.overlap {
                bullet(ui, o);
            }
        }
    }
}

fn log_tab(ui: &mut egui::Ui, md: &str) {
    for line in notes::parse(md) {
        match line {
            notes::Line::Version(v) => {
                ui.add_space(12.0);
                rtl(ui, |ui| {
                    ui.label(styled(&v, 18.0, FG, false));
                });
                ui.separator();
            }
            notes::Line::Section(s) => {
                let color = match s.as_str() {
                    "الجديد" => GOOD,
                    "الإصلاحات" => ACCENT,
                    "يحدث الآن" => WARN,
                    _ => DIM,
                };
                ui.add_space(6.0);
                rtl(ui, |ui| {
                    egui::Frame::new().fill(color.linear_multiply(0.18)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(8, 2)).show(
                        ui,
                        |ui| {
                            ui.label(styled(&s, 15.0, color, false));
                        },
                    );
                });
            }
            notes::Line::Point(p) => bullet(ui, &p),
            notes::Line::Text(t) => rtl_label(ui, &t, DIM),
        }
    }
}

/// A right-to-left row as tall as its contents (like `ui.horizontal`, mirrored).
pub fn rtl<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), h), Layout::right_to_left(Align::Center), add)
}

pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

fn row(ui: &mut egui::Ui, key: &str, value: &str) {
    rtl(ui, |ui| {
        ui.label(styled(key, 15.0, DIM, false));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(styled(value, 14.0, FG, !value.chars().any(|c| c > '\u{05FF}')));
        });
    });
}

fn rtl_label(ui: &mut egui::Ui, s: &str, c: Color32) {
    let w = ui.available_width();
    ui.with_layout(Layout::top_down(Align::Max), |ui| {
        ui.add(egui::Label::new(wrapped(s, 15.0, c, w)).wrap_mode(egui::TextWrapMode::Extend));
    });
}

fn bullet(ui: &mut egui::Ui, s: &str) {
    let w = ui.available_width() - 24.0;
    ui.with_layout(Layout::top_down(Align::Max), |ui| {
        ui.horizontal_top(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.label(RichText::new("•").color(ACCENT));
                ui.add(egui::Label::new(wrapped(s, 15.0, FG, w)).wrap_mode(egui::TextWrapMode::Extend));
            });
        });
    });
}

fn pill(s: &str) -> egui::Button<'static> {
    egui::Button::new(styled(s, 15.0, FG, false)).fill(CARD).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(8)).min_size(Vec2::new(0.0, 34.0))
}

/// Dark theme and a Windows font that has Arabic presentation forms.
fn setup(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x31);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 6.0);
    });

    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = arabic_font() {
        fonts.font_data.insert("arabic".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            if let Some(list) = fonts.families.get_mut(&fam) {
                if fam == egui::FontFamily::Proportional {
                    list.insert(0, "arabic".into());
                } else {
                    list.push("arabic".into());
                }
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn arabic_font() -> Option<Vec<u8>> {
    use ab_glyph::Font;
    let windir = std::env::var_os("SystemRoot").map_or_else(|| std::path::PathBuf::from(r"C:\Windows"), std::path::PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(|l| std::path::PathBuf::from(l).join(r"Microsoft\Windows\Fonts"));
    let mut candidates = Vec::new();
    for name in ["Tajawal-Regular.ttf", "segoeui.ttf", "tahoma.ttf", "arial.ttf"] {
        if let Some(l) = &local {
            candidates.push(l.join(name));
        }
        candidates.push(windir.join("Fonts").join(name));
    }
    if let Some(p) = std::env::var_os("EFFECTCRAFT_UPDATER_FONT") {
        candidates.insert(0, p.into());
    }
    candidates.into_iter().find_map(|p| {
        let bytes = std::fs::read(p).ok()?;
        // Needs Arabic letters (egui shapes them with the font's own tables).
        let ok = ab_glyph::FontRef::try_from_slice(&bytes).is_ok_and(|f| f.glyph_id('\u{0644}').0 != 0 && f.glyph_id('\u{0647}').0 != 0);
        ok.then_some(bytes)
    })
}

fn main() -> eframe::Result {
    install::clean_old();
    install::sync_scripts();
    let background = std::env::args().any(|a| a == "--background");
    let mut first = None;
    #[cfg(debug_assertions)]
    if std::env::var_os("EFFECTCRAFT_UPDATER_DEMO").is_some() {
        first = Some(demo());
    }
    if background {
        // Quiet check: open the window only for a new build the user hasn't put off.
        let r = net::check();
        let state = install::load();
        let fresh = r.build.as_ref().is_some_and(|b| state.installed.as_deref() != Some(&b.tag) && state.later.as_deref() != Some(&b.tag));
        if !fresh {
            return Ok(());
        }
        first = Some(r);
    }
    let icon = egui::IconData::default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("محدّث EffectCraft")
            .with_inner_size([560.0, 600.0])
            .with_min_inner_size([460.0, 420.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("effectcraft-updater", options, Box::new(move |cc| Ok(Box::new(App::new(cc, first)))))
}

/// Made-up answers for looking at the window without GitHub (debug builds only).
#[cfg(debug_assertions)]
fn demo() -> net::Remote {
    net::Remote {
        official: Some("v0.27.0".into()),
        build: Some(net::Build {
            tag: "v0.27.0-abdullah.1a2b3c4".into(),
            page: "https://github.com/AboKaff/effectcraft/releases".into(),
            zip_url: String::new(),
            sums_url: String::new(),
            info: Some(net::BuildInfo {
                upstream: "v0.27.0".into(),
                release: "v0.27.0-abdullah.1a2b3c4".into(),
                commit: String::new(),
                personal: vec!["personal: add PERSONAL.md and the Ease Lab panel".into(), "personal: updater and daily build".into()],
                overlap: vec!["لون الأزرار (Accent Color)".into()],
            }),
            notes: None,
        }),
        run: Some(net::Run::Done),
        error: None,
    }
}
