use egui::{pos2, Color32, Painter, Rect, Stroke, Vec2};

use crate::engine::syntax::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sidebar,
    SplitRight,
    SplitDown,
    Close,
    Plus,
    Folder,
    ChevronRight,
    ChevronDown,
    Theme,
    PaneClose,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let stroke = Stroke::new(1.25, color);

    match icon {
        Icon::Sidebar => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 2.0));
            painter.rect_stroke(box_rect, 1.0, stroke, egui::StrokeKind::Middle);
            let div_x = box_rect.left() + box_rect.width() * 0.34;
            painter.line_segment([pos2(div_x, box_rect.top()), pos2(div_x, box_rect.bottom())], stroke);
        }
        Icon::SplitRight => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 2.0));
            painter.rect_stroke(box_rect, 1.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [pos2(c.x, box_rect.top()), pos2(c.x, box_rect.bottom())],
                stroke,
            );
        }
        Icon::SplitDown => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 2.0));
            painter.rect_stroke(box_rect, 1.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [pos2(box_rect.left(), c.y), pos2(box_rect.right(), c.y)],
                stroke,
            );
        }
        Icon::Close | Icon::PaneClose => {
            let d = s * 0.78;
            painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
        }
        Icon::Plus => {
            let d = s * 0.9;
            painter.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], stroke);
        }
        Icon::Folder => {
            let left = c.x - s;
            let right = c.x + s;
            let top = c.y - s * 0.72;
            let bottom = c.y + s * 0.78;
            let mid_x = c.x - s * 0.15;
            let tab_y = top + s * 0.34;
            let pts = vec![
                pos2(left, bottom),
                pos2(left, top),
                pos2(mid_x - s * 0.15, top),
                pos2(mid_x, tab_y),
                pos2(right, tab_y),
                pos2(right, bottom),
                pos2(left, bottom),
            ];
            painter.line(pts, stroke);
        }
        Icon::ChevronRight => {
            let d = s * 0.65;
            painter.line(
                vec![
                    pos2(c.x - d * 0.45, c.y - d),
                    pos2(c.x + d * 0.55, c.y),
                    pos2(c.x - d * 0.45, c.y + d),
                ],
                stroke,
            );
        }
        Icon::ChevronDown => {
            let d = s * 0.65;
            painter.line(
                vec![
                    pos2(c.x - d, c.y - d * 0.45),
                    pos2(c.x, c.y + d * 0.55),
                    pos2(c.x + d, c.y - d * 0.45),
                ],
                stroke,
            );
        }
        Icon::Theme => {
            let r = s * 0.85;
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], stroke);
        }
    }
}

pub fn icon_button(ui: &mut egui::Ui, size: f32, icon: Icon, color: Color32, hover_bg: Color32, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 2.0, hover_bg);
    }
    paint_icon(ui.painter(), rect, icon, color);
    resp.on_hover_text(tooltip)
}

pub fn language_dot_color(lang: Language) -> Color32 {
    match lang {
        Language::Rust => Color32::from_rgb(0xD9, 0x87, 0x52),
        Language::JavaScript => Color32::from_rgb(0xD6, 0xB8, 0x5A),
        Language::TypeScript => Color32::from_rgb(0x63, 0x9C, 0xCE),
        Language::Python => Color32::from_rgb(0x6C, 0xA8, 0x7A),
        Language::Go => Color32::from_rgb(0x68, 0xB5, 0xC2),
        Language::C | Language::Cpp => Color32::from_rgb(0x7E, 0x94, 0xC7),
        Language::Json | Language::Toml | Language::Yaml => Color32::from_rgb(0xA6, 0x8E, 0xB8),
        Language::Markdown => Color32::from_rgb(0x8D, 0x95, 0xA5),
        Language::Html | Language::Css => Color32::from_rgb(0xC9, 0x7C, 0x72),
        Language::Shell | Language::Lua | Language::Sql => Color32::from_rgb(0x7B, 0xB0, 0x9A),
        Language::PlainText => Color32::from_rgb(0x68, 0x70, 0x7E),
    }
}
