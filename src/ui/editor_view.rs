use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use egui::text::{CCursor, LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Galley, Key, Layout, Painter, Rect,
    Sense, Stroke, TextEdit,
};

use crate::engine::document::{DocId, Document, Motion, Position, Selection};
use crate::engine::search::{find_all_in_rope, SearchMatch, SearchOptions};
use crate::engine::syntax::TokenKind;
use crate::platform::Clipboard;
use crate::ui::icons::{icon_button, language_dot_color, Icon};
use crate::ui::sidebar::toggle_chip;
use crate::ui::split::{Pane, PaneId, SplitDir, SplitNode};
use crate::ui::theme::Theme;

pub enum EditorAction {
    FocusPane(PaneId),
    SelectTab(PaneId, usize),
    CloseTab(PaneId, DocId),
    NewTab(PaneId),
    Split(PaneId, SplitDir),
    ClosePane(PaneId),
    OpenQuickOpen,
    OpenFileDialog,
    NewScratch(PaneId),
    SaveDoc(DocId),
    DocEdited,
}

#[derive(Default)]
pub struct FindState {
    pub open: bool,
    pub show_replace: bool,
    pub query: String,
    pub replace_with: String,
    pub opts: SearchOptions,
    pub matches: Vec<SearchMatch>,
    pub current_match: usize,
    pub focus_find: bool,
    last_doc_id: Option<DocId>,
    last_doc_version: u64,
    last_query: String,
    last_opts: SearchOptions,
}

impl FindState {
    pub fn sync_matches(&mut self, doc: Option<&Document>) {
        let Some(d) = doc else {
            self.matches.clear();
            return;
        };
        if !self.open || self.query.is_empty() {
            if !self.matches.is_empty() {
                self.matches.clear();
            }
            self.last_query = self.query.clone();
            return;
        }
        if self.last_doc_id == Some(d.id)
            && self.last_doc_version == d.version
            && self.last_query == self.query
            && self.last_opts == self.opts
        {
            return;
        }
        self.last_doc_id = Some(d.id);
        self.last_doc_version = d.version;
        self.last_query = self.query.clone();
        self.last_opts = self.opts;
        self.matches = find_all_in_rope(&d.rope, &self.query, self.opts);
        if self.current_match >= self.matches.len() {
            self.current_match = 0;
        }
    }

    pub fn jump_next(&mut self, doc: &mut Document, pane: &mut Pane) {
        if self.matches.is_empty() {
            return;
        }
        let cursor = doc.pos_to_char(doc.selection.head);
        let next = self
            .matches
            .iter()
            .position(|m| m.start_char > cursor)
            .unwrap_or(0);
        self.current_match = next;
        let m = self.matches[next];
        doc.selection = Selection::new(
            Position::new(m.line, m.start_col),
            Position::new(m.line, m.end_col),
        );
        pane.follow_cursor = true;
    }

    pub fn jump_prev(&mut self, doc: &mut Document, pane: &mut Pane) {
        if self.matches.is_empty() {
            return;
        }
        let cursor = doc.pos_to_char(doc.selection.start());
        let prev = self
            .matches
            .iter()
            .rposition(|m| m.start_char < cursor)
            .unwrap_or(self.matches.len() - 1);
        self.current_match = prev;
        let m = self.matches[prev];
        doc.selection = Selection::new(
            Position::new(m.line, m.start_col),
            Position::new(m.line, m.end_col),
        );
        pane.follow_cursor = true;
    }
}

pub struct RenderViewCtx<'a> {
    pub docs: &'a mut HashMap<DocId, Document>,
    pub active_pane: PaneId,
    pub total_panes: usize,
    pub theme: &'a Theme,
    pub font_size: f32,
    pub word_wrap: bool,
    pub relative_line_numbers: bool,
    pub find: &'a mut FindState,
    pub clipboard: &'a mut Clipboard,
    pub block_editor_input: bool,
    pub any_text_input_focused: &'a mut bool,
}

pub fn render_split_node(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    node: &mut SplitNode,
    rect: Rect,
    view_ctx: &mut RenderViewCtx<'_>,
    actions: &mut Vec<EditorAction>,
) {
    match node {
        SplitNode::Leaf(pane) => {
            render_pane(ctx, ui, pane, rect, view_ctx, actions);
        }
        SplitNode::Split {
            dir,
            ratio,
            first,
            second,
        } => {
            let min_size: f32 = 120.0;
            match dir {
                SplitDir::Vertical => {
                    let w = rect.width();
                    let split_w = (w * *ratio).clamp(min_size.min(w * 0.5), (w - min_size).max(w * 0.5));
                    let first_rect = Rect::from_min_max(rect.min, pos2(rect.left() + split_w, rect.bottom()));
                    let second_rect = Rect::from_min_max(pos2(rect.left() + split_w + 1.0, rect.top()), rect.max);

                    render_split_node(ctx, ui, first, first_rect, view_ctx, actions);
                    render_split_node(ctx, ui, second, second_rect, view_ctx, actions);

                    // 1px hairline divider
                    let div_x = rect.left() + split_w;
                    ui.painter().line_segment(
                        [pos2(div_x + 0.5, rect.top()), pos2(div_x + 0.5, rect.bottom())],
                        Stroke::new(1.0, view_ctx.theme.border),
                    );
                    let handle = Rect::from_min_max(
                        pos2(div_x - 3.0, rect.top()),
                        pos2(div_x + 4.0, rect.bottom()),
                    );
                    let resp = ui.interact(handle, ui.id().with(("vdiv", rect.min.x as i32, rect.min.y as i32)), Sense::drag());
                    if resp.hovered() || resp.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    if resp.dragged() && w > 1.0 {
                        *ratio = (*ratio + resp.drag_delta().x / w).clamp(0.15, 0.85);
                    }
                }
                SplitDir::Horizontal => {
                    let h = rect.height();
                    let split_h = (h * *ratio).clamp(min_size.min(h * 0.5), (h - min_size).max(h * 0.5));
                    let first_rect = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + split_h));
                    let second_rect = Rect::from_min_max(pos2(rect.left(), rect.top() + split_h + 1.0), rect.max);

                    render_split_node(ctx, ui, first, first_rect, view_ctx, actions);
                    render_split_node(ctx, ui, second, second_rect, view_ctx, actions);

                    let div_y = rect.top() + split_h;
                    ui.painter().line_segment(
                        [pos2(rect.left(), div_y + 0.5), pos2(rect.right(), div_y + 0.5)],
                        Stroke::new(1.0, view_ctx.theme.border),
                    );
                    let handle = Rect::from_min_max(
                        pos2(rect.left(), div_y - 3.0),
                        pos2(rect.right(), div_y + 4.0),
                    );
                    let resp = ui.interact(handle, ui.id().with(("hdiv", rect.min.x as i32, rect.min.y as i32)), Sense::drag());
                    if resp.hovered() || resp.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                    }
                    if resp.dragged() && h > 1.0 {
                        *ratio = (*ratio + resp.drag_delta().y / h).clamp(0.15, 0.85);
                    }
                }
            }
        }
    }
}

fn render_pane(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pane: &mut Pane,
    rect: Rect,
    view_ctx: &mut RenderViewCtx<'_>,
    actions: &mut Vec<EditorAction>,
) {
    let is_active_pane = pane.id == view_ctx.active_pane;
    let theme = *view_ctx.theme;

    // 30px tab strip
    let tab_bar_rect = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
    let body_rect = Rect::from_min_max(pos2(rect.left(), tab_bar_rect.bottom()), rect.max);

    render_tab_strip(ui, pane, tab_bar_rect, is_active_pane, view_ctx, actions);

    let Some(doc_id) = pane.active_doc() else {
        render_empty_pane(ui, pane.id, body_rect, &theme, actions);
        return;
    };

    if is_active_pane {
        let doc_ref = view_ctx.docs.get(&doc_id);
        view_ctx.find.sync_matches(doc_ref);
    }

    let find_matches: Vec<SearchMatch> = if is_active_pane && view_ctx.find.open {
        view_ctx.find.matches.clone()
    } else {
        Vec::new()
    };
    let active_match_idx = view_ctx.find.current_match;

    if let Some(doc) = view_ctx.docs.get_mut(&doc_id) {
        let find_rect = if is_active_pane && view_ctx.find.open {
            let bar_w = (body_rect.width() - 24.0).clamp(240.0, 380.0);
            let bar_h = if view_ctx.find.show_replace { 66.0 } else { 36.0 };
            Some(Rect::from_min_size(
                pos2(body_rect.right() - bar_w - 14.0, body_rect.top() + 8.0),
                vec2(bar_w, bar_h),
            ))
        } else {
            None
        };

        // Render code canvas first
        let block_canvas_input = view_ctx.block_editor_input || *view_ctx.any_text_input_focused;
        render_code_canvas(
            ctx,
            ui,
            pane,
            doc,
            body_rect,
            is_active_pane,
            &theme,
            view_ctx.font_size,
            view_ctx.word_wrap,
            view_ctx.relative_line_numbers,
            &find_matches,
            active_match_idx,
            view_ctx.clipboard,
            block_canvas_input,
            find_rect,
            actions,
        );

        // Render floating Find/Replace bar on top of active pane
        if let Some(frect) = find_rect {
            if render_find_bar(ctx, ui, frect, pane, doc, view_ctx.find, &theme, actions) {
                *view_ctx.any_text_input_focused = true;
            }
        }
    }
}

fn render_tab_strip(
    ui: &mut egui::Ui,
    pane: &Pane,
    rect: Rect,
    is_active_pane: bool,
    view_ctx: &RenderViewCtx<'_>,
    actions: &mut Vec<EditorAction>,
) {
    let theme = view_ctx.theme;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.chrome);
    painter.line_segment(
        [pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)],
        Stroke::new(1.0, theme.border),
    );

    let actions_width = if view_ctx.total_panes > 1 { 104.0 } else { 80.0 };
    let tabs_area = Rect::from_min_max(rect.min, pos2((rect.right() - actions_width).max(rect.left() + 40.0), rect.bottom() - 1.0));
    let right_area = Rect::from_min_max(pos2(tabs_area.right(), rect.top()), pos2(rect.right() - 4.0, rect.bottom() - 1.0));

    let mut tabs_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(tabs_area)
            .layout(Layout::left_to_right(Align::Center)),
    );
    tabs_ui.spacing_mut().item_spacing.x = 0.0;

    egui::ScrollArea::horizontal()
        .id_salt(("tab_scroll", pane.id.0))
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut tabs_ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (idx, &doc_id) in pane.tabs.iter().enumerate() {
                let Some(doc) = view_ctx.docs.get(&doc_id) else {
                    continue;
                };
                let is_active_tab = idx == pane.active_tab;
                let title = doc.title.as_str();
                let tab_w = (title.len() as f32 * 7.2 + 48.0).clamp(86.0, 200.0);
                let (tab_rect, resp) = ui.allocate_exact_size(vec2(tab_w, 29.0), Sense::click());

                let bg = if is_active_tab {
                    theme.canvas
                } else if resp.hovered() {
                    theme.hover
                } else {
                    theme.chrome
                };
                ui.painter().rect_filled(tab_rect, 0.0, bg);
                ui.painter().line_segment(
                    [pos2(tab_rect.right() - 0.5, tab_rect.top()), pos2(tab_rect.right() - 0.5, tab_rect.bottom())],
                    Stroke::new(1.0, theme.border_subtle),
                );
                if is_active_tab {
                    let top_bar_color = if is_active_pane { theme.accent } else { theme.border };
                    ui.painter().line_segment(
                        [pos2(tab_rect.left(), tab_rect.top() + 1.0), pos2(tab_rect.right(), tab_rect.top() + 1.0)],
                        Stroke::new(2.0, top_bar_color),
                    );
                }

                // Language color dot
                let dot_color = if doc.is_scratch {
                    theme.accent
                } else {
                    language_dot_color(doc.language)
                };
                ui.painter().circle_filled(pos2(tab_rect.left() + 12.0, tab_rect.center().y), 3.0, dot_color);

                // Title
                let text_col = if is_active_tab { theme.text } else { theme.text_secondary };
                let max_title_chars = ((tab_w - 44.0) / 7.2).max(4.0) as usize;
                let display_title = if title.chars().count() > max_title_chars {
                    let mut s: String = title.chars().take(max_title_chars.saturating_sub(1)).collect();
                    s.push('…');
                    s
                } else {
                    title.to_string()
                };
                ui.painter().text(
                    pos2(tab_rect.left() + 21.0, tab_rect.center().y),
                    Align2::LEFT_CENTER,
                    display_title,
                    FontId::proportional(12.0),
                    text_col,
                );

                // Close / modified indicator
                let close_rect = Rect::from_center_size(pos2(tab_rect.right() - 14.0, tab_rect.center().y), vec2(16.0, 16.0));
                let close_resp = ui.interact(close_rect, ui.id().with(("tab_close", pane.id.0, doc_id.0)), Sense::click());
                let show_x = resp.hovered() || close_resp.hovered() || !doc.dirty;

                if doc.dirty && !close_resp.hovered() && !resp.hovered() {
                    ui.painter().circle_filled(close_rect.center(), 3.0, theme.modified_dot);
                } else if show_x {
                    if close_resp.hovered() {
                        ui.painter().rect_filled(close_rect, 2.0, theme.hover);
                    }
                    let icon_col = if doc.dirty && close_resp.hovered() {
                        theme.accent
                    } else if close_resp.hovered() {
                        theme.text
                    } else {
                        theme.text_muted
                    };
                    crate::ui::icons::paint_icon(ui.painter(), close_rect, Icon::Close, icon_col);
                }

                if close_resp.clicked() || resp.middle_clicked() {
                    actions.push(EditorAction::CloseTab(pane.id, doc_id));
                } else if resp.clicked() {
                    actions.push(EditorAction::FocusPane(pane.id));
                    actions.push(EditorAction::SelectTab(pane.id, idx));
                }
            }
        });

    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_area)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right_ui.spacing_mut().item_spacing.x = 2.0;

    if view_ctx.total_panes > 1
        && icon_button(
            &mut right_ui,
            22.0,
            Icon::PaneClose,
            theme.text_secondary,
            theme.hover,
            "Close Pane (Ctrl+Shift+W)",
        )
        .clicked()
    {
        actions.push(EditorAction::ClosePane(pane.id));
    }
    if icon_button(
        &mut right_ui,
        22.0,
        Icon::SplitDown,
        theme.text_secondary,
        theme.hover,
        "Split Down (Ctrl+Shift+\\)",
    )
    .clicked()
    {
        actions.push(EditorAction::Split(pane.id, SplitDir::Horizontal));
    }
    if icon_button(
        &mut right_ui,
        22.0,
        Icon::SplitRight,
        theme.text_secondary,
        theme.hover,
        "Split Right (Ctrl+\\)",
    )
    .clicked()
    {
        actions.push(EditorAction::Split(pane.id, SplitDir::Vertical));
    }
    if icon_button(
        &mut right_ui,
        22.0,
        Icon::Plus,
        theme.text_secondary,
        theme.hover,
        "New Buffer (Ctrl+N)",
    )
    .clicked()
    {
        actions.push(EditorAction::NewTab(pane.id));
    }
}

fn render_empty_pane(
    ui: &mut egui::Ui,
    pane_id: PaneId,
    rect: Rect,
    theme: &Theme,
    actions: &mut Vec<EditorAction>,
) {
    ui.painter().rect_filled(rect, 0.0, theme.canvas);
    let resp = ui.interact(rect, ui.id().with(("empty_pane", pane_id.0)), Sense::click());
    if resp.clicked() {
        actions.push(EditorAction::FocusPane(pane_id));
    }

    let box_rect = Rect::from_center_size(rect.center(), vec2(300.0, 170.0));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(box_rect));
    inner.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("SLATE")
                .size(13.0)
                .strong()
                .monospace()
                .color(theme.text_muted),
        );
        ui.add_space(14.0);
        for (label, shortcut, action) in [
            ("Quick Open", "Ctrl+P", 0),
            ("Open File", "Ctrl+O", 1),
            ("New Buffer", "Ctrl+N", 2),
            ("New Scratchpad", "Ctrl+Alt+N", 3),
        ] {
            let (row_r, row_resp) = ui.allocate_exact_size(vec2(240.0, 24.0), Sense::click());
            if row_resp.hovered() {
                ui.painter().rect_filled(row_r, 2.0, theme.hover);
            }
            ui.painter().text(
                pos2(row_r.left() + 8.0, row_r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                theme.text_secondary,
            );
            ui.painter().text(
                pos2(row_r.right() - 8.0, row_r.center().y),
                Align2::RIGHT_CENTER,
                shortcut,
                FontId::monospace(11.5),
                theme.text_muted,
            );
            if row_resp.clicked() {
                actions.push(EditorAction::FocusPane(pane_id));
                match action {
                    0 => actions.push(EditorAction::OpenQuickOpen),
                    1 => actions.push(EditorAction::OpenFileDialog),
                    2 => actions.push(EditorAction::NewTab(pane_id)),
                    _ => actions.push(EditorAction::NewScratch(pane_id)),
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_code_canvas(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pane: &mut Pane,
    doc: &mut Document,
    rect: Rect,
    is_active_pane: bool,
    theme: &Theme,
    font_size: f32,
    word_wrap: bool,
    relative_line_numbers: bool,
    find_matches: &[SearchMatch],
    active_match_idx: usize,
    clipboard: &mut Clipboard,
    block_input: bool,
    find_rect: Option<Rect>,
    actions: &mut Vec<EditorAction>,
) {
    let font_id = FontId::monospace(font_size);
    let line_height = (font_size * 1.45).round().max(14.0);
    let total_lines = doc.rope.len_lines().max(1);
    let digits = total_lines.to_string().len().max(3);
    let char_width = ui.fonts(|f| f.glyph_width(&font_id, '0')).max(6.0);
    let gutter_width = (digits as f32 * char_width + 24.0).round();
    let scrollbar_w = 8.0;

    let gutter_rect = Rect::from_min_max(rect.min, pos2(rect.left() + gutter_width, rect.bottom()));
    let text_rect = Rect::from_min_max(
        pos2(gutter_rect.right(), rect.top()),
        pos2(rect.right() - scrollbar_w, rect.bottom()),
    );
    let scrollbar_rect = Rect::from_min_max(pos2(text_rect.right(), rect.top()), rect.max);
    let text_pad_x = 10.0;
    let wrap_width = if word_wrap {
        (text_rect.width() - text_pad_x * 2.0).max(80.0)
    } else {
        f32::INFINITY
    };

    // Handle keyboard input for focused pane
    let mut cursor_moved_or_edited = false;
    if is_active_pane && !block_input {
        let prev_version = doc.version;
        let prev_head = doc.selection.head;
        let visible_rows = (text_rect.height() / line_height).floor().max(1.0) as usize;
        handle_editor_keyboard(ctx, doc, pane, visible_rows, clipboard, actions);
        if doc.version != prev_version {
            cursor_moved_or_edited = true;
            actions.push(EditorAction::DocEdited);
        } else if doc.selection.head != prev_head {
            cursor_moved_or_edited = true;
        }
    }
    if cursor_moved_or_edited {
        pane.follow_cursor = true;
    }

    // Clamp & follow cursor scroll
    let max_scroll_y = ((total_lines.saturating_sub(1)) as f32 * line_height
        + (text_rect.height() * 0.25))
        .max(0.0);
    if pane.follow_cursor {
        pane.follow_cursor = false;
        let cursor_y = doc.selection.head.line as f32 * line_height;
        let margin_top = line_height * 2.0;
        let margin_bot = (text_rect.height() - line_height * 3.0).max(line_height);
        if cursor_y < pane.scroll_y + margin_top {
            pane.scroll_y = (cursor_y - margin_top).max(0.0);
        } else if cursor_y > pane.scroll_y + margin_bot {
            pane.scroll_y = (cursor_y - margin_bot).min(max_scroll_y);
        }
        if word_wrap {
            pane.scroll_x = 0.0;
        }
    }

    // Mouse wheel scroll when hovering this pane (and not inside find bar)
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
    let over_find = find_rect.is_some_and(|fr| pointer_pos.is_some_and(|p| fr.contains(p)));
    if pointer_pos.is_some_and(|p| rect.contains(p)) && !over_find {
        let (scroll_delta, shift) = ctx.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
        if scroll_delta.y != 0.0 || scroll_delta.x != 0.0 {
            if shift && !word_wrap {
                pane.scroll_x = (pane.scroll_x - scroll_delta.y - scroll_delta.x).max(0.0);
            } else {
                pane.scroll_y = (pane.scroll_y - scroll_delta.y).clamp(0.0, max_scroll_y);
                if !word_wrap && scroll_delta.x != 0.0 {
                    pane.scroll_x = (pane.scroll_x - scroll_delta.x).max(0.0);
                }
            }
        }
    }
    pane.scroll_y = pane.scroll_y.clamp(0.0, max_scroll_y);
    if word_wrap {
        pane.scroll_x = 0.0;
    }

    // Determine visible line range
    let first_line = (pane.scroll_y / line_height).floor().max(0.0) as usize;
    let first_line = first_line.min(total_lines - 1);
    let y_remainder = pane.scroll_y - (first_line as f32 * line_height);

    // Pre-build visible line layouts
    struct VisibleLine {
        line_idx: usize,
        y_top: f32,
        height: f32,
        galley: Arc<Galley>,
        doc_to_vis: Vec<usize>,
        vis_to_doc: Vec<usize>,
        line_text: String,
    }

    let tab_width = doc.indent.width();
    let mut visible_lines: Vec<VisibleLine> = Vec::with_capacity(64);
    let mut cur_y = text_rect.top() - y_remainder;
    let mut line_idx = first_line;
    let mut max_line_pixel_width: f32 = 0.0;

    while line_idx < total_lines && cur_y < text_rect.bottom() + line_height {
        let line_text = doc.rope.line(line_idx);
        let tokens = doc.line_tokens(line_idx).to_vec();
        let (job, doc_to_vis, vis_to_doc) = build_line_layout_job(
            &line_text,
            &tokens,
            tab_width,
            font_id.clone(),
            wrap_width,
            theme,
        );
        let galley = ui.fonts(|f| f.layout_job(job));
        let h = if word_wrap {
            galley.size().y.max(line_height)
        } else {
            line_height
        };
        max_line_pixel_width = max_line_pixel_width.max(galley.size().x);
        visible_lines.push(VisibleLine {
            line_idx,
            y_top: cur_y,
            height: h,
            galley,
            doc_to_vis,
            vis_to_doc,
            line_text,
        });
        cur_y += h;
        line_idx += 1;
    }

    // Horizontal auto-follow when wrap is off
    if cursor_moved_or_edited && !word_wrap {
        if let Some(vl) = visible_lines.iter().find(|v| v.line_idx == doc.selection.head.line) {
            let vis_col = map_doc_to_vis(&vl.doc_to_vis, doc.selection.head.col);
            let caret_rel_x = vl.galley.pos_from_ccursor(CCursor::new(vis_col)).min.x;
            let view_w = (text_rect.width() - text_pad_x * 2.0).max(40.0);
            if caret_rel_x < pane.scroll_x {
                pane.scroll_x = (caret_rel_x - 24.0).max(0.0);
            } else if caret_rel_x > pane.scroll_x + view_w {
                pane.scroll_x = caret_rel_x - view_w + 24.0;
            }
        }
    }

    // Paint Layer 1: Canvas + Gutter backgrounds
    let bg_painter = ui.painter_at(rect);
    bg_painter.rect_filled(text_rect, 0.0, theme.canvas);
    bg_painter.rect_filled(gutter_rect, 0.0, theme.gutter_bg);
    bg_painter.line_segment(
        [pos2(gutter_rect.right() - 0.5, gutter_rect.top()), pos2(gutter_rect.right() - 0.5, gutter_rect.bottom())],
        Stroke::new(1.0, theme.border_subtle),
    );

    let text_painter = ui.painter_at(text_rect);
    let gutter_painter = ui.painter_at(gutter_rect);
    let text_origin_x = text_rect.left() + text_pad_x - pane.scroll_x;

    let sel_start = doc.selection.start();
    let sel_end = doc.selection.end();
    let has_selection = !doc.selection.is_empty();
    let active_line = doc.selection.head.line;
    let selected_word = doc.selected_word();
    let matching_brackets = doc.find_matching_bracket();

    // Paint Layers 2..9 per visible line
    for vl in &visible_lines {
        let l = vl.line_idx;
        let line_rect = Rect::from_min_max(
            pos2(text_rect.left(), vl.y_top),
            pos2(text_rect.right(), vl.y_top + vl.height),
        );

        // Layer 2: Active line highlight
        if l == active_line && !has_selection {
            text_painter.rect_filled(line_rect, 0.0, theme.active_line);
            gutter_painter.rect_filled(
                Rect::from_min_max(pos2(gutter_rect.left(), vl.y_top), pos2(gutter_rect.right() - 1.0, vl.y_top + vl.height)),
                0.0,
                theme.active_line,
            );
        }

        // Gutter line number
        let num_str = if relative_line_numbers && l != active_line {
            l.abs_diff(active_line).to_string()
        } else {
            (l + 1).to_string()
        };
        let g_col = if l == active_line {
            theme.gutter_active
        } else {
            theme.gutter_text
        };
        gutter_painter.text(
            pos2(gutter_rect.right() - 10.0, vl.y_top + line_height * 0.5),
            Align2::RIGHT_CENTER,
            num_str,
            font_id.clone(),
            g_col,
        );

        // Layer 3: Selection highlight
        if has_selection && l >= sel_start.line && l <= sel_end.line {
            let line_chars = vl.doc_to_vis.len().saturating_sub(1);
            let s_col = if l == sel_start.line { sel_start.col } else { 0 };
            let e_col = if l == sel_end.line { sel_end.col } else { line_chars };
            let vis_s = map_doc_to_vis(&vl.doc_to_vis, s_col);
            let vis_e = map_doc_to_vis(&vl.doc_to_vis, e_col);
            paint_vis_range_highlight(
                &text_painter,
                &vl.galley,
                pos2(text_origin_x, vl.y_top),
                vis_s,
                vis_e,
                l < sel_end.line,
                char_width,
                line_height,
                theme.selection,
                None,
            );
        }

        // Layer 4: Matching selected word highlights
        if let Some(ref word) = selected_word {
            let mut search_from = 0usize;
            while let Some(byte_pos) = vl.line_text[search_from..].find(word.as_str()) {
                let abs_b = search_from + byte_pos;
                let col_s = vl.line_text[..abs_b].chars().count();
                let col_e = col_s + word.chars().count();
                let is_the_selection = l == sel_start.line && col_s == sel_start.col && col_e == sel_end.col;
                if !is_the_selection {
                    let vis_s = map_doc_to_vis(&vl.doc_to_vis, col_s);
                    let vis_e = map_doc_to_vis(&vl.doc_to_vis, col_e);
                    paint_vis_range_highlight(
                        &text_painter,
                        &vl.galley,
                        pos2(text_origin_x, vl.y_top),
                        vis_s,
                        vis_e,
                        false,
                        char_width,
                        line_height,
                        theme.word_highlight,
                        None,
                    );
                }
                search_from = abs_b + word.len();
            }
        }

        // Layer 5: Find matches
        if !find_matches.is_empty() {
            for (mi, m) in find_matches.iter().enumerate() {
                if m.line == l {
                    let vis_s = map_doc_to_vis(&vl.doc_to_vis, m.start_col);
                    let vis_e = map_doc_to_vis(&vl.doc_to_vis, m.end_col);
                    let is_cur = mi == active_match_idx;
                    let fill = if is_cur { theme.match_active_bg } else { theme.match_bg };
                    let stroke = is_cur.then_some(Stroke::new(1.0, theme.match_border));
                    paint_vis_range_highlight(
                        &text_painter,
                        &vl.galley,
                        pos2(text_origin_x, vl.y_top),
                        vis_s,
                        vis_e,
                        false,
                        char_width,
                        line_height,
                        fill,
                        stroke,
                    );
                }
            }
        }

        // Layer 6: Matching brackets
        if let Some((b1, b2)) = matching_brackets {
            for bp in [b1, b2] {
                if bp.line == l {
                    let vis_s = map_doc_to_vis(&vl.doc_to_vis, bp.col);
                    let vis_e = map_doc_to_vis(&vl.doc_to_vis, bp.col + 1);
                    paint_vis_range_highlight(
                        &text_painter,
                        &vl.galley,
                        pos2(text_origin_x, vl.y_top),
                        vis_s,
                        vis_e,
                        false,
                        char_width,
                        line_height,
                        theme.bracket_bg,
                        Some(Stroke::new(1.0, theme.border)),
                    );
                }
            }
        }

        // Layer 7: Subtle 1px vertical indent guides
        let indent_cols = vl
            .line_text
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .fold(0usize, |acc, c| acc + if c == '\t' { tab_width } else { 1 });
        let guides = indent_cols / tab_width.max(1);
        for g in 1..=guides {
            let gx = text_origin_x + (g * tab_width) as f32 * char_width;
            if gx > text_rect.left() && gx < text_rect.right() {
                text_painter.line_segment(
                    [pos2(gx, vl.y_top), pos2(gx, vl.y_top + vl.height)],
                    Stroke::new(1.0, theme.indent_guide),
                );
            }
        }

        // Layer 8: Syntax-highlighted text galley
        text_painter.galley(
            pos2(text_origin_x, vl.y_top + (line_height - font_size) * 0.25),
            Arc::clone(&vl.galley),
            theme.text,
        );

        // Layer 9: Solid 2px caret
        if l == active_line && is_active_pane {
            let vis_col = map_doc_to_vis(&vl.doc_to_vis, doc.selection.head.col);
            let caret_local = vl.galley.pos_from_ccursor(CCursor::new(vis_col));
            let cx = text_origin_x + caret_local.min.x;
            let cy = vl.y_top + caret_local.min.y;
            let ch = caret_local.height().max(line_height - 2.0);
            let show_caret = block_input || ((ctx.input(|i| i.time) * 2.0) as u64).is_multiple_of(2);
            if show_caret {
                text_painter.rect_filled(
                    Rect::from_min_size(pos2(cx, cy + 1.0), vec2(2.0, ch.min(line_height))),
                    0.0,
                    theme.accent,
                );
            }
        }
    }

    // Layer 10: Custom 8px scrollbar with match ticks & cursor tick
    bg_painter.rect_filled(scrollbar_rect, 0.0, theme.canvas);
    bg_painter.line_segment(
        [pos2(scrollbar_rect.left(), scrollbar_rect.top()), pos2(scrollbar_rect.left(), scrollbar_rect.bottom())],
        Stroke::new(1.0, theme.border_subtle),
    );
    if max_scroll_y > 0.0 {
        // Match ticks
        for m in find_matches.iter().take(200) {
            let frac = m.line as f32 / total_lines.max(1) as f32;
            let ty = scrollbar_rect.top() + frac * scrollbar_rect.height();
            bg_painter.line_segment(
                [pos2(scrollbar_rect.left() + 1.0, ty), pos2(scrollbar_rect.right() - 1.0, ty)],
                Stroke::new(1.5, theme.accent),
            );
        }
        // Cursor tick
        let cfrac = doc.selection.head.line as f32 / total_lines.max(1) as f32;
        let cy = scrollbar_rect.top() + cfrac * scrollbar_rect.height();
        bg_painter.line_segment(
            [pos2(scrollbar_rect.left() + 1.0, cy), pos2(scrollbar_rect.right() - 1.0, cy)],
            Stroke::new(2.0, theme.text_secondary),
        );

        let total_px = max_scroll_y + text_rect.height();
        let thumb_h = ((text_rect.height() / total_px) * scrollbar_rect.height()).clamp(24.0, scrollbar_rect.height());
        let thumb_y = scrollbar_rect.top() + (pane.scroll_y / max_scroll_y) * (scrollbar_rect.height() - thumb_h);
        let thumb_rect = Rect::from_min_size(
            pos2(scrollbar_rect.left() + 1.0, thumb_y),
            vec2(scrollbar_w - 2.0, thumb_h),
        );
        let sb_resp = ui.interact(
            scrollbar_rect,
            ui.id().with(("editor_sb", pane.id.0)),
            Sense::click_and_drag(),
        );
        let thumb_col = if sb_resp.hovered() || sb_resp.dragged() {
            theme.text_muted
        } else {
            theme.border
        };
        bg_painter.rect_filled(thumb_rect, 1.0, thumb_col);

        if sb_resp.dragged() || sb_resp.clicked() {
            if let Some(pos) = sb_resp.interact_pointer_pos() {
                let frac = ((pos.y - scrollbar_rect.top() - thumb_h * 0.5)
                    / (scrollbar_rect.height() - thumb_h).max(1.0))
                .clamp(0.0, 1.0);
                pane.scroll_y = frac * max_scroll_y;
            }
        }
    }

    // Mouse interaction on text_rect & gutter_rect
    let text_resp = ui.interact(
        text_rect,
        ui.id().with(("editor_text", pane.id.0)),
        Sense::click_and_drag(),
    );
    if text_resp.hovered() && !over_find {
        ctx.set_cursor_icon(CursorIcon::Text);
    }

    let gutter_resp = ui.interact(
        gutter_rect,
        ui.id().with(("editor_gutter", pane.id.0)),
        Sense::click_and_drag(),
    );

    if !over_find {
        if gutter_resp.clicked() || gutter_resp.dragged() {
            actions.push(EditorAction::FocusPane(pane.id));
            if let Some(pos) = gutter_resp.interact_pointer_pos() {
                let clicked_line = visible_lines
                    .iter()
                    .find(|vl| pos.y >= vl.y_top && pos.y < vl.y_top + vl.height)
                    .map(|vl| vl.line_idx)
                    .unwrap_or_else(|| {
                        ((pane.scroll_y + (pos.y - text_rect.top())) / line_height)
                            .floor()
                            .clamp(0.0, (total_lines - 1) as f32) as usize
                    });
                doc.select_line(clicked_line);
            }
        }

        let pos_at_pointer = |ptr: egui::Pos2| -> Position {
            if let Some(vl) = visible_lines
                .iter()
                .find(|vl| ptr.y >= vl.y_top && ptr.y < vl.y_top + vl.height)
            {
                let rel = vec2(
                    (ptr.x - text_origin_x).max(0.0),
                    (ptr.y - vl.y_top).clamp(0.0, vl.height - 1.0),
                );
                let ccursor = vl.galley.cursor_from_pos(rel).ccursor;
                let doc_col = map_vis_to_doc(&vl.vis_to_doc, ccursor.index);
                Position::new(vl.line_idx, doc_col)
            } else if ptr.y < text_rect.top() {
                Position::new(first_line, 0)
            } else if let Some(last) = visible_lines.last() {
                Position::new(last.line_idx, doc.rope.line_len_chars(last.line_idx))
            } else {
                Position::new(0, 0)
            }
        };

        if text_resp.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
            actions.push(EditorAction::FocusPane(pane.id));
            if let Some(ptr) = ctx.input(|i| i.pointer.interact_pos()) {
                let target = pos_at_pointer(ptr);
                let shift = ctx.input(|i| i.modifiers.shift);
                let now = Instant::now();
                let same_spot = pane
                    .last_click_pos
                    .is_some_and(|p| p.line == target.line && p.col.abs_diff(target.col) <= 2)
                    && pane
                        .last_click_time
                        .is_some_and(|t| now.duration_since(t).as_millis() < 400);

                if same_spot && !shift {
                    pane.click_streak = (pane.click_streak + 1).min(3);
                } else {
                    pane.click_streak = 1;
                }
                pane.last_click_time = Some(now);
                pane.last_click_pos = Some(target);

                match pane.click_streak {
                    2 => doc.select_word_at(target),
                    3 => doc.select_line(target.line),
                    _ => {
                        if shift {
                            doc.selection.head = target;
                        } else {
                            doc.selection = Selection::collapsed(target);
                        }
                    }
                }
                doc.preferred_col = None;
            }
        } else if text_resp.dragged() {
            if let Some(ptr) = text_resp.interact_pointer_pos() {
                let target = pos_at_pointer(ptr);
                doc.selection.head = target;
                doc.preferred_col = None;
            }
        }
    }

    if is_active_pane && !block_input {
        ctx.input(|i| {
            // Keep smooth blinking repaint alive only while cursor is visible in active pane
            if i.focused {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        });
    }
    let _ = max_line_pixel_width;
}

fn handle_editor_keyboard(
    ctx: &egui::Context,
    doc: &mut Document,
    _pane: &mut Pane,
    visible_rows: usize,
    clipboard: &mut Clipboard,
    actions: &mut Vec<EditorAction>,
) {
    let events = ctx.input(|i| i.events.clone());
    for ev in events {
        match ev {
            egui::Event::Text(t) => {
                // Ignore control characters
                if t.chars().all(|c| !c.is_control()) {
                    if t.chars().count() == 1 {
                        if let Some(ch) = t.chars().next() {
                            doc.insert_char_smart(ch);
                        }
                    } else {
                        doc.insert_text(&t);
                    }
                }
            }
            egui::Event::Paste(text) => {
                doc.insert_text(&text);
            }
            egui::Event::Copy => {
                let (text, _) = doc.copy_text();
                clipboard.set_text(&text);
            }
            egui::Event::Cut => {
                let text = doc.cut_text();
                clipboard.set_text(&text);
            }
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let cmd = modifiers.command || modifiers.ctrl;
                let shift = modifiers.shift;
                let alt = modifiers.alt;

                if cmd && !alt {
                    match key {
                        Key::A => doc.select_all(),
                        Key::C => {
                            let (text, _) = doc.copy_text();
                            clipboard.set_text(&text);
                        }
                        Key::X => {
                            let text = doc.cut_text();
                            clipboard.set_text(&text);
                        }
                        Key::V => {
                            let text = clipboard.get_text();
                            if !text.is_empty() {
                                doc.insert_text(&text);
                            }
                        }
                        Key::Z => {
                            if shift {
                                doc.redo();
                            } else {
                                doc.undo();
                            }
                        }
                        Key::Y => {
                            doc.redo();
                        }
                        Key::D => doc.duplicate_line_or_selection(),
                        Key::K if shift => doc.delete_selected_lines(),
                        Key::Slash => doc.toggle_line_comment(),
                        Key::ArrowLeft => doc.move_cursor(Motion::WordLeft, shift),
                        Key::ArrowRight => doc.move_cursor(Motion::WordRight, shift),
                        Key::Home => doc.move_cursor(Motion::DocStart, shift),
                        Key::End => doc.move_cursor(Motion::DocEnd, shift),
                        Key::Backspace => doc.delete_word_backward(),
                        Key::Delete => doc.delete_word_forward(),
                        Key::OpenBracket => doc.unindent_selection(),
                        Key::CloseBracket => doc.indent_selection(),
                        Key::S if !shift => actions.push(EditorAction::SaveDoc(doc.id)),
                        _ => {}
                    }
                } else if alt && !cmd {
                    match key {
                        Key::ArrowUp => doc.move_lines_up(),
                        Key::ArrowDown => doc.move_lines_down(),
                        _ => {}
                    }
                } else if !cmd && !alt {
                    match key {
                        Key::ArrowLeft => doc.move_cursor(Motion::Left, shift),
                        Key::ArrowRight => doc.move_cursor(Motion::Right, shift),
                        Key::ArrowUp => doc.move_cursor(Motion::Up, shift),
                        Key::ArrowDown => doc.move_cursor(Motion::Down, shift),
                        Key::Home => doc.move_cursor(Motion::SmartHome, shift),
                        Key::End => doc.move_cursor(Motion::End, shift),
                        Key::PageUp => doc.move_cursor(Motion::PageUp(visible_rows), shift),
                        Key::PageDown => doc.move_cursor(Motion::PageDown(visible_rows), shift),
                        Key::Backspace => doc.backspace(),
                        Key::Delete => doc.delete_forward(),
                        Key::Enter => doc.insert_newline_auto_indent(),
                        Key::Tab => {
                            if shift {
                                doc.unindent_selection();
                            } else {
                                doc.insert_tab_or_indent();
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_find_bar(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    rect: Rect,
    pane: &mut Pane,
    doc: &mut Document,
    find: &mut FindState,
    theme: &Theme,
    actions: &mut Vec<EditorAction>,
) -> bool {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, theme.elevated);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, theme.border), egui::StrokeKind::Inside);

    let mut focused = false;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(6.0)));

    inner.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let find_resp = ui.add(
            TextEdit::singleline(&mut find.query)
                .hint_text("Find...")
                .font(FontId::monospace(12.0))
                .desired_width(145.0),
        );
        if find.focus_find {
            find_resp.request_focus();
            find.focus_find = false;
        }
        if find_resp.has_focus() {
            focused = true;
        }

        if toggle_chip(ui, "Aa", find.opts.case_sensitive, theme, "Case sensitive").clicked() {
            find.opts.case_sensitive = !find.opts.case_sensitive;
        }
        if toggle_chip(ui, "W", find.opts.whole_word, theme, "Whole word").clicked() {
            find.opts.whole_word = !find.opts.whole_word;
        }

        find.sync_matches(Some(doc));
        let count_str = if find.query.is_empty() {
            "0/0".to_string()
        } else if find.matches.is_empty() {
            "0".to_string()
        } else {
            format!("{}/{}", find.current_match + 1, find.matches.len())
        };
        ui.label(
            egui::RichText::new(count_str)
                .size(11.0)
                .monospace()
                .color(theme.text_secondary),
        );

        if ui.small_button("<").on_hover_text("Previous (Shift+Enter)").clicked() {
            find.jump_prev(doc, pane);
        }
        if ui.small_button(">").on_hover_text("Next (Enter)").clicked() {
            find.jump_next(doc, pane);
        }
        if icon_button(ui, 18.0, Icon::Close, theme.text_secondary, theme.hover, "Close (Esc)")
            .clicked()
        {
            find.open = false;
        }

        if find_resp.has_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if ctx.input(|i| i.modifiers.shift) {
                find.jump_prev(doc, pane);
            } else {
                find.jump_next(doc, pane);
            }
        }
    });

    if find.show_replace {
        inner.add_space(2.0);
        inner.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let rep_resp = ui.add(
                TextEdit::singleline(&mut find.replace_with)
                    .hint_text("Replace...")
                    .font(FontId::monospace(12.0))
                    .desired_width(145.0),
            );
            if rep_resp.has_focus() {
                focused = true;
            }
            if ui.small_button("Replace").clicked() && !find.matches.is_empty() {
                let m = find.matches[find.current_match.min(find.matches.len() - 1)];
                doc.replace_range_chars(m.start_char, m.end_char, &find.replace_with);
                actions.push(EditorAction::DocEdited);
                find.sync_matches(Some(doc));
            }
            if ui.small_button("All").clicked() && !find.matches.is_empty() {
                let all = find.matches.clone();
                for m in all.into_iter().rev() {
                    doc.replace_range_chars(m.start_char, m.end_char, &find.replace_with);
                }
                actions.push(EditorAction::DocEdited);
                find.sync_matches(Some(doc));
            }
        });
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        find.open = false;
    }

    focused
}

fn build_line_layout_job(
    line: &str,
    tokens: &[crate::engine::syntax::TokenSpan],
    tab_width: usize,
    font_id: FontId,
    wrap_width: f32,
    theme: &Theme,
) -> (LayoutJob, Vec<usize>, Vec<usize>) {
    let mut job = LayoutJob::default();
    job.wrap = if wrap_width.is_finite() {
        TextWrapping::wrap_at_width(wrap_width)
    } else {
        TextWrapping::no_max_width()
    };

    let char_len = line.chars().count();
    let mut doc_to_vis = Vec::with_capacity(char_len + 1);
    let mut vis_to_doc = Vec::with_capacity(char_len + 1);
    let mut vis_col = 0usize;
    let mut doc_col = 0usize;

    let mut append_segment = |seg: &str, kind: TokenKind| {
        if seg.is_empty() {
            return;
        }
        let mut expanded = String::with_capacity(seg.len());
        for ch in seg.chars() {
            doc_to_vis.push(vis_col);
            if ch == '\t' {
                let spaces = tab_width - (vis_col % tab_width.max(1));
                for _ in 0..spaces {
                    expanded.push(' ');
                    vis_to_doc.push(doc_col);
                    vis_col += 1;
                }
            } else {
                expanded.push(ch);
                vis_to_doc.push(doc_col);
                vis_col += 1;
            }
            doc_col += 1;
        }
        job.append(
            &expanded,
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: theme.token_color(kind),
                ..Default::default()
            },
        );
    };

    if tokens.is_empty() {
        append_segment(line, TokenKind::Normal);
    } else {
        let mut cursor_b = 0usize;
        for span in tokens {
            let s = span.start.min(line.len());
            let e = span.end.min(line.len());
            if s > cursor_b && line.is_char_boundary(cursor_b) && line.is_char_boundary(s) {
                append_segment(&line[cursor_b..s], TokenKind::Normal);
            }
            if e > s && line.is_char_boundary(s) && line.is_char_boundary(e) {
                append_segment(&line[s..e], span.kind);
            }
            cursor_b = e.max(cursor_b);
        }
        if cursor_b < line.len() && line.is_char_boundary(cursor_b) {
            append_segment(&line[cursor_b..], TokenKind::Normal);
        }
    }

    doc_to_vis.push(vis_col);
    vis_to_doc.push(doc_col);

    (job, doc_to_vis, vis_to_doc)
}

#[inline]
fn map_doc_to_vis(doc_to_vis: &[usize], col: usize) -> usize {
    doc_to_vis
        .get(col)
        .copied()
        .unwrap_or_else(|| doc_to_vis.last().copied().unwrap_or(0))
}

#[inline]
fn map_vis_to_doc(vis_to_doc: &[usize], vis_col: usize) -> usize {
    vis_to_doc
        .get(vis_col)
        .copied()
        .unwrap_or_else(|| vis_to_doc.last().copied().unwrap_or(0))
}

#[allow(clippy::too_many_arguments)]
fn paint_vis_range_highlight(
    painter: &Painter,
    galley: &Galley,
    origin: egui::Pos2,
    vis_start: usize,
    vis_end: usize,
    extend_to_newline: bool,
    char_width: f32,
    line_height: f32,
    fill: Color32,
    stroke: Option<Stroke>,
) {
    let start_pos = galley.pos_from_ccursor(CCursor::new(vis_start));
    let end_pos = galley.pos_from_ccursor(CCursor::new(vis_end));
    let extra_w = if extend_to_newline { char_width * 0.7 } else { 0.0 };

    if (start_pos.min.y - end_pos.min.y).abs() < 1.0 {
        let w = (end_pos.min.x - start_pos.min.x + extra_w).max(if extend_to_newline { char_width * 0.6 } else { 0.0 });
        if w > 0.5 {
            let r = Rect::from_min_size(
                pos2(origin.x + start_pos.min.x, origin.y + start_pos.min.y),
                vec2(w, line_height),
            );
            painter.rect_filled(r, 1.0, fill);
            if let Some(st) = stroke {
                painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Inside);
            }
        }
    } else {
        // Multi-row wrapped selection inside one logical line
        let mut cur_y = start_pos.min.y;
        let max_x = galley.size().x.max(start_pos.min.x + char_width);
        let first_r = Rect::from_min_max(
            pos2(origin.x + start_pos.min.x, origin.y + cur_y),
            pos2(origin.x + max_x, origin.y + cur_y + line_height),
        );
        painter.rect_filled(first_r, 1.0, fill);
        cur_y += line_height;
        while cur_y + 1.0 < end_pos.min.y {
            let mid_r = Rect::from_min_max(
                pos2(origin.x, origin.y + cur_y),
                pos2(origin.x + max_x, origin.y + cur_y + line_height),
            );
            painter.rect_filled(mid_r, 1.0, fill);
            cur_y += line_height;
        }
        let last_r = Rect::from_min_max(
            pos2(origin.x, origin.y + end_pos.min.y),
            pos2(origin.x + end_pos.min.x + extra_w, origin.y + end_pos.min.y + line_height),
        );
        painter.rect_filled(last_r, 1.0, fill);
    }
}
