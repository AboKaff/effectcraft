//! Edit ▸ Paste with an image on the system clipboard: a screenshot, or a picture copied from a
//! browser or an image editor. The windowing layer sends such a paste as an image event (the
//! clipboard has no text); Ctrl+V / Cmd+V then runs Edit ▸ Paste with the image, which saves it
//! as a PNG next to the project and imports it (`edit.pasteImage`), without File ▸ Import.

use std::sync::Arc;

/// Where the shortcut keeps this frame's pasted image for the Edit ▸ Paste it runs.
pub(super) fn image_id() -> egui::Id {
    egui::Id::unique("menus-system-paste-image")
}

/// The image of this frame's last paste event, if the clipboard held an image and no text: in
/// egui's input, or `queued` by a window with no canvas (the UI runtime took it there,
/// [`crate::framework`]).
pub(super) fn pasted(ctx: &egui::Context, queued: &[egui::Event]) -> Option<Arc<egui::ColorImage>> {
    let image = |e: &egui::Event| if let egui::Event::PasteImage(image) = e { Some(image.clone()) } else { None };
    queued.iter().rev().find_map(image).or_else(|| ctx.input(|i| i.events.iter().rev().find_map(image)))
}

/// The image as base64 PNG data, as `edit.pasteImage` takes it. Fast compression: a large
/// screenshot pastes without a noticeable pause.
pub(super) fn png_base64(image: &egui::ColorImage) -> Result<String, String> {
    use image::ImageEncoder;
    let [w, h] = image.size;
    if w == 0 || h == 0 || image.pixels.len() != w.saturating_mul(h) {
        return Err("the pasted image is empty".into());
    }
    let (Ok(width), Ok(height)) = (u32::try_from(w), u32::try_from(h)) else { return Err("the pasted image is too large".into()) };
    let rgba: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("cannot encode the pasted image: {e}"))?;
    Ok(crate::control::base64(&png))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EffectcraftApp;
    use craft_ui::runtime::commands::{ClipContent, CommandRef, FirePhase, FireSource, Fired};
    use craft_ui::runtime::frame::FrameOutput;
    use effectcraft_project::LayerSource;
    use serde_json::json;

    /// Ctrl+V with an image on the clipboard (no text), in a window where the UI runtime takes the
    /// clipboard events, saves the image next to the saved project and adds it to the open
    /// composition.
    #[test]
    fn ctrl_v_with_an_image_pastes_it_into_the_comp() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = effectcraft_host::session();
        session.execute("comp.new", json!({"name": "C", "width": 8, "height": 8, "frameRate": 24, "duration": 1})).unwrap();
        session.path = Some(dir.path().join("Show.ecproj").to_string_lossy().into_owned());
        let mut app = EffectcraftApp::new(session);
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        // The runtime's Paste fired by the key, with the clipboard's image and no text.
        let mut fired = Fired::new(CommandRef::new("edit.paste"), FireSource::Key, FirePhase::Press, 0.0);
        let mut content = ClipContent::default();
        content.image = Some(Arc::new(egui::ColorImage::from_rgba_unmultiplied([3, 2], &[200; 24])));
        fired.pasted = Some(content);
        let mut output = FrameOutput::default();
        output.fired = vec![fired];
        app.frame_input(&ctx, output);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| crate::menus::handle_shortcuts(&mut app, ui.ctx()));
        output.textures_delta.clear();
        let folder = dir.path().join(effectcraft_engine::commands::paste_image::PASTED_FOLDER);
        let saved = std::fs::read_dir(&folder).map(|d| d.count()).unwrap_or(0);
        assert_eq!(saved, 1, "{}", app.ui.status);
        let comp = app.session.project.comp(app.session.active_comp_id().unwrap()).unwrap();
        assert!(comp.layers.iter().any(|l| matches!(l.source, LayerSource::Footage { .. })));
    }
}
