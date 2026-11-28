use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use egui::{pos2, vec2, Align, Color32, CursorIcon, FontId, Layout, Rect, Sense, Stroke, TextEdit};

use crate::engine::search::{
    spawn_workspace_search, SearchOptions, WorkspaceSearchEvent, WorkspaceSearchResult,
};
use crate::engine::syntax::Language;
use crate::engine::workspace::Workspace;
use crate::ui::icons::{icon_button, language_dot_color, paint_icon, Icon};
use crate::ui::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Search,
}

pub enum SidebarAction {
    OpenFile(PathBuf, bool),
    OpenFileAt(PathBuf, usize, usize),
    OpenFolderDialog,
    CreateFile(PathBuf),
    RefreshWorkspace,
}

pub struct SidebarState {
    pub open: bool,
    pub width: f32,
    pub active_tab: SidebarTab,
    pub creating_file: bool,
    pub new_file_name: String,
    pub focus_new_file: bool,
    pub search_query: String,
    pub search_opts: SearchOptions,
    pub focus_search: bool,
    pub search_results: Vec<WorkspaceSearchResult>,
    pub files_scanned: usize,
    pub searching: bool,
    search_rx: Option<Receiver<WorkspaceSearchEvent>>,
    search_cancel: Option<Arc<AtomicBool>>,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self::new()
    }
}

impl SidebarState {
    pub fn new() -> Self {
        Self {
            open: true,
            width: 240.0,
            active_tab: SidebarTab::Files,
            creating_file: false,
            new_file_name: String::new(),
            focus_new_file: false,
            search_query: String::new(),
            search_opts: SearchOptions::default(),
            focus_search: false,
            search_results: Vec::new(),
            files_scanned: 0,
            searching: false,
            search_rx: None,
            search_cancel: None,
        }
    }

    pub fn poll_search(&mut self) -> bool {
        let mut updated = false;
        let mut finished = false;
        if let Some(rx) = &self.search_rx {
            while let Ok(ev) = rx.try_recv() {
                updated = true;
                match ev {
                    WorkspaceSearchEvent::Batch(items) => {
                        self.search_results.extend(items);
                    }
                    WorkspaceSearchEvent::Done { files_scanned } => {
                        self.files_scanned = files_scanned;
                        self.searching = false;
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.search_rx = None;
        }
        updated
    }

    pub fn trigger_search(&mut self, workspace: &Workspace) {
        if let Some(cancel) = &self.search_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        self.search_results.clear();
        self.files_scanned = 0;

        let Some(root) = workspace.root.clone() else {
            self.searching = false;
            return;
        };
        if self.search_query.trim().is_empty() {
            self.searching = false;
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.search_rx = Some(spawn_workspace_search(
            root,
            self.search_query.clone(),
            self.search_opts,
            Arc::clone(&cancel),
        ));
        self.search_cancel = Some(cancel);
        self.searching = true;
    }
}

pub fn render_sidebar(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut SidebarState,
    workspace: &mut Workspace,
    active_file_path: Option<&PathBuf>,
    theme: &Theme,
) -> Vec<SidebarAction> {
    let mut actions = Vec::new();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.chrome);
    painter.line_segment(
        [pos2(rect.right() - 0.5, rect.top()), pos2(rect.right() - 0.5, rect.bottom())],
        Stroke::new(1.0, theme.border),
    );

    // Header (30px)
    let header_rect = Rect::from_min_max(rect.min, pos2(rect.right() - 1.0, rect.top() + 30.0));
    painter.line_segment(
        [pos2(header_rect.left(), header_rect.bottom()), pos2(header_rect.right(), header_rect.bottom())],
        Stroke::new(1.0, theme.border),
    );

    let mut header_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect.shrink2(vec2(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    header_ui.spacing_mut().item_spacing.x = 12.0;

    for (tab, label) in [(SidebarTab::Files, "FILES"), (SidebarTab::Search, "SEARCH")] {
        let selected = state.active_tab == tab;
        let color = if selected { theme.text } else { theme.text_secondary };
        let resp = header_ui.add(
            egui::Label::new(egui::RichText::new(label).size(11.0).strong().color(color))
                .sense(Sense::click()),
        );
        if selected {
            let r = resp.rect;
            header_ui.painter().line_segment(
                [pos2(r.left(), header_rect.bottom() - 1.0), pos2(r.right(), header_rect.bottom() - 1.0)],
                Stroke::new(2.0, theme.accent),
            );
        }
        if resp.clicked() {
            state.active_tab = tab;
            if tab == SidebarTab::Search {
                state.focus_search = true;
            }
        }
    }

    header_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(
            ui,
            22.0,
            Icon::Folder,
            theme.text_secondary,
            theme.hover,
            "Open Folder (Ctrl+Shift+O)",
        )
        .clicked()
        {
            actions.push(SidebarAction::OpenFolderDialog);
        }
        if workspace.root.is_some()
            && icon_button(
                ui,
                22.0,
                Icon::Plus,
                theme.text_secondary,
                theme.hover,
                "New File in Workspace",
            )
            .clicked()
        {
            state.active_tab = SidebarTab::Files;
            state.creating_file = true;
            state.new_file_name.clear();
            state.focus_new_file = true;
        }
    });

    let body_rect = Rect::from_min_max(
        pos2(rect.left(), header_rect.bottom() + 1.0),
        pos2(rect.right() - 1.0, rect.bottom()),
    );
    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));

    match state.active_tab {
        SidebarTab::Files => {
            render_files_tab(
                ctx,
                &mut body_ui,
                body_rect,
                state,
                workspace,
                active_file_path,
                theme,
                &mut actions,
            );
        }
        SidebarTab::Search => {
            render_search_tab(
                &mut body_ui,
                body_rect,
                state,
                workspace,
                theme,
                &mut actions,
            );
        }
    }

    // Draggable 1px right border resize handle (6px hit target)
    let resize_rect = Rect::from_min_max(
        pos2(rect.right() - 3.0, rect.top()),
        pos2(rect.right() + 3.0, rect.bottom()),
    );
    let resize_resp = ui.interact(
        resize_rect,
        egui::Id::new("sidebar_resize"),
        Sense::drag(),
    );
    if resize_resp.hovered() || resize_resp.dragged() {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if resize_resp.dragged() {
        state.width = (state.width + resize_resp.drag_delta().x).clamp(180.0, 440.0);
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn render_files_tab(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut SidebarState,
    workspace: &mut Workspace,
    active_file_path: Option<&PathBuf>,
    theme: &Theme,
    actions: &mut Vec<SidebarAction>,
) {
    if workspace.root.is_none() {
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(14.0)));
        inner.add_space(12.0);
        inner.label(
            egui::RichText::new("No folder open")
                .size(12.5)
                .color(theme.text_secondary),
        );
        inner.add_space(8.0);
        if inner
            .button(egui::RichText::new("Open Folder").size(12.0))
            .clicked()
        {
            actions.push(SidebarAction::OpenFolderDialog);
        }
        return;
    }

    // Workspace header strip
    let ws_strip = Rect::from_min_size(rect.min, vec2(rect.width(), 26.0));
    let mut strip_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(ws_strip.shrink2(vec2(10.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    strip_ui.label(
        egui::RichText::new(workspace.root_name.to_uppercase())
            .size(10.5)
            .strong()
            .color(theme.text_muted),
    );
    strip_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let dot_label = if workspace.show_hidden { ".* on" } else { ".* off" };
        if ui
            .add(
                egui::Label::new(
                    egui::RichText::new(dot_label)
                        .size(10.5)
                        .color(theme.text_muted),
                )
                .sense(Sense::click()),
            )
            .on_hover_text("Toggle hidden dotfiles")
            .clicked()
        {
            workspace.show_hidden = !workspace.show_hidden;
            actions.push(SidebarAction::RefreshWorkspace);
        }
    });

    let mut list_top = ws_strip.bottom();

    if state.creating_file {
        let input_rect = Rect::from_min_size(pos2(rect.left() + 8.0, list_top + 2.0), vec2(rect.width() - 16.0, 24.0));
        let mut inp_ui = ui.new_child(egui::UiBuilder::new().max_rect(input_rect));
        let resp = inp_ui.add(
            TextEdit::singleline(&mut state.new_file_name)
                .hint_text("path/to/file.rs")
                .font(FontId::monospace(12.0))
                .desired_width(f32::INFINITY),
        );
        if state.focus_new_file {
            resp.request_focus();
            state.focus_new_file = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.creating_file = false;
        } else if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            let trimmed = state.new_file_name.trim();
            if !trimmed.is_empty() {
                if let Some(root) = &workspace.root {
                    actions.push(SidebarAction::CreateFile(root.join(trimmed)));
                }
            }
            state.creating_file = false;
        }
        list_top = input_rect.bottom() + 4.0;
    }

    let list_rect = Rect::from_min_max(pos2(rect.left(), list_top), rect.max);
    let mut scroll_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
    let row_h = 22.0;

    egui::ScrollArea::vertical()
        .id_salt("sidebar_files_scroll")
        .auto_shrink([false, false])
        .show_rows(&mut scroll_ui, row_h, workspace.visible_entries.len(), |ui, range| {
            let mut toggle_dir: Option<PathBuf> = None;
            for idx in range {
                let entry = &workspace.visible_entries[idx];
                let (row_rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());

                let is_active = !entry.is_dir && active_file_path == Some(&entry.path);
                if is_active {
                    ui.painter().rect_filled(row_rect, 0.0, theme.elevated);
                    ui.painter().line_segment(
                        [
                            pos2(row_rect.left() + 1.0, row_rect.top() + 2.0),
                            pos2(row_rect.left() + 1.0, row_rect.bottom() - 2.0),
                        ],
                        Stroke::new(2.0, theme.accent),
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(row_rect, 0.0, theme.hover);
                }

                let indent_x = row_rect.left() + 10.0 + (entry.depth as f32) * 14.0;
                let icon_rect = Rect::from_center_size(pos2(indent_x + 5.0, row_rect.center().y), vec2(12.0, 12.0));

                if entry.is_dir {
                    let icon = if entry.expanded {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    };
                    paint_icon(ui.painter(), icon_rect, icon, theme.text_secondary);
                } else {
                    let dot_color = language_dot_color(Language::from_path(&entry.path));
                    ui.painter().circle_filled(icon_rect.center(), 3.0, dot_color);
                }

                let text_color = if is_active {
                    theme.text
                } else if entry.is_dir {
                    theme.text
                } else {
                    theme.text_secondary
                };
                ui.painter().text(
                    pos2(indent_x + 15.0, row_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &entry.name,
                    FontId::proportional(12.5),
                    text_color,
                );

                if resp.clicked() {
                    if entry.is_dir {
                        toggle_dir = Some(entry.path.clone());
                    } else {
                        let open_in_split = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        actions.push(SidebarAction::OpenFile(entry.path.clone(), open_in_split));
                    }
                } else if resp.middle_clicked() && !entry.is_dir {
                    actions.push(SidebarAction::OpenFile(entry.path.clone(), true));
                }
            }
            if let Some(dir) = toggle_dir {
                workspace.toggle_dir(&dir);
            }
        });
}

fn render_search_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut SidebarState,
    workspace: &Workspace,
    theme: &Theme,
    actions: &mut Vec<SidebarAction>,
) {
    let controls_rect = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 56.0));
    let mut ctrl_ui = ui.new_child(egui::UiBuilder::new().max_rect(controls_rect));

    let resp = ctrl_ui.add(
        TextEdit::singleline(&mut state.search_query)
            .hint_text("Search across workspace...")
            .font(FontId::proportional(12.5))
            .desired_width(f32::INFINITY),
    );
    if state.focus_search {
        resp.request_focus();
        state.focus_search = false;
    }

    let mut trigger = resp.lost_focus() && ctrl_ui.input(|i| i.key_pressed(egui::Key::Enter));
    if resp.changed() && state.search_query.trim().len() >= 2 {
        trigger = true;
    }

    ctrl_ui.add_space(4.0);
    ctrl_ui.horizontal(|ui| {
        if toggle_chip(ui, "Aa", state.search_opts.case_sensitive, theme, "Case sensitive").clicked() {
            state.search_opts.case_sensitive = !state.search_opts.case_sensitive;
            trigger = true;
        }
        if toggle_chip(ui, "W", state.search_opts.whole_word, theme, "Whole word").clicked() {
            state.search_opts.whole_word = !state.search_opts.whole_word;
            trigger = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let status = if state.searching {
                "Scanning...".to_string()
            } else if state.search_results.is_empty() {
                format!("{} files", state.files_scanned)
            } else {
                format!("{} hits", state.search_results.len())
            };
            ui.label(egui::RichText::new(status).size(11.0).color(theme.text_muted));
        });
    });

    if trigger {
        state.trigger_search(workspace);
    }

    let list_rect = Rect::from_min_max(pos2(rect.left(), controls_rect.bottom() + 4.0), rect.max);
    let mut scroll_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
    let row_h = 34.0;

    egui::ScrollArea::vertical()
        .id_salt("sidebar_search_scroll")
        .auto_shrink([false, false])
        .show_rows(&mut scroll_ui, row_h, state.search_results.len(), |ui, range| {
            for idx in range {
                let hit = &state.search_results[idx];
                let (row_rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row_rect, 0.0, theme.hover);
                }
                let loc = format!("{}:{}", hit.rel_path, hit.line + 1);
                ui.painter().text(
                    pos2(row_rect.left() + 10.0, row_rect.top() + 9.0),
                    egui::Align2::LEFT_CENTER,
                    loc,
                    FontId::proportional(11.0),
                    theme.accent,
                );
                ui.painter().text(
                    pos2(row_rect.left() + 10.0, row_rect.top() + 24.0),
                    egui::Align2::LEFT_CENTER,
                    &hit.preview,
                    FontId::monospace(11.0),
                    theme.text_secondary,
                );
                if resp.clicked() {
                    actions.push(SidebarAction::OpenFileAt(hit.path.clone(), hit.line, hit.col));
                }
            }
        });
}

pub fn toggle_chip(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    theme: &Theme,
    tooltip: &str,
) -> egui::Response {
    let fill = if active { theme.elevated } else { Color32::TRANSPARENT };
    let border = if active { theme.accent } else { theme.border };
    let text_col = if active { theme.accent } else { theme.text_secondary };
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 20.0), Sense::click());
    ui.painter().rect_filled(rect, 2.0, fill);
    ui.painter()
        .rect_stroke(rect, 2.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::monospace(11.0),
        text_col,
    );
    resp.on_hover_text(tooltip)
}
