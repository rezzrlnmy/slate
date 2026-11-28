use egui::{Color32, CornerRadius, Margin, Shadow, Stroke, Visuals};

use crate::engine::syntax::TokenKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    Graphite,
    Alabaster,
    Nordic,
}

impl ThemeId {
    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Graphite => "Graphite",
            ThemeId::Alabaster => "Alabaster",
            ThemeId::Nordic => "Nordic",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name {
            "Alabaster" => ThemeId::Alabaster,
            "Nordic" => ThemeId::Nordic,
            _ => ThemeId::Graphite,
        }
    }

    pub fn next(self) -> Self {
        match self {
            ThemeId::Graphite => ThemeId::Alabaster,
            ThemeId::Alabaster => ThemeId::Nordic,
            ThemeId::Nordic => ThemeId::Graphite,
        }
    }

    pub fn palette(self) -> Theme {
        match self {
            ThemeId::Graphite => Theme::graphite(),
            ThemeId::Alabaster => Theme::alabaster(),
            ThemeId::Nordic => Theme::nordic(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub is_dark: bool,
    pub canvas: Color32,
    pub chrome: Color32,
    pub elevated: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub active_line: Color32,
    pub gutter_bg: Color32,
    pub gutter_text: Color32,
    pub gutter_active: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub word_highlight: Color32,
    pub match_bg: Color32,
    pub match_active_bg: Color32,
    pub match_border: Color32,
    pub bracket_bg: Color32,
    pub indent_guide: Color32,
    pub modified_dot: Color32,
    // Syntax tokens
    pub syn_keyword: Color32,
    pub syn_type: Color32,
    pub syn_function: Color32,
    pub syn_string: Color32,
    pub syn_number: Color32,
    pub syn_comment: Color32,
    pub syn_operator: Color32,
    pub syn_macro: Color32,
    pub syn_key: Color32,
    pub syn_heading: Color32,
}

impl Theme {
    pub fn graphite() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x11, 0x13, 0x16),
            chrome: Color32::from_rgb(0x16, 0x19, 0x1E),
            elevated: Color32::from_rgb(0x1D, 0x21, 0x28),
            hover: Color32::from_rgb(0x23, 0x27, 0x30),
            border: Color32::from_rgb(0x26, 0x2A, 0x32),
            border_subtle: Color32::from_rgb(0x1D, 0x20, 0x27),
            text: Color32::from_rgb(0xDC, 0xDF, 0xE6),
            text_secondary: Color32::from_rgb(0x8D, 0x95, 0xA5),
            text_muted: Color32::from_rgb(0x5A, 0x62, 0x72),
            active_line: Color32::from_rgb(0x18, 0x1B, 0x21),
            gutter_bg: Color32::from_rgb(0x11, 0x13, 0x16),
            gutter_text: Color32::from_rgb(0x4E, 0x55, 0x63),
            gutter_active: Color32::from_rgb(0xB4, 0xBB, 0xC8),
            accent: Color32::from_rgb(0xD9, 0x9B, 0x52),
            selection: Color32::from_rgba_unmultiplied(0xD9, 0x9B, 0x52, 42),
            word_highlight: Color32::from_rgba_unmultiplied(0xDC, 0xDF, 0xE6, 20),
            match_bg: Color32::from_rgba_unmultiplied(0xD9, 0x9B, 0x52, 48),
            match_active_bg: Color32::from_rgba_unmultiplied(0xD9, 0x9B, 0x52, 110),
            match_border: Color32::from_rgb(0xD9, 0x9B, 0x52),
            bracket_bg: Color32::from_rgba_unmultiplied(0x9A, 0xA5, 0xB8, 42),
            indent_guide: Color32::from_rgb(0x1F, 0x23, 0x2B),
            modified_dot: Color32::from_rgb(0xD9, 0x9B, 0x52),
            syn_keyword: Color32::from_rgb(0xD9, 0x9B, 0x52),
            syn_type: Color32::from_rgb(0xE0, 0xBA, 0x7D),
            syn_function: Color32::from_rgb(0x88, 0xB4, 0xDC),
            syn_string: Color32::from_rgb(0x9A, 0xBF, 0x84),
            syn_number: Color32::from_rgb(0xCF, 0x8F, 0x7A),
            syn_comment: Color32::from_rgb(0x63, 0x6B, 0x7A),
            syn_operator: Color32::from_rgb(0x8D, 0x96, 0xA6),
            syn_macro: Color32::from_rgb(0xC2, 0x93, 0xC7),
            syn_key: Color32::from_rgb(0x84, 0xB8, 0xB0),
            syn_heading: Color32::from_rgb(0xE0, 0xA9, 0x66),
        }
    }

    pub fn alabaster() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF6, 0xF4, 0xEF),
            chrome: Color32::from_rgb(0xED, 0xEA, 0xE2),
            elevated: Color32::from_rgb(0xFC, 0xFB, 0xF8),
            hover: Color32::from_rgb(0xE4, 0xE0, 0xD6),
            border: Color32::from_rgb(0xD5, 0xD0, 0xC5),
            border_subtle: Color32::from_rgb(0xE4, 0xE0, 0xD6),
            text: Color32::from_rgb(0x1F, 0x23, 0x28),
            text_secondary: Color32::from_rgb(0x57, 0x5D, 0x66),
            text_muted: Color32::from_rgb(0x8A, 0x8E, 0x96),
            active_line: Color32::from_rgb(0xEE, 0xEB, 0xE3),
            gutter_bg: Color32::from_rgb(0xF6, 0xF4, 0xEF),
            gutter_text: Color32::from_rgb(0x9E, 0x9B, 0x93),
            gutter_active: Color32::from_rgb(0x36, 0x3A, 0x42),
            accent: Color32::from_rgb(0xB4, 0x5A, 0x1C),
            selection: Color32::from_rgba_unmultiplied(0xB4, 0x5A, 0x1C, 38),
            word_highlight: Color32::from_rgba_unmultiplied(0x1F, 0x23, 0x28, 20),
            match_bg: Color32::from_rgba_unmultiplied(0xB4, 0x5A, 0x1C, 42),
            match_active_bg: Color32::from_rgba_unmultiplied(0xB4, 0x5A, 0x1C, 96),
            match_border: Color32::from_rgb(0xB4, 0x5A, 0x1C),
            bracket_bg: Color32::from_rgba_unmultiplied(0x1F, 0x23, 0x28, 32),
            indent_guide: Color32::from_rgb(0xE2, 0xDE, 0xD4),
            modified_dot: Color32::from_rgb(0xB4, 0x5A, 0x1C),
            syn_keyword: Color32::from_rgb(0x9F, 0x4A, 0x16),
            syn_type: Color32::from_rgb(0x7A, 0x5B, 0x16),
            syn_function: Color32::from_rgb(0x28, 0x5D, 0x8F),
            syn_string: Color32::from_rgb(0x39, 0x70, 0x3B),
            syn_number: Color32::from_rgb(0xA6, 0x45, 0x3D),
            syn_comment: Color32::from_rgb(0x88, 0x87, 0x80),
            syn_operator: Color32::from_rgb(0x5E, 0x62, 0x6A),
            syn_macro: Color32::from_rgb(0x78, 0x4B, 0x84),
            syn_key: Color32::from_rgb(0x27, 0x6E, 0x68),
            syn_heading: Color32::from_rgb(0x9F, 0x4A, 0x16),
        }
    }

    pub fn nordic() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x18, 0x1C, 0x23),
            chrome: Color32::from_rgb(0x1E, 0x23, 0x2B),
            elevated: Color32::from_rgb(0x24, 0x2A, 0x34),
            hover: Color32::from_rgb(0x2B, 0x32, 0x3E),
            border: Color32::from_rgb(0x30, 0x37, 0x44),
            border_subtle: Color32::from_rgb(0x25, 0x2B, 0x36),
            text: Color32::from_rgb(0xD8, 0xDE, 0xE9),
            text_secondary: Color32::from_rgb(0x8C, 0x97, 0xA8),
            text_muted: Color32::from_rgb(0x5C, 0x67, 0x78),
            active_line: Color32::from_rgb(0x20, 0x26, 0x30),
            gutter_bg: Color32::from_rgb(0x18, 0x1C, 0x23),
            gutter_text: Color32::from_rgb(0x50, 0x5A, 0x6A),
            gutter_active: Color32::from_rgb(0xB8, 0xC2, 0xD1),
            accent: Color32::from_rgb(0x88, 0xC0, 0xD0),
            selection: Color32::from_rgba_unmultiplied(0x88, 0xC0, 0xD0, 42),
            word_highlight: Color32::from_rgba_unmultiplied(0xD8, 0xDE, 0xE9, 20),
            match_bg: Color32::from_rgba_unmultiplied(0xEB, 0xCB, 0x8B, 46),
            match_active_bg: Color32::from_rgba_unmultiplied(0xEB, 0xCB, 0x8B, 108),
            match_border: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            bracket_bg: Color32::from_rgba_unmultiplied(0x88, 0xC0, 0xD0, 45),
            indent_guide: Color32::from_rgb(0x26, 0x2C, 0x37),
            modified_dot: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            syn_keyword: Color32::from_rgb(0x81, 0xA1, 0xC1),
            syn_type: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            syn_function: Color32::from_rgb(0x88, 0xC0, 0xD0),
            syn_string: Color32::from_rgb(0xA3, 0xBE, 0x8C),
            syn_number: Color32::from_rgb(0xB4, 0x8E, 0xAD),
            syn_comment: Color32::from_rgb(0x61, 0x6E, 0x88),
            syn_operator: Color32::from_rgb(0x8E, 0x99, 0xAB),
            syn_macro: Color32::from_rgb(0xD0, 0x87, 0x70),
            syn_key: Color32::from_rgb(0x8F, 0xBC, 0xBB),
            syn_heading: Color32::from_rgb(0xEB, 0xCB, 0x8B),
        }
    }

    pub fn token_color(&self, kind: TokenKind) -> Color32 {
        match kind {
            TokenKind::Normal => self.text,
            TokenKind::Keyword => self.syn_keyword,
            TokenKind::Type => self.syn_type,
            TokenKind::Function => self.syn_function,
            TokenKind::String => self.syn_string,
            TokenKind::Number => self.syn_number,
            TokenKind::Comment => self.syn_comment,
            TokenKind::Operator => self.syn_operator,
            TokenKind::Macro => self.syn_macro,
            TokenKind::Key => self.syn_key,
            TokenKind::Heading => self.syn_heading,
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = if theme.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let cr = CornerRadius::same(2);
    visuals.window_corner_radius = CornerRadius::same(3);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.window_fill = theme.elevated;
    visuals.window_stroke = Stroke::new(1.0, theme.border);
    visuals.panel_fill = theme.chrome;
    visuals.extreme_bg_color = theme.canvas;
    visuals.faint_bg_color = theme.hover;
    visuals.override_text_color = Some(theme.text);
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = Stroke::new(1.0, theme.accent);

    visuals.widgets.noninteractive.bg_fill = theme.chrome;
    visuals.widgets.noninteractive.weak_bg_fill = theme.chrome;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.text_secondary);
    visuals.widgets.noninteractive.corner_radius = cr;

    visuals.widgets.inactive.bg_fill = theme.elevated;
    visuals.widgets.inactive.weak_bg_fill = theme.chrome;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, theme.text);
    visuals.widgets.inactive.corner_radius = cr;

    visuals.widgets.hovered.bg_fill = theme.hover;
    visuals.widgets.hovered.weak_bg_fill = theme.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, theme.text);
    visuals.widgets.hovered.corner_radius = cr;

    visuals.widgets.active.bg_fill = theme.hover;
    visuals.widgets.active.weak_bg_fill = theme.hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, theme.text);
    visuals.widgets.active.corner_radius = cr;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(7.0, 3.0);
    style.spacing.window_margin = Margin::same(8);
    ctx.set_style(style);
}
