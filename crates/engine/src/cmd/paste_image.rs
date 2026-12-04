//! Edit ▸ Paste with an image on the system clipboard (a screenshot, an image copied from a
//! browser or an image editor): the image is saved as a PNG file and imported, without going
//! through File ▸ Import.
//!
//! The file goes in a `Pasted Images` folder next to the project file, so it travels with the
//! project. A project that hasn't been saved yet has no folder: its pasted images go to Settings ▸
//! Import ▸ Pasted Images Folder (by default `Documents/EffectCraft/Pasted Images`).

use serde_json::{Value, json};

use super::{CommandSpec, b_p, bad, str_p};
use crate::{Result, Session, cmd};

const C: &str = "edit.pasteImage";

/// Largest pasted PNG (a clipboard can hold anything).
const MAX_PASTE: usize = 256 << 20;

/// The folder next to the project file that pasted images go in.
pub const PASTED_FOLDER: &str = "Pasted Images";

/// Where pasted images go when the project has no folder yet and Settings ▸ Import ▸ Pasted
/// Images Folder is empty: `Documents/EffectCraft/Pasted Images` in the user's home folder.
pub fn default_folder() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).filter(|h| !h.is_empty())?;
    Some(std::path::PathBuf::from(home).join("Documents").join("EffectCraft").join(PASTED_FOLDER))
}

/// The folder a pasted image goes in now: next to the saved project, else the folder Settings
/// name, else [`default_folder`].
pub fn pasted_images_folder(s: &Session) -> Option<std::path::PathBuf> {
    if let Some(dir) = s.path.as_deref().and_then(|p| std::path::Path::new(p).parent()).filter(|d| !d.as_os_str().is_empty()) {
        return Some(dir.join(PASTED_FOLDER));
    }
    let chosen = s.prefs.import.pasted_images_folder.trim();
    if !chosen.is_empty() {
        return Some(std::path::PathBuf::from(chosen));
    }
    default_folder()
}

/// A file name from `name` with nothing that would leave the folder or that Windows refuses.
fn clean_name(name: &str) -> String {
    let stem: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let stem = stem.trim().trim_end_matches('.').trim();
    let stem = stem.strip_suffix(".png").or_else(|| stem.strip_suffix(".PNG")).unwrap_or(stem).trim();
    if stem.is_empty() { "Pasted Image".into() } else { stem.to_string() }
}

/// The first `<stem> N.png` (or `<stem>.png` for a given name) in `dir` that no file has.
fn free_path(s: &Session, dir: &std::path::Path, stem: &str, numbered: bool) -> std::path::PathBuf {
    if !numbered {
        let p = dir.join(format!("{stem}.png"));
        if !s.services.exists(&p.to_string_lossy()) {
            return p;
        }
    }
    (1u32..).map(|n| dir.join(format!("{stem} {n}.png"))).find(|p| !s.services.exists(&p.to_string_lossy())).unwrap_or_else(|| dir.join(format!("{stem}.png")))
}

/// `edit.pasteImage`: save a PNG (base64) in the project's Pasted Images folder and import it;
/// with `addToComp` (the default) it also becomes a layer of the active comp at the current time.
fn paste_image(s: &mut Session, p: &Value) -> Result<Value> {
    let data = str_p(p, "png").ok_or_else(|| bad(C, "missing `png` (the image as base64 PNG data)"))?;
    if data.len() > MAX_PASTE / 3 * 4 + 4 {
        return Err(bad(C, format!("the image is larger than {} MB", MAX_PASTE >> 20)));
    }
    let bytes = effectcraft_track::roto::rle::base64_decode(data).ok_or_else(|| bad(C, "`png` is not base64 data"))?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(bad(C, "`png` is not a PNG image"));
    }
    let dir =
        pasted_images_folder(s).ok_or_else(|| bad(C, "no folder for pasted images: save the project or choose Settings ▸ Import ▸ Pasted Images Folder"))?;
    let path = match str_p(p, "name") {
        Some(n) => free_path(s, &dir, &clean_name(n), false),
        None => free_path(s, &dir, "Pasted Image", true),
    };
    let path = path.to_string_lossy().into_owned();
    s.services.store_file(&path, &bytes).map_err(|e| bad(C, format!("cannot save the pasted image as {path}: {e}")))?;
    let add = b_p(p, "addToComp").unwrap_or(true) && s.active_comp_id().is_some();
    let mut r = s.execute("file.import", json!({"paths": [path], "addToComp": add}))?;
    let file = std::path::Path::new(&path).file_name().map_or_else(|| path.clone(), |f| f.to_string_lossy().into_owned());
    let folder = dir.to_string_lossy();
    s.toast(format!("Pasted {file} (saved in {folder})"));
    r["path"] = json!(path);
    Ok(r)
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        // The PNG data stays out of the journal: the import it runs is recorded with the file's path.
        journal: false,
        ..cmd!(
            "edit.pasteImage",
            "Paste Image",
            [],
            None,
            "{png: base64 PNG data, name?: file name, addToComp?: bool (default true: also a layer of the active comp)} → file.import's result and {path} (Edit ▸ Paste runs it for an image on the system clipboard; the file goes in the Pasted Images folder next to the project, or Settings ▸ Import ▸ Pasted Images Folder before the project is saved)",
            super::always,
            paste_image
        )
    }]
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::sync::Arc;

    use effectcraft_project::{Footage, FootageKind, LayerSource};
    use effectcraft_time::{FrameRate, Tick};

    use super::*;

    struct Probe;
    impl crate::Importer for Probe {
        fn probe(&self, path: &str) -> std::result::Result<Footage, String> {
            Ok(Footage {
                path: path.into(),
                kind: FootageKind::Still,
                width: 2,
                height: 2,
                has_video: true,
                frame_rate: FrameRate::from_f64(24.0),
                duration: Tick::from_seconds_f64(1.0),
                ..Default::default()
            })
        }
    }

    fn png() -> String {
        let mut out = std::io::Cursor::new(Vec::new());
        // An encoding failure leaves no data, which the command refuses.
        let _ = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])).write_to(&mut out, image::ImageFormat::Png);
        effectcraft_track::roto::rle::base64_encode(&out.into_inner())
    }

    fn session() -> crate::Result<Session> {
        let mut s = Session { importer: Some(Arc::new(Probe)), ..Default::default() };
        s.execute("comp.new", json!({"name": "C", "width": 8, "height": 8, "frameRate": 24, "duration": 2}))?;
        Ok(s)
    }

    fn footage_layers(s: &Session) -> usize {
        let comp = s.active_comp_id().and_then(|c| s.project.comp(c));
        comp.map_or(0, |comp| comp.layers.iter().filter(|l| matches!(l.source, LayerSource::Footage { .. })).count())
    }

    /// A pasted image is saved inside the saved project's folder and becomes a layer; a second
    /// paste never overwrites the first.
    #[test]
    fn pasted_images_go_next_to_the_saved_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session().unwrap();
        s.path = Some(dir.path().join("Show.ecproj").to_string_lossy().into_owned());
        let a = s.execute(C, json!({"png": png()})).unwrap();
        let b = s.execute(C, json!({"png": png()})).unwrap();
        let (a, b) = (a["path"].as_str().unwrap().to_string(), b["path"].as_str().unwrap().to_string());
        assert_ne!(a, b);
        for p in [&a, &b] {
            let p = std::path::Path::new(p);
            assert!(p.starts_with(dir.path().join(PASTED_FOLDER)), "{p:?} is outside the project's folder");
            assert!(p.is_file());
        }
        assert_eq!(footage_layers(&s), 2);
    }

    /// Before the project is saved, the image goes to the folder chosen in Settings.
    #[test]
    fn an_unsaved_project_pastes_into_the_chosen_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session().unwrap();
        s.prefs.import.pasted_images_folder = dir.path().join("Mine").to_string_lossy().into_owned();
        let r = s.execute(C, json!({"png": png(), "addToComp": false})).unwrap();
        assert!(std::path::Path::new(r["path"].as_str().unwrap()).starts_with(dir.path().join("Mine")));
        assert_eq!(footage_layers(&s), 0, "addToComp: false leaves it in the Project panel");
    }

    /// Data that isn't a PNG is refused and writes nothing; a name can't leave the folder.
    #[test]
    fn bad_data_is_refused_and_names_stay_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session().unwrap();
        s.path = Some(dir.path().join("Show.ecproj").to_string_lossy().into_owned());
        assert!(s.execute(C, json!({"png": effectcraft_track::roto::rle::base64_encode(b"not a png")})).is_err());
        assert!(!dir.path().join(PASTED_FOLDER).exists());
        let r = s.execute(C, json!({"png": png(), "name": "../../escape"})).unwrap();
        assert!(std::path::Path::new(r["path"].as_str().unwrap()).starts_with(dir.path().join(PASTED_FOLDER)));
    }
}
