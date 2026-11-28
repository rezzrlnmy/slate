use egui::{pos2, vec2, Align, FontId, Layout, Rect, Sense, Stroke};

use crate::engine::document::Document;
use crate::engine::workspace::Workspace;
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::theme::{Theme, ThemeId};

pub enum StatusAction {
    ToggleSidebar,
    GoToLine,
    ToggleIndentStyle,
    ToggleLineEnding,
    ToggleWordWrap,
    CycleTheme,
}

#[allow(clippy::too_many_arguments)]
pub fn render_status_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    doc: Option<&Document>,
    workspace: &Workspace,
    word_wrap: bool,
    theme_id: ThemeId,
    theme: &Theme,
    flash_msg: Option<&str>,
) -> Vec<StatusAction> {
    let mut actions = Vec::new();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.chrome);
    painter.line_segment(
        [pos2(rect.left(), rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)],
        Stroke::new(1.0, theme.border),
    );

    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar_ui.spacing_mut().item_spacing.x = 10.0;

    if icon_button(
        &mut bar_ui,
        20.0,
        Icon::Sidebar,
        theme.text_secondary,
        theme.hover,
        "Toggle Sidebar (Ctrl+B)",
    )
    .clicked()
    {
        actions.push(StatusAction::ToggleSidebar);
    }

    if let Some(branch) = &workspace.git_branch {
        bar_ui.label(
            egui::RichText::new(format!("git:{}", branch))
                .size(11.0)
                .monospace()
                .color(theme.accent),
        );
    }

    if let Some(d) = doc {
        let path_display = d
            .path
            .as_ref()
            .map(|p| workspace.relative_display(p))
            .unwrap_or_else(|| d.title.clone());
        let suffix = if d.dirty { " [modified]" } else { "" };
        bar_ui.label(
            egui::RichText::new(format!("{}{}", path_display, suffix))
                .size(11.5)
                .color(theme.text_secondary),
        );
    }

    if let Some(msg) = flash_msg {
        bar_ui.label(
            egui::RichText::new(msg)
                .size(11.5)
                .color(theme.accent),
        );
    }

    bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        // Theme cycle button
        let theme_resp = ui.add(
            egui::Label::new(
                egui::RichText::new(theme_id.name())
                    .size(11.0)
                    .color(theme.text_secondary),
            )
            .sense(Sense::click()),
        );
        if theme_resp.on_hover_text("Cycle theme").clicked() {
            actions.push(StatusAction::CycleTheme);
        }

        let (icon_r, icon_resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
        paint_icon(ui.painter(), icon_r, Icon::Theme, theme.text_muted);
        if icon_resp.clicked() {
            actions.push(StatusAction::CycleTheme);
        }

        if let Some(d) = doc {
            ui.label(
                egui::RichText::new(d.language.display_name())
                    .size(11.0)
                    .color(theme.text_secondary),
            );

            let wrap_label = if word_wrap { "Wrap: On" } else { "Wrap: Off" };
            let wrap_color = if word_wrap { theme.accent } else { theme.text_secondary };
            if ui
                .add(
                    egui::Label::new(egui::RichText::new(wrap_label).size(11.0).color(wrap_color))
                        .sense(Sense::click()),
                )
                .on_hover_text("Toggle Word Wrap (Alt+Z)")
                .clicked()
            {
                actions.push(StatusAction::ToggleWordWrap);
            }

            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(d.eol.label())
                            .size(11.0)
                            .color(theme.text_secondary),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text("Switch Line Ending (LF / CRLF)")
                .clicked()
            {
                actions.push(StatusAction::ToggleLineEnding);
            }

            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(d.indent.label())
                            .size(11.0)
                            .color(theme.text_secondary),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text("Switch Indentation")
                .clicked()
            {
                actions.push(StatusAction::ToggleIndentStyle);
            }

            let pos = d.selection.head;
            let mut cursor_str = format!("Ln {}, Col {}", pos.line + 1, pos.col + 1);
            if let Some((chars, lines)) = d.selection_stats() {
                if lines > 1 {
                    cursor_str.push_str(&format!(" ({} chars, {} lines)", chars, lines));
                } else {
                    cursor_str.push_str(&format!(" ({} selected)", chars));
                }
            }
            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(cursor_str)
                            .font(FontId::monospace(11.0))
                            .color(theme.text),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text("Go to Line (Ctrl+G)")
                .clicked()
            {
                actions.push(StatusAction::GoToLine);
            }
        }
    });

    actions
}
