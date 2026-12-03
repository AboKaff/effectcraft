//! The «ملاحظات التطوير» tab: write problems, ideas and edits for EffectCraft, mark them in
//! progress or done, and copy them into a chat with Claude.

use eframe::egui::{self, Align, Color32, CornerRadius, Key, KeyboardShortcut, Layout, Modifiers, Sense, Stroke, Vec2};

use crate::changes::{self, Cat, Note};
use crate::text::{styled, wrapped};
use crate::{ACCENT, App, BAD, CARD, DIM, FG, GOOD, LINE, WARN, card, rtl};

#[derive(Default)]
pub struct NotesUi {
    filter: Option<Cat>,
    cat: Option<Cat>,
    high: bool,
    draft: String,
    search: String,
    hide_done: bool,
    editing: Option<(u64, String)>,
    copy_open: bool,
    copy_all: bool,
    toast: Option<Toast>,
    focus_draft: bool,
}

struct Toast {
    text: String,
    until: f64,
    undo: Option<Undo>,
}

enum Undo {
    Delete(usize, Note),
    Done(u64),
}

enum Act {
    Done(u64),
    Doing(u64),
    High(u64),
    Edit(u64),
    SaveEdit,
    CancelEdit,
    Move(u64, Cat),
    Copy(u64),
    Delete(u64),
}

fn cat_color(c: Cat) -> Color32 {
    match c {
        Cat::Problem => BAD,
        Cat::Idea => WARN,
        Cat::Edit => ACCENT,
    }
}

fn chip(text: &str, color: Color32, on: bool) -> egui::Button<'static> {
    egui::Button::new(styled(text, 14.0, if on { FG } else { DIM }, false))
        .fill(if on { color.linear_multiply(0.22) } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0, if on { color } else { LINE }))
        .corner_radius(CornerRadius::same(14))
}

fn small(text: &str, color: Color32) -> egui::Label {
    egui::Label::new(styled(text, 12.5, color, false))
}

/// A round check box drawn by hand (no font needed for the tick).
fn check(ui: &mut egui::Ui, done: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let p = ui.painter();
    let c = rect.center();
    let hover = resp.hovered();
    if done {
        p.circle_filled(c, 10.0, GOOD);
    } else {
        p.circle_stroke(c, 9.5, Stroke::new(1.5, if hover { GOOD } else { DIM }));
    }
    if done || hover {
        let col = if done { Color32::from_rgb(0x10, 0x30, 0x1c) } else { GOOD };
        p.line_segment([c + Vec2::new(-4.5, 0.5), c + Vec2::new(-1.2, 3.8)], Stroke::new(2.0, col));
        p.line_segment([c + Vec2::new(-1.2, 3.8), c + Vec2::new(5.0, -3.5)], Stroke::new(2.0, col));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl App {
    fn save_notes(&mut self) {
        if let Err(e) = self.notes.save() {
            self.message = Some((BAD, format!("تعذّر حفظ الملاحظات: {e}")));
        }
    }

    fn toast(&mut self, ctx: &egui::Context, text: &str, undo: Option<Undo>) {
        let until = ctx.input(|i| i.time) + if undo.is_some() { 6.0 } else { 3.0 };
        self.nui.toast = Some(Toast { text: text.to_owned(), until, undo });
    }

    fn add_note(&mut self) -> bool {
        let cat = self.nui.cat.or(self.nui.filter).unwrap_or(Cat::Edit);
        if self.notes.add(cat, &self.nui.draft, self.nui.high).is_none() {
            return false;
        }
        self.nui.draft.clear();
        self.nui.high = false;
        self.save_notes();
        true
    }

    pub fn dev_notes_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let open_n = self.notes.notes.iter().filter(|n| !n.done).count();
        let doing_n = self.notes.notes.iter().filter(|n| !n.done && n.doing).count();
        let done_n = self.notes.notes.len() - open_n;
        let summary = if self.notes.notes.is_empty() {
            "مشكلات وأفكار وتعديلات تريدها في EffectCraft".to_owned()
        } else {
            format!("{open_n} مفتوحة، {doing_n} قيد الإنجاز، {done_n} منجزة")
        };

        rtl(ui, |ui| {
            ui.label(styled("ملاحظات التطوير", 20.0, FG, false));
            ui.add_space(4.0);
            ui.add(small(&summary, DIM));
        });
        ui.add_space(4.0);
        rtl(ui, |ui| {
            let copy = egui::Button::new(styled("نسخ الملاحظات", 15.0, Color32::WHITE, false))
                .fill(ACCENT)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(0.0, 32.0));
            if ui.add_enabled(!self.notes.notes.is_empty(), copy).clicked() {
                self.nui.copy_all = open_n == 0;
                self.nui.copy_open = true;
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.nui.search)
                    .hint_text(styled("ابحث في الملاحظات", 14.0, DIM, false))
                    .align(egui::Align2::RIGHT_TOP)
                    .desired_width(200.0),
            );
        });
        ui.add_space(8.0);

        // Filter
        rtl(ui, |ui| {
            let count = |c: Option<Cat>| self.notes.notes.iter().filter(|n| !n.done && c.is_none_or(|c| n.cat == c)).count();
            let mut items = vec![(None, "الكل".to_owned())];
            for c in Cat::ALL {
                items.push((Some(c), c.plural().replace("الأفكار الجديدة", "الأفكار")));
            }
            for (f, label) in items {
                let n = count(f);
                let text = if n > 0 { format!("{label} {n}") } else { label };
                let color = f.map_or(FG, cat_color);
                if ui.add(chip(&text, color, self.nui.filter == f)).clicked() {
                    self.nui.filter = f;
                    self.nui.cat = None;
                }
            }
        });
        ui.add_space(6.0);

        // Composer
        let cat = self.nui.cat.or(self.nui.filter).unwrap_or(Cat::Edit);
        let mut add = false;
        card(ui, |ui| {
            rtl(ui, |ui| {
                for c in Cat::ALL {
                    if ui.add(chip(c.label(), cat_color(c), cat == c)).clicked() {
                        self.nui.cat = Some(c);
                    }
                }
            });
            ui.add_space(4.0);
            let r = ui.add(
                egui::TextEdit::multiline(&mut self.nui.draft)
                    .hint_text(styled(cat.hint(), 15.0, DIM, false))
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .align(egui::Align2::RIGHT_TOP)
                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
            );
            if self.nui.focus_draft {
                r.request_focus();
                self.nui.focus_draft = false;
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) {
                add = true;
            }
            ui.add_space(4.0);
            rtl(ui, |ui| {
                let b = egui::Button::new(styled("أضف ملاحظة", 15.0, Color32::WHITE, false)).fill(ACCENT).corner_radius(CornerRadius::same(8));
                if ui.add(b).clicked() {
                    add = true;
                }
                if ui.add(chip("أولوية عالية", BAD, self.nui.high)).clicked() {
                    self.nui.high = !self.nui.high;
                }
                ui.add(small("Enter للإضافة، Shift+Enter لسطر جديد", DIM));
            });
        });
        if add && self.add_note() {
            self.nui.focus_draft = true;
        }
        ui.add_space(10.0);

        // Lists
        let q = self.nui.search.trim().to_lowercase();
        let keep = |n: &&Note| self.nui.filter.is_none_or(|f| n.cat == f) && (q.is_empty() || n.text.to_lowercase().contains(&q));
        let open: Vec<Note> = self.notes.open_sorted().into_iter().filter(keep).cloned().collect();
        let done: Vec<Note> = self.notes.done_sorted().into_iter().filter(keep).cloned().collect();
        let mut acts = Vec::new();

        if self.notes.notes.is_empty() {
            card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(styled("لا توجد ملاحظات بعد", 17.0, FG, false));
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(wrapped(
                        "اكتب المشكلات التي تلاحظها، والأفكار لميزات جديدة، والتعديلات التي تريدها. وعندما تكون جاهزاً، انسخها إلى شات مع Claude لتُنفَّذ.",
                        14.0,
                        DIM,
                        ui.available_width(),
                    )));
                });
            });
        } else if open.is_empty() {
            rtl(ui, |ui| ui.add(small(if q.is_empty() && self.nui.filter.is_none() { "كل شيء أُنجز." } else { "لا توجد ملاحظات مفتوحة هنا." }, DIM)));
        }
        for n in &open {
            self.note_row(ui, n, &mut acts);
        }
        if !done.is_empty() {
            ui.add_space(10.0);
            rtl(ui, |ui| {
                let label = format!("{} منجزة ({})", if self.nui.hide_done { "◂" } else { "▾" }, done.len());
                if ui.add(egui::Button::new(styled(&label, 14.0, DIM, false)).frame(false)).clicked() {
                    self.nui.hide_done = !self.nui.hide_done;
                }
            });
            if !self.nui.hide_done {
                for n in &done {
                    self.note_row(ui, n, &mut acts);
                }
            }
        }
        for a in acts {
            self.apply(a, ctx);
        }

        // Toast
        let now = ctx.input(|i| i.time);
        if let Some(t) = &self.nui.toast
            && now > t.until
        {
            self.nui.toast = None;
        }
        if let Some(t) = &self.nui.toast {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((t.until - now).max(0.1)));
            let text = t.text.clone();
            let has_undo = t.undo.is_some();
            egui::Area::new(egui::Id::unique("ec-toast")).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -18.0)).show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x2a, 0x2a, 0x31))
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if has_undo
                                && ui.add(egui::Button::new(styled("تراجع", 14.0, ACCENT, false)).frame(false)).clicked()
                                && let Some(Toast { undo: Some(u), .. }) = self.nui.toast.take()
                            {
                                match u {
                                    Undo::Delete(i, n) => {
                                        let i = i.min(self.notes.notes.len());
                                        self.notes.notes.insert(i, n);
                                    }
                                    Undo::Done(id) => {
                                        if let Some(n) = self.notes.get_mut(id) {
                                            n.done = false;
                                            n.done_at = None;
                                        }
                                    }
                                }
                                self.save_notes();
                            }
                            ui.label(styled(&text, 14.0, FG, false));
                        });
                    });
            });
        }

        if self.nui.copy_open {
            self.copy_dialog(ctx);
        }
    }

    fn note_row(&mut self, ui: &mut egui::Ui, n: &Note, acts: &mut Vec<Act>) {
        let editing = self.nui.editing.as_ref().is_some_and(|(id, _)| *id == n.id);
        egui::Frame::new()
            .fill(if n.done { CARD.linear_multiply(0.7) } else { CARD })
            .stroke(Stroke::new(1.0, if n.high && !n.done { BAD.linear_multiply(0.6) } else { LINE }))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if editing {
                    if let Some((_, text)) = &mut self.nui.editing {
                        ui.add(egui::TextEdit::multiline(text).desired_rows(3).desired_width(f32::INFINITY).align(egui::Align2::RIGHT_TOP));
                    }
                    rtl(ui, |ui| {
                        if ui.add(egui::Button::new(styled("حفظ", 14.0, Color32::WHITE, false)).fill(ACCENT)).clicked() {
                            acts.push(Act::SaveEdit);
                        }
                        if ui.button(styled("إلغاء", 14.0, FG, false)).clicked() {
                            acts.push(Act::CancelEdit);
                        }
                    });
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if check(ui, n.done).on_hover_text(styled(if n.done { "أرجعها غير منجزة" } else { "علّمها منجزة" }, 13.0, FG, false)).clicked()
                    {
                        acts.push(Act::Done(n.id));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        ui.menu_button(styled("•••", 13.0, DIM, false), |ui| {
                            let item = |ui: &mut egui::Ui, t: &str| ui.add(egui::Button::new(styled(t, 14.0, FG, false)).frame(false)).clicked();
                            if item(ui, "تعديل") {
                                acts.push(Act::Edit(n.id));
                                ui.close();
                            }
                            if item(ui, if n.high { "إزالة الأولوية العالية" } else { "أولوية عالية" }) {
                                acts.push(Act::High(n.id));
                                ui.close();
                            }
                            if !n.done && item(ui, if n.doing { "اجعلها «لم يُنجز»" } else { "اجعلها «قيد الإنجاز»" }) {
                                acts.push(Act::Doing(n.id));
                                ui.close();
                            }
                            ui.separator();
                            for c in Cat::ALL.into_iter().filter(|c| *c != n.cat) {
                                if item(ui, &format!("انقلها إلى {}", c.plural())) {
                                    acts.push(Act::Move(n.id, c));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if item(ui, "انسخ هذه الملاحظة") {
                                acts.push(Act::Copy(n.id));
                                ui.close();
                            }
                            if ui.add(egui::Button::new(styled("حذف", 14.0, BAD, false)).frame(false)).clicked() {
                                acts.push(Act::Delete(n.id));
                                ui.close();
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            let w = ui.available_width();
                            ui.add(egui::Label::new(wrapped(&n.text, 15.0, if n.done { DIM } else { FG }, w)));
                        });
                    });
                });
                ui.add_space(2.0);
                rtl(ui, |ui| {
                    ui.add_space(30.0);
                    let c = cat_color(n.cat);
                    egui::Frame::new().fill(c.linear_multiply(0.18)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(7, 1)).show(
                        ui,
                        |ui| {
                            ui.add(small(n.cat.label(), c));
                        },
                    );
                    if !n.done {
                        let (t, col) = if n.doing { ("قيد الإنجاز", WARN) } else { ("لم يُنجز", DIM) };
                        if ui
                            .add(egui::Button::new(styled(t, 12.5, col, false)).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(6)))
                            .on_hover_text(styled("بدّل الحالة", 13.0, FG, false))
                            .clicked()
                        {
                            acts.push(Act::Doing(n.id));
                        }
                    }
                    if n.high && !n.done {
                        ui.add(small("أولوية عالية", BAD));
                    }
                    let when = match n.done_at {
                        Some(t) if n.done => format!("أُنجزت {}", changes::ago(t)),
                        _ => format!("أُضيفت {}", changes::ago(n.created)),
                    };
                    ui.add(small(&when, DIM)).on_hover_text(styled(&changes::date_ar(n.created), 13.0, FG, false));
                    if n.updated > n.created {
                        ui.add(small("عُدّلت", DIM));
                    }
                });
            });
        ui.add_space(6.0);
    }

    fn apply(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::Done(id) => {
                let mut now_done = false;
                if let Some(n) = self.notes.get_mut(id) {
                    n.done = !n.done;
                    n.done_at = n.done.then(changes::now);
                    now_done = n.done;
                }
                self.save_notes();
                if now_done {
                    self.toast(ctx, "نُقلت إلى المنجزة", Some(Undo::Done(id)));
                }
            }
            Act::Doing(id) => {
                if let Some(n) = self.notes.get_mut(id) {
                    n.doing = !n.doing;
                }
                self.save_notes();
            }
            Act::High(id) => {
                if let Some(n) = self.notes.get_mut(id) {
                    n.high = !n.high;
                }
                self.save_notes();
            }
            Act::Edit(id) => {
                let text = self.notes.notes.iter().find(|n| n.id == id).map(|n| n.text.clone()).unwrap_or_default();
                self.nui.editing = Some((id, text));
            }
            Act::SaveEdit => {
                if let Some((id, text)) = self.nui.editing.take() {
                    let text = text.trim().to_owned();
                    if let Some(n) = self.notes.get_mut(id)
                        && !text.is_empty()
                        && text != n.text
                    {
                        n.text = text;
                        n.updated = changes::now();
                    }
                    self.save_notes();
                }
            }
            Act::CancelEdit => self.nui.editing = None,
            Act::Move(id, c) => {
                if let Some(n) = self.notes.get_mut(id) {
                    n.cat = c;
                }
                self.save_notes();
            }
            Act::Copy(id) => {
                if let Some(n) = self.notes.notes.iter().find(|n| n.id == id) {
                    ctx.copy_text(n.text.clone());
                }
                self.toast(ctx, "نُسخت", None);
            }
            Act::Delete(id) => {
                if let Some(i) = self.notes.notes.iter().position(|n| n.id == id) {
                    let n = self.notes.notes.remove(i);
                    self.save_notes();
                    self.toast(ctx, "حُذفت الملاحظة", Some(Undo::Delete(i, n)));
                }
            }
        }
    }

    fn copy_dialog(&mut self, ctx: &egui::Context) {
        let open_n = self.notes.notes.iter().filter(|n| !n.done).count();
        let all_n = self.notes.notes.len();
        let mut close = false;
        egui::Window::new(styled("نسخ الملاحظات", 17.0, FG, false))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(380.0)
            .show(ctx, |ui| {
                rtl(ui, |ui| {
                    if ui.add(chip(&format!("غير المنجزة فقط {open_n}"), ACCENT, !self.nui.copy_all)).clicked() {
                        self.nui.copy_all = false;
                    }
                    if ui.add(chip(&format!("كل الملاحظات {all_n}"), ACCENT, self.nui.copy_all)).clicked() {
                        self.nui.copy_all = true;
                    }
                });
                ui.add_space(6.0);
                rtl(ui, |ui| {
                    ui.checkbox(&mut self.notes.copy_new_chat, "");
                    ui.label(styled("لشات جديد: أضف مقدمة تشرح المشروع والمطلوب", 14.0, FG, false));
                });
                rtl(ui, |ui| {
                    ui.checkbox(&mut self.notes.copy_mark_doing, "");
                    ui.label(styled("اجعل الملاحظات المنسوخة «قيد الإنجاز»", 14.0, FG, false));
                });
                ui.add_space(4.0);
                let text = self.notes.copy_text(self.nui.copy_all, self.notes.copy_new_chat);
                ui.add(small(&format!("{} سطر", text.lines().count()), DIM));
                ui.add_space(8.0);
                rtl(ui, |ui| {
                    let b = egui::Button::new(styled("نسخ", 15.0, Color32::WHITE, false))
                        .fill(ACCENT)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(90.0, 32.0));
                    if ui.add(b).clicked() {
                        ctx.copy_text(text.clone());
                        if self.notes.copy_mark_doing {
                            for n in self.notes.notes.iter_mut().filter(|n| !n.done) {
                                n.doing = true;
                            }
                        }
                        close = true;
                        self.toast(ctx, "نُسخت. الصقها في شات مع Claude داخل مشروع EFFECT CRAFT", None);
                    }
                    if ui.button(styled("إلغاء", 14.0, FG, false)).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.nui.copy_open = false;
            self.save_notes();
        }
    }
}
