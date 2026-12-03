//! Arabic text for egui. egui (0.38) shapes each text section with harfrust, joining Arabic
//! letters and laying a run right to left, but it doesn't reorder a line that mixes Arabic with
//! Latin or numbers. So a line is split into bidi runs (Unicode Bidirectional Algorithm, base
//! direction right to left) and the runs are appended in visual order, one section each.

use eframe::egui::epaint::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{Color32, FontFamily, FontId};
use unicode_bidi::{BidiInfo, Level};

/// A label in the body style.
pub fn ar(s: &str) -> LayoutJob {
    styled(s, 15.0, crate::FG, false)
}

/// `s` in visual order with the given size and colour (monospace for versions and paths).
pub fn styled(s: &str, size: f32, color: Color32, mono: bool) -> LayoutJob {
    let font = FontId::new(size, if mono { FontFamily::Monospace } else { FontFamily::Proportional });
    let mut job = LayoutJob::default();
    for (i, line) in s.split('\n').enumerate() {
        if i > 0 {
            job.append("\n", 0.0, TextFormat::simple(font.clone(), color));
        }
        // One section per run, never merged: egui shapes each section on its own, in the
        // direction of its script.
        for run in visual_runs(line) {
            let start = job.text.len();
            job.text.push_str(&run);
            job.sections.push(LayoutSection::new(ByteIndex(start)..ByteIndex(job.text.len()), TextFormat::simple(font.clone(), color)));
        }
    }
    job
}

/// `s` broken into lines of at most `width` points (approximately, by characters) at spaces, in
/// logical order, laid out right-aligned.
pub fn wrapped(s: &str, size: f32, color: Color32, width: f32) -> LayoutJob {
    let max = ((width / (size * 0.5)) as usize).max(12);
    let mut lines: Vec<String> = Vec::new();
    for word in s.split(' ') {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= max => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    let mut job = styled(&lines.join("\n"), size, color, false);
    job.halign = eframe::egui::Align::RIGHT;
    job
}

/// The runs of `line` left to right as drawn. A right-to-left run with Arabic in it stays in
/// logical order (the shaper lays it out right to left); one with none (spaces, punctuation
/// between Arabic words) is reversed here.
pub fn visual_runs(line: &str) -> Vec<String> {
    if line.is_empty() {
        return vec![];
    }
    if !line.chars().any(is_arabic) {
        return vec![line.to_owned()];
    }
    let info = BidiInfo::new(line, Some(Level::rtl()));
    let mut out = Vec::new();
    for para in &info.paragraphs {
        let (levels, runs) = info.visual_runs(para, para.range.clone());
        for r in runs {
            let t = &line[r.clone()];
            if levels[r.start].is_rtl() && !t.chars().any(is_arabic) {
                out.push(t.chars().rev().map(mirror).collect());
            } else {
                out.push(t.to_owned());
            }
        }
    }
    out
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '«' => '»',
        '»' => '«',
        '[' => ']',
        ']' => '[',
        c => c,
    }
}

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_wraps_at_spaces() {
        let job = wrapped("كلمة ".repeat(40).trim(), 15.0, Color32::WHITE, 200.0);
        let lines = job.text.lines().count();
        assert!(lines > 1, "{lines}");
        assert!(job.text.lines().all(|l| l.chars().count() <= 26), "{:?}", job.text);
    }

    #[test]
    fn latin_is_one_run() {
        assert_eq!(visual_runs("v0.26.0-abdullah.1a2b3c4"), ["v0.26.0-abdullah.1a2b3c4"]);
    }

    #[test]
    fn pure_arabic_is_left_to_the_shaper() {
        assert_eq!(visual_runs("آخر نسخة رسمية"), ["آخر نسخة رسمية"]);
    }

    #[test]
    fn mixed_line_puts_latin_on_the_left() {
        // Arabic first (logically) is drawn on the right; the version sits to its left.
        let runs = visual_runs("تحديث جاهز: v0.27.0");
        assert_eq!(runs.first().map(String::as_str), Some("v0.27.0"), "{runs:?}");
        assert!(runs.last().is_some_and(|r| r.starts_with("تحديث")), "{runs:?}");
    }

    #[test]
    fn latin_word_inside_arabic_stays_in_place() {
        let runs = visual_runs("صفحة نسخك على GitHub الآن");
        let i = runs.iter().position(|r| r == "GitHub").unwrap();
        assert!(runs[..i].iter().any(|r| r.contains("الآن")), "{runs:?}");
        assert!(runs[i + 1..].iter().any(|r| r.contains("صفحة")), "{runs:?}");
    }
}
