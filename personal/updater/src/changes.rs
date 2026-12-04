//! «ملاحظات التطوير»: problems, ideas and edits Abdullah wants in his EffectCraft, kept on this
//! computer and copied into a chat with Claude when he is ready (as Lyra's Change notes do).

use chrono::{DateTime, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cat {
    Problem,
    Idea,
    Edit,
}

impl Cat {
    pub const ALL: [Cat; 3] = [Cat::Problem, Cat::Idea, Cat::Edit];
    pub fn label(self) -> &'static str {
        match self {
            Cat::Problem => "مشكلة",
            Cat::Idea => "فكرة",
            Cat::Edit => "تعديل",
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Cat::Problem => "المشكلات",
            Cat::Idea => "الأفكار الجديدة",
            Cat::Edit => "التعديلات",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Cat::Problem => "اكتب مشكلة لاحظتها في EffectCraft…",
            Cat::Idea => "اكتب فكرة لميزة جديدة…",
            Cat::Edit => "اكتب تعديلاً تريده في EffectCraft…",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub cat: Cat,
    pub text: String,
    /// In progress (otherwise "not done").
    #[serde(default)]
    pub doing: bool,
    #[serde(default)]
    pub high: bool,
    #[serde(default)]
    pub done: bool,
    pub created: i64,
    #[serde(default)]
    pub updated: i64,
    #[serde(default)]
    pub done_at: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Notes {
    pub notes: Vec<Note>,
    /// Last choices in the copy dialog.
    #[serde(default)]
    pub copy_new_chat: bool,
    #[serde(default)]
    pub copy_mark_doing: bool,
}

pub fn now() -> i64 {
    Local::now().timestamp()
}

fn path() -> PathBuf {
    crate::install::install_dir().join("change-notes.json")
}

impl Notes {
    pub fn load() -> Notes {
        Self::load_from(&path())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&path())
    }

    fn load_from(p: &std::path::Path) -> Notes {
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save_to(&self, p: &std::path::Path) -> Result<(), String> {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = p.with_extension("json.tmp");
        let p = p.to_path_buf();
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
    }

    pub fn add(&mut self, cat: Cat, text: &str, high: bool) -> Option<u64> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let t = now();
        self.notes.push(Note { id, cat, text: text.to_owned(), doing: false, high, done: false, created: t, updated: t, done_at: None });
        Some(id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }

    /// Open notes first by priority, then in progress, then newest.
    pub fn open_sorted(&self) -> Vec<&Note> {
        let mut v: Vec<&Note> = self.notes.iter().filter(|n| !n.done).collect();
        v.sort_by(|a, b| b.high.cmp(&a.high).then(b.doing.cmp(&a.doing)).then(b.created.cmp(&a.created)));
        v
    }

    pub fn done_sorted(&self) -> Vec<&Note> {
        let mut v: Vec<&Note> = self.notes.iter().filter(|n| n.done).collect();
        v.sort_by_key(|n| std::cmp::Reverse(n.done_at));
        v
    }

    /// The text copied into a chat: the open notes grouped by kind; with `all`, the finished
    /// ones too (marked as not to be redone); with `new_chat`, an introduction first.
    pub fn copy_text(&self, all: bool, new_chat: bool) -> String {
        let mut l: Vec<String> = Vec::new();
        if new_chat {
            l.push(NEW_CHAT_INTRO.to_owned());
            l.push(String::new());
            l.push("─────────────".into());
            l.push(String::new());
        }
        l.push(format!("ملاحظات تطوير EffectCraft — نُسخت في {}", date_ar(now())));
        let open = self.open_sorted();
        let mut i = 0;
        for cat in Cat::ALL {
            let list: Vec<&&Note> = open.iter().filter(|n| n.cat == cat).collect();
            if list.is_empty() {
                continue;
            }
            l.push(String::new());
            l.push(format!("## {} ({})", cat.plural(), list.len()));
            for n in list {
                i += 1;
                let mut tags = vec![if n.doing { "[قيد الإنجاز]" } else { "[لم يُنجز]" }];
                if n.high {
                    tags.push("[أولوية عالية]");
                }
                l.push(format!("{i}. {} {}", tags.join(" "), n.text.replace('\n', "\n   ")));
                let edited = if n.updated > n.created { format!("، آخر تعديل: {}", date_ar(n.updated)) } else { String::new() };
                l.push(format!("   أُضيفت: {}{edited}", date_ar(n.created)));
            }
        }
        if open.is_empty() {
            l.push(String::new());
            l.push("لا توجد ملاحظات مفتوحة.".into());
        } else {
            // Every change to make comes with the speed question, before the work and after the build.
            l.push(String::new());
            l.push("## السرعة: قبل البناء وبعده".into());
            l.push(SPEED_ASK.into());
        }
        if all {
            let done = self.done_sorted();
            if !done.is_empty() {
                l.push(String::new());
                l.push(format!("## تم إنجازها ({}) — للعلم فقط، لا تعيد تنفيذها", done.len()));
                for n in done.iter().rev() {
                    let when = n.done_at.map(date_ar).unwrap_or_default();
                    l.push(format!("- [{}] {} (أُنجزت: {when})", n.cat.plural(), n.text.replace('\n', " ")));
                }
            }
        }
        l.join("\n")
    }
}

pub const NEW_CHAT_INTRO: &str = "مرحباً، أعمل على نسختي الشخصية من برنامج EffectCraft، وأريد منك تنفيذ الملاحظات المكتوبة في الأسفل.

عن المشروع:
- EffectCraft برنامج موشن جرافيك مفتوح المصدر (مثل After Effects) مكتوب بلغة Rust: https://github.com/storytold/effectcraft
- نسختي في الفورك AboKaff/effectcraft: فرع main مرآة نظيفة للأصل، وفرع abdullah فيه تعديلاتي (وهو الفرع الافتراضي). تعديلاتي شخصية ولا تُرسل للمشروع الأصلي أبداً.
- ملف PERSONAL.md في فرع abdullah يشرح كل شيء: الفروع، وجدول تعديلاتي، وطريقة التحديث.
- personal/NOTES.md هو سجل التحديثات الذي يعرضه المحدّث (الجديد، الإصلاحات، يحدث الآن، مخطط).
- personal/updater/ هو «محدّث EffectCraft» (Rust + egui، واجهة عربية بتصميم DARKCALM)، وفيه تبويب «ملاحظات التطوير» الذي كتبت فيه هذه الملاحظات.
- personal/scriptui-panels/ لوحات ScriptUI داخل EffectCraft (مثل Ease Lab). واجهة EffectCraft لا تعرض العربية، فلوحاته بالإنجليزية.
- عند الدفع إلى abdullah يبني GitHub Actions (personal-build.yml) نسخة Windows فوق أحدث إصدار رسمي وينشرها، ثم أثبّتها من المحدّث.

المطلوب منك:
1. أضف المستودع AboKaff/effectcraft للجلسة واقرأ PERSONAL.md أولاً.
2. نفّذ الملاحظات المفتوحة أدناه في فرع abdullah: إضافة في personal/ إن أمكن، وإلا commit صغير يبدأ عنوانه بـ personal:، وعدّل الملفات في مكانها بدون نسخ مرقّمة.
3. حافظ على نفس الشكل والفكرة، وأي إضافة يجب أن تبدو جزءاً أصلياً من البرنامج.
4. إذا كان شيء غير واضح، اسألني مع خيارات جاهزة أختار منها قبل أن تبدأ.
5. في النهاية حدّث جدول PERSONAL.md وأضف ما تغيّر إلى personal/NOTES.md، وادفع الفرع ليُبنى، وأخبرني ماذا تغيّر.";

/// Added after the open notes: Abdullah decides on a change knowing its cost in speed, and
/// sees it measured once it is built.
pub const SPEED_ASK: &str = "أريد أن أعرف شيئين قبل البناء وبعده: هل هذا التغيير يؤثر في سرعة التحرير ويُثقل البرنامج؟ خمّن ذلك قبل البدء وأخبرني بالإيجابيات والسلبيات، ثم أنا أقول لك إن كنت تبدأ. وبعد البناء اختبر سرعة البرنامج قبل التعديل وبعده.";

const MONTHS: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];

fn local(ts: i64) -> DateTime<Local> {
    Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now)
}

/// «3 ديسمبر 2026، 1:30 م»
pub fn date_ar(ts: i64) -> String {
    use chrono::Datelike;
    let d = local(ts);
    let (pm, h) = d.hour12();
    format!("{} {} {}، {}:{:02} {}", d.day(), MONTHS[d.month0() as usize], d.year(), h, d.minute(), if pm { "م" } else { "ص" })
}

/// «منذ 5 دقائق», «أمس», …; older than a week: the date.
pub fn ago(ts: i64) -> String {
    let m = (now() - ts).max(0) / 60;
    match m {
        0 => "الآن".into(),
        1..=59 => format!("منذ {m} د"),
        60..=1439 => format!("منذ {} س", (m + 30) / 60),
        1440..=2879 => "أمس".into(),
        _ if m < 7 * 1440 => format!("منذ {} أيام", m / 1440),
        _ => {
            let s = date_ar(ts);
            s.split('،').next().unwrap_or(&s).to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Notes {
        let mut n = Notes::default();
        n.add(Cat::Edit, "  غيّر لون الواجهة  ", false);
        n.add(Cat::Problem, "اللوحة تختفي", true);
        n.add(Cat::Idea, "سطر أول\nسطر ثانٍ", false);
        n.add(Cat::Edit, "", false);
        n
    }

    #[test]
    fn empty_notes_are_not_added_and_text_is_trimmed() {
        let n = sample();
        assert_eq!(n.notes.len(), 3);
        assert_eq!(n.notes[0].text, "غيّر لون الواجهة");
    }

    #[test]
    fn copy_groups_open_notes_and_keeps_done_ones_apart() {
        let mut n = sample();
        let id = n.notes[0].id;
        let e = n.get_mut(id).unwrap();
        e.done = true;
        e.done_at = Some(now());
        let open = n.copy_text(false, false);
        assert!(open.contains("## المشكلات (1)") && open.contains("[أولوية عالية]"), "{open}");
        assert!(!open.contains("غيّر لون الواجهة"), "done notes stay out: {open}");
        assert!(open.contains("سطر أول\n   سطر ثانٍ"), "continuation lines are indented: {open}");
        let all = n.copy_text(true, true);
        assert!(all.starts_with("مرحباً"), "intro first");
        assert!(all.contains("لا تعيد تنفيذها") && all.contains("غيّر لون الواجهة"), "{all}");
    }

    #[test]
    fn copied_changes_ask_about_speed_and_an_empty_copy_does_not() {
        assert!(sample().copy_text(false, false).contains(SPEED_ASK));
        let none = Notes::default().copy_text(true, true);
        assert!(!none.contains(SPEED_ASK), "{none}");
    }

    #[test]
    fn high_priority_comes_first() {
        let n = sample();
        assert_eq!(n.open_sorted()[0].cat, Cat::Problem);
    }

    #[test]
    fn notes_survive_a_save_and_load() {
        let tmp = std::env::temp_dir().join(format!("ecu-notes-{}", std::process::id()));
        let p = tmp.join("change-notes.json");
        let n = sample();
        n.save_to(&p).unwrap();
        assert_eq!(Notes::load_from(&p).notes, n.notes);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
