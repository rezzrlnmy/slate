use std::fs;
use std::path::Path;

use egui::{FontData, FontDefinitions, FontFamily};

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Load only TrueType (.ttf) fonts so ab_glyph always parses metrics cleanly.
    let mono_candidates = mono_font_candidates();
    for path in mono_candidates {
        if let Some(data) = load_ttf_bytes(path) {
            fonts
                .font_data
                .insert("slate_mono".to_string(), FontData::from_owned(data).into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "slate_mono".to_string());
            break;
        }
    }

    let ui_candidates = ui_font_candidates();
    for path in ui_candidates {
        if let Some(data) = load_ttf_bytes(path) {
            fonts
                .font_data
                .insert("slate_ui".to_string(), FontData::from_owned(data).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "slate_ui".to_string());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

fn load_ttf_bytes(path: &str) -> Option<Vec<u8>> {
    let p = Path::new(path);
    if !p.exists() {
        return None;
    }
    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("ttf")) != Some(true)
    {
        return None;
    }
    fs::read(p).ok()
}

fn mono_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            "C:\\Windows\\Fonts\\CascadiaMono.ttf",
            "C:\\Windows\\Fonts\\consola.ttf",
        ]
    }
    #[cfg(not(target_os = "windows"))]
    {
        &[
            "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/truetype/fira/FiraMono-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        ]
    }
}

fn ui_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ]
    }
    #[cfg(not(target_os = "windows"))]
    {
        &[
            "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]
    }
}
