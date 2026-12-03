//! Development notes (personal/NOTES.md): versions (`## `), sections (`### `) and points (`- `).

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Version(String),
    Section(String),
    Point(String),
    Text(String),
}

pub fn parse(md: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut comment = false;
    for raw in md.lines() {
        let l = raw.trim();
        if comment || l.starts_with("<!--") {
            comment = !l.contains("-->");
            continue;
        }
        if l.is_empty() || l.starts_with("# ") {
            continue;
        }
        let clean = |s: &str| s.replace("**", "").replace('`', "");
        if let Some(v) = l.strip_prefix("## ") {
            out.push(Line::Version(clean(v)));
        } else if let Some(s) = l.strip_prefix("### ") {
            out.push(Line::Section(clean(s)));
        } else if let Some(p) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            out.push(Line::Point(clean(p)));
        } else {
            out.push(Line::Text(clean(l)));
        }
    }
    out
}

/// The notes bundled with this updater, for when GitHub can't be reached.
pub const BUNDLED: &str = include_str!("../../NOTES.md");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_is_read() {
        let l = parse("# T\n<!--\nhidden\n-->\n\n## 1.0 — اليوم\n### الجديد\n- **لوحة** جديدة\nنص\n");
        assert_eq!(l, vec![Line::Version("1.0 — اليوم".into()), Line::Section("الجديد".into()), Line::Point("لوحة جديدة".into()), Line::Text("نص".into())]);
    }

    #[test]
    fn bundled_notes_have_a_version() {
        assert!(parse(BUNDLED).iter().any(|l| matches!(l, Line::Version(_))));
    }
}
