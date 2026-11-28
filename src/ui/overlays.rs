use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use egui::{pos2, vec2, Align, Align2, Color32, FontId, Key, Layout, Rect, Sense, Stroke, TextEdit};

use crate::engine::document::{DocId, Document};
use crate::engine::search::fuzzy_match;
use crate::engine::workspace::Workspace;
use crate::ui::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerMode {
    OpenFile,
    OpenFolder,
    SaveAs(DocId),
}

#[derive(Debug, Clone)]
pub enum PendingClose {
    Tab {
        pane_id: crate::ui::split::PaneId,
        doc_id: DocId,
    },
    AppQuit,
}

#[derive(Debug, Clone)]
pub struct PathEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

pub enum OverlayState {
    None,
    QuickOpen {
        query: String,
        selected: usize,
        focus: bool,
    },
    CommandPalette {
        query: String,
        selected: usize,
        focus: bool,
    },
    GoToLine {
        input: String,
        focus: bool,
    },
    PathPicker {
        mode: PickerMode,
        current_dir: PathBuf,
        input: String,
        entries: Vec<PathEntry>,
        selected: usize,
        focus: bool,
    },
    UnsavedPrompt {
        pending: PendingClose,
        doc_ids: Vec<DocId>,
    },
}

impl OverlayState {
    pub fn is_open(&self) -> bool {
        !matches!(self, OverlayState::None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    NewBuffer,
    NewScratch,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    ToggleSidebar,
    Find,
    FindReplace,
    WorkspaceSearch,
    GoToLine,
    ToggleWordWrap,
    ToggleRelativeLines,
    ToggleComment,
    TrimWhitespace,
    CycleTheme,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

pub struct CommandDef {
    pub id: CommandId,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const COMMANDS: &[CommandDef] = &[
    CommandDef { id: CommandId::NewBuffer, label: "File: New Buffer", shortcut: "Ctrl+N" },
    CommandDef { id: CommandId::NewScratch, label: "File: New Scratchpad", shortcut: "Ctrl+Alt+N" },
    CommandDef { id: CommandId::OpenFile, label: "File: Open File", shortcut: "Ctrl+O" },
    CommandDef { id: CommandId::OpenFolder, label: "File: Open Folder", shortcut: "Ctrl+Shift+O" },
    CommandDef { id: CommandId::Save, label: "File: Save", shortcut: "Ctrl+S" },
    CommandDef { id: CommandId::SaveAs, label: "File: Save As", shortcut: "Ctrl+Shift+S" },
    CommandDef { id: CommandId::SaveAll, label: "File: Save All", shortcut: "Ctrl+Alt+S" },
    CommandDef { id: CommandId::CloseTab, label: "View: Close Tab", shortcut: "Ctrl+W" },
    CommandDef { id: CommandId::SplitVertical, label: "View: Split Right", shortcut: "Ctrl+\\" },
    CommandDef { id: CommandId::SplitHorizontal, label: "View: Split Down", shortcut: "Ctrl+Shift+\\" },
    CommandDef { id: CommandId::ClosePane, label: "View: Close Split Pane", shortcut: "Ctrl+Shift+W" },
    CommandDef { id: CommandId::ToggleSidebar, label: "View: Toggle Sidebar", shortcut: "Ctrl+B" },
    CommandDef { id: CommandId::Find, label: "Search: Find in File", shortcut: "Ctrl+F" },
    CommandDef { id: CommandId::FindReplace, label: "Search: Find and Replace", shortcut: "Ctrl+H" },
    CommandDef { id: CommandId::WorkspaceSearch, label: "Search: Find in Workspace", shortcut: "Ctrl+Shift+F" },
    CommandDef { id: CommandId::GoToLine, label: "Navigate: Go to Line", shortcut: "Ctrl+G" },
    CommandDef { id: CommandId::ToggleWordWrap, label: "Editor: Toggle Word Wrap", shortcut: "Alt+Z" },
    CommandDef { id: CommandId::ToggleRelativeLines, label: "Editor: Toggle Relative Line Numbers", shortcut: "" },
    CommandDef { id: CommandId::ToggleComment, label: "Editor: Toggle Line Comment", shortcut: "Ctrl+/" },
    CommandDef { id: CommandId::TrimWhitespace, label: "Editor: Trim Trailing Whitespace", shortcut: "" },
    CommandDef { id: CommandId::CycleTheme, label: "Theme: Cycle Theme", shortcut: "" },
    CommandDef { id: CommandId::ZoomIn, label: "View: Zoom In", shortcut: "Ctrl+=" },
    CommandDef { id: CommandId::ZoomOut, label: "View: Zoom Out", shortcut: "Ctrl+-" },
    CommandDef { id: CommandId::ZoomReset, label: "View: Reset Zoom", shortcut: "Ctrl+0" },
];

pub enum OverlayAction {
    Close,
    OpenWorkspaceFile(PathBuf, bool),
    FocusOpenDoc(DocId, bool),
    RunCommand(CommandId),
    JumpToLine(usize, usize),
    ConfirmPathPicker(PickerMode, PathBuf),
    RequestOsDialog(PickerMode),
    UnsavedSaveAll(PendingClose),
    UnsavedDiscard(PendingClose),
}

pub fn list_dir_entries(dir: &PathBuf) -> Vec<PathEntry> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    if let Some(parent) = dir.parent() {
        dirs.push(PathEntry {
            name: "..".to_string(),
            path: parent.to_path_buf(),
            is_dir: true,
        });
    }
    if let Ok(read) = fs::read_dir(dir) {
        let mut d_items = Vec::new();
        let mut f_items = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                d_items.push(PathEntry { name, path, is_dir: true });
            } else {
                f_items.push(PathEntry { name, path, is_dir: false });
            }
        }
        d_items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        f_items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        dirs.extend(d_items);
        files.extend(f_items);
    }
    dirs.extend(files);
    dirs
}

pub fn render_overlay(
    ctx: &egui::Context,
    screen_rect: Rect,
    overlay: &mut OverlayState,
    docs: &HashMap<DocId, Document>,
    workspace: &Workspace,
    theme: &Theme,
) -> Option<OverlayAction> {
    if !overlay.is_open() {
        return None;
    }

    let mut result_action: Option<OverlayAction> = None;

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        return Some(OverlayAction::Close);
    }

    egui::Area::new(egui::Id::new("slate_overlay_layer"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen_rect.size());
            // Subtle backdrop
            let backdrop_resp = ui.allocate_rect(screen_rect, Sense::click());
            ui.painter().rect_filled(
                screen_rect,
                0.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
            if backdrop_resp.clicked() {
                result_action = Some(OverlayAction::Close);
            }

            match overlay {
                OverlayState::None => {}
                OverlayState::QuickOpen {
                    query,
                    selected,
                    focus,
                } => {
                    if let Some(act) = render_quick_open(
                        ctx,
                        ui,
                        screen_rect,
                        query,
                        selected,
                        focus,
                        docs,
                        workspace,
                        theme,
                    ) {
                        result_action = Some(act);
                    }
                }
                OverlayState::CommandPalette {
                    query,
                    selected,
                    focus,
                } => {
                    if let Some(act) = render_command_palette(
                        ctx,
                        ui,
                        screen_rect,
                        query,
                        selected,
                        focus,
                        theme,
                    ) {
                        result_action = Some(act);
                    }
                }
                OverlayState::GoToLine { input, focus } => {
                    if let Some(act) =
                        render_go_to_line(ctx, ui, screen_rect, input, focus, theme)
                    {
                        result_action = Some(act);
                    }
                }
                OverlayState::PathPicker {
                    mode,
                    current_dir,
                    input,
                    entries,
                    selected,
                    focus,
                } => {
                    if let Some(act) = render_path_picker(
                        ctx,
                        ui,
                        screen_rect,
                        *mode,
                        current_dir,
                        input,
                        entries,
                        selected,
                        focus,
                        theme,
                    ) {
                        result_action = Some(act);
                    }
                }
                OverlayState::UnsavedPrompt { pending, doc_ids } => {
                    if let Some(act) =
                        render_unsaved_prompt(ui, screen_rect, pending, doc_ids, docs, theme)
                    {
                        result_action = Some(act);
                    }
                }
            }
        });

    result_action
}

fn modal_frame(ui: &mut egui::Ui, rect: Rect, theme: &Theme) {
    ui.painter().rect_filled(rect, 3.0, theme.elevated);
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0, theme.border), egui::StrokeKind::Inside);
}

#[allow(clippy::too_many_arguments)]
fn render_quick_open(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    screen: Rect,
    query: &mut String,
    selected: &mut usize,
    focus: &mut bool,
    docs: &HashMap<DocId, Document>,
    workspace: &Workspace,
    theme: &Theme,
) -> Option<OverlayAction> {
    let w = (screen.width() - 40.0).min(580.0);
    let h = (screen.height() - 80.0).min(420.0);
    let modal_rect = Rect::from_min_size(
        pos2(screen.center().x - w * 0.5, screen.top() + 56.0),
        vec2(w, h),
    );
    modal_frame(ui, modal_rect, theme);

    enum Candidate {
        OpenDoc(DocId, String, Vec<usize>, i32),
        WorkspaceFile(PathBuf, String, Vec<usize>, i32),
    }

    let mut items: Vec<Candidate> = Vec::new();
    for doc in docs.values() {
        let label = doc
            .path
            .as_ref()
            .map(|p| workspace.relative_display(p))
            .unwrap_or_else(|| doc.title.clone());
        if let Some((score, idxs)) = fuzzy_match(query, &label) {
            items.push(Candidate::OpenDoc(doc.id, label, idxs, score + 25));
        }
    }

    if let Some(root) = &workspace.root {
        for rel in &workspace.indexed_files {
            let full = root.join(rel);
            if docs.values().any(|d| d.path.as_ref() == Some(&full)) {
                continue;
            }
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if let Some((score, idxs)) = fuzzy_match(query, &rel_str) {
                items.push(Candidate::WorkspaceFile(full, rel_str, idxs, score));
            }
        }
    }

    items.sort_by(|a, b| {
        let sa = match a {
            Candidate::OpenDoc(_, _, _, s) | Candidate::WorkspaceFile(_, _, _, s) => *s,
        };
        let sb = match b {
            Candidate::OpenDoc(_, _, _, s) | Candidate::WorkspaceFile(_, _, _, s) => *s,
        };
        sb.cmp(&sa)
    });
    items.truncate(100);

    if items.is_empty() {
        *selected = 0;
    } else if *selected >= items.len() {
        *selected = items.len() - 1;
    }

    let mut action = None;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(modal_rect.shrink(10.0)));
    let resp = inner.add(
        TextEdit::singleline(query)
            .hint_text("Type file name or path (Ctrl+Enter to open in split)...")
            .font(FontId::monospace(13.0))
            .desired_width(f32::INFINITY),
    );
    if *focus {
        resp.request_focus();
        *focus = false;
    }

    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !items.is_empty() {
        *selected = (*selected + 1) % items.len();
    } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !items.is_empty() {
        *selected = if *selected == 0 { items.len() - 1 } else { *selected - 1 };
    }

    let split_mod = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        if let Some(item) = items.get(*selected) {
            action = Some(match item {
                Candidate::OpenDoc(id, _, _, _) => OverlayAction::FocusOpenDoc(*id, split_mod),
                Candidate::WorkspaceFile(p, _, _, _) => {
                    OverlayAction::OpenWorkspaceFile(p.clone(), split_mod)
                }
            });
        }
    }

    inner.add_space(6.0);
    egui::ScrollArea::vertical()
        .id_salt("quick_open_scroll")
        .auto_shrink([false, false])
        .show(&mut inner, |ui| {
            for (idx, item) in items.iter().enumerate() {
                let (label, idxs, is_open_buf) = match item {
                    Candidate::OpenDoc(_, l, i, _) => (l.as_str(), i.as_slice(), true),
                    Candidate::WorkspaceFile(_, l, i, _) => (l.as_str(), i.as_slice(), false),
                };
                let (row_r, r_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                if idx == *selected {
                    ui.painter().rect_filled(row_r, 2.0, theme.hover);
                } else if r_resp.hovered() {
                    ui.painter().rect_filled(row_r, 2.0, theme.chrome);
                }

                paint_fuzzy_label(
                    ui.painter(),
                    pos2(row_r.left() + 8.0, row_r.center().y),
                    label,
                    idxs,
                    FontId::monospace(12.5),
                    theme.text,
                    theme.accent,
                );
                if is_open_buf {
                    ui.painter().text(
                        pos2(row_r.right() - 8.0, row_r.center().y),
                        Align2::RIGHT_CENTER,
                        "open",
                        FontId::proportional(10.5),
                        theme.text_muted,
                    );
                }
                if r_resp.clicked() {
                    action = Some(match item {
                        Candidate::OpenDoc(id, _, _, _) => {
                            OverlayAction::FocusOpenDoc(*id, split_mod)
                        }
                        Candidate::WorkspaceFile(p, _, _, _) => {
                            OverlayAction::OpenWorkspaceFile(p.clone(), split_mod)
                        }
                    });
                }
            }
        });

    action
}

fn render_command_palette(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    screen: Rect,
    query: &mut String,
    selected: &mut usize,
    focus: &mut bool,
    theme: &Theme,
) -> Option<OverlayAction> {
    let w = (screen.width() - 40.0).min(560.0);
    let h = (screen.height() - 80.0).min(420.0);
    let modal_rect = Rect::from_min_size(
        pos2(screen.center().x - w * 0.5, screen.top() + 56.0),
        vec2(w, h),
    );
    modal_frame(ui, modal_rect, theme);

    let mut matches: Vec<(&CommandDef, Vec<usize>, i32)> = COMMANDS
        .iter()
        .filter_map(|cmd| fuzzy_match(query, cmd.label).map(|(s, idxs)| (cmd, idxs, s)))
        .collect();
    matches.sort_by(|a, b| b.2.cmp(&a.2));

    if matches.is_empty() {
        *selected = 0;
    } else if *selected >= matches.len() {
        *selected = matches.len() - 1;
    }

    let mut action = None;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(modal_rect.shrink(10.0)));
    let resp = inner.add(
        TextEdit::singleline(query)
            .hint_text("Type a command...")
            .font(FontId::proportional(13.0))
            .desired_width(f32::INFINITY),
    );
    if *focus {
        resp.request_focus();
        *focus = false;
    }

    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !matches.is_empty() {
        *selected = (*selected + 1) % matches.len();
    } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !matches.is_empty() {
        *selected = if *selected == 0 { matches.len() - 1 } else { *selected - 1 };
    }
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        if let Some((cmd, _, _)) = matches.get(*selected) {
            action = Some(OverlayAction::RunCommand(cmd.id));
        }
    }

    inner.add_space(6.0);
    egui::ScrollArea::vertical()
        .id_salt("cmd_palette_scroll")
        .auto_shrink([false, false])
        .show(&mut inner, |ui| {
            for (idx, (cmd, idxs, _)) in matches.iter().enumerate() {
                let (row_r, r_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
                if idx == *selected {
                    ui.painter().rect_filled(row_r, 2.0, theme.hover);
                } else if r_resp.hovered() {
                    ui.painter().rect_filled(row_r, 2.0, theme.chrome);
                }
                paint_fuzzy_label(
                    ui.painter(),
                    pos2(row_r.left() + 8.0, row_r.center().y),
                    cmd.label,
                    idxs,
                    FontId::proportional(12.5),
                    theme.text,
                    theme.accent,
                );
                if !cmd.shortcut.is_empty() {
                    ui.painter().text(
                        pos2(row_r.right() - 8.0, row_r.center().y),
                        Align2::RIGHT_CENTER,
                        cmd.shortcut,
                        FontId::monospace(11.0),
                        theme.text_muted,
                    );
                }
                if r_resp.clicked() {
                    action = Some(OverlayAction::RunCommand(cmd.id));
                }
            }
        });

    action
}

fn render_go_to_line(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    screen: Rect,
    input: &mut String,
    focus: &mut bool,
    theme: &Theme,
) -> Option<OverlayAction> {
    let modal_rect = Rect::from_min_size(
        pos2(screen.center().x - 190.0, screen.top() + 56.0),
        vec2(380.0, 62.0),
    );
    modal_frame(ui, modal_rect, theme);

    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(modal_rect.shrink(10.0)));
    inner.label(
        egui::RichText::new("Go to Line (line or line:col)")
            .size(11.5)
            .color(theme.text_secondary),
    );
    let resp = inner.add(
        TextEdit::singleline(input)
            .hint_text("e.g. 120 or 120:8")
            .font(FontId::monospace(13.0))
            .desired_width(f32::INFINITY),
    );
    if *focus {
        resp.request_focus();
        *focus = false;
    }

    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        let trimmed = input.trim();
        let mut parts = trimmed.split(':');
        if let Some(line_s) = parts.next() {
            if let Ok(line_1) = line_s.trim().parse::<usize>() {
                let col_1 = parts
                    .next()
                    .and_then(|c| c.trim().parse::<usize>().ok())
                    .unwrap_or(1);
                return Some(OverlayAction::JumpToLine(
                    line_1.saturating_sub(1),
                    col_1.saturating_sub(1),
                ));
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn render_path_picker(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    screen: Rect,
    mode: PickerMode,
    current_dir: &mut PathBuf,
    input: &mut String,
    entries: &mut Vec<PathEntry>,
    selected: &mut usize,
    focus: &mut bool,
    theme: &Theme,
) -> Option<OverlayAction> {
    let w = (screen.width() - 40.0).min(640.0);
    let h = (screen.height() - 80.0).min(460.0);
    let modal_rect = Rect::from_min_size(
        pos2(screen.center().x - w * 0.5, screen.top() + 48.0),
        vec2(w, h),
    );
    modal_frame(ui, modal_rect, theme);

    let title = match mode {
        PickerMode::OpenFile => "Open File",
        PickerMode::OpenFolder => "Open Folder",
        PickerMode::SaveAs(_) => "Save File As",
    };

    let mut action = None;
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(modal_rect.shrink(10.0)));

    inner.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(13.0).strong().color(theme.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("OS Dialog").clicked() {
                action = Some(OverlayAction::RequestOsDialog(mode));
            }
        });
    });

    inner.add_space(4.0);
    let resp = inner.add(
        TextEdit::singleline(input)
            .font(FontId::monospace(12.5))
            .desired_width(f32::INFINITY),
    );
    if *focus {
        resp.request_focus();
        *focus = false;
    }

    if resp.changed() {
        let p = PathBuf::from(input.trim());
        if p.is_dir() && (input.ends_with('/') || input.ends_with('\\')) {
            *current_dir = p;
            *entries = list_dir_entries(current_dir);
            *selected = 0;
        }
    }

    // Filter entries based on trailing filename fragment if inside current_dir
    let dir_str = format!("{}/", current_dir.display().to_string().trim_end_matches(['/', '\\']));
    let filter_term = if let Some(rest) = input.strip_prefix(&dir_str) {
        rest.to_lowercase()
    } else {
        String::new()
    };

    let filtered: Vec<PathEntry> = entries
        .iter()
        .filter(|e| {
            if mode == PickerMode::OpenFolder && !e.is_dir {
                return false;
            }
            if filter_term.is_empty() || e.name == ".." {
                true
            } else {
                e.name.to_lowercase().contains(&filter_term)
            }
        })
        .cloned()
        .collect();

    if filtered.is_empty() {
        *selected = 0;
    } else if *selected >= filtered.len() {
        *selected = filtered.len() - 1;
    }

    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !filtered.is_empty() {
        *selected = (*selected + 1) % filtered.len();
    } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !filtered.is_empty() {
        *selected = if *selected == 0 { filtered.len() - 1 } else { *selected - 1 };
    }

    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        let candidate = PathBuf::from(input.trim());
        match mode {
            PickerMode::SaveAs(_) => {
                if !input.trim().is_empty() && !candidate.is_dir() {
                    return Some(OverlayAction::ConfirmPathPicker(mode, candidate));
                }
            }
            PickerMode::OpenFolder => {
                if candidate.is_dir() {
                    return Some(OverlayAction::ConfirmPathPicker(mode, candidate));
                }
                return Some(OverlayAction::ConfirmPathPicker(mode, current_dir.clone()));
            }
            PickerMode::OpenFile => {
                if candidate.is_file() {
                    return Some(OverlayAction::ConfirmPathPicker(mode, candidate));
                }
                if let Some(entry) = filtered.get(*selected) {
                    if entry.is_dir {
                        *current_dir = entry.path.clone();
                        *input = format!("{}/", current_dir.display().to_string().trim_end_matches(['/', '\\']));
                        *entries = list_dir_entries(current_dir);
                        *selected = 0;
                    } else {
                        return Some(OverlayAction::ConfirmPathPicker(mode, entry.path.clone()));
                    }
                }
            }
        }
    }

    inner.add_space(6.0);
    let list_h = (modal_rect.height() - 108.0).max(100.0);
    egui::ScrollArea::vertical()
        .id_salt("path_picker_scroll")
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(&mut inner, |ui| {
            for (idx, entry) in filtered.iter().enumerate() {
                let (row_r, r_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::click());
                if idx == *selected {
                    ui.painter().rect_filled(row_r, 2.0, theme.hover);
                } else if r_resp.hovered() {
                    ui.painter().rect_filled(row_r, 2.0, theme.chrome);
                }
                let prefix = if entry.is_dir { "[DIR] " } else { "      " };
                let col = if entry.is_dir { theme.accent } else { theme.text };
                ui.painter().text(
                    pos2(row_r.left() + 8.0, row_r.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}{}", prefix, entry.name),
                    FontId::monospace(12.0),
                    col,
                );

                if r_resp.clicked() {
                    if entry.is_dir {
                        *current_dir = entry.path.clone();
                        *input = format!("{}/", current_dir.display().to_string().trim_end_matches(['/', '\\']));
                        *entries = list_dir_entries(current_dir);
                        *selected = 0;
                    } else {
                        action = Some(OverlayAction::ConfirmPathPicker(mode, entry.path.clone()));
                    }
                }
            }
        });

    inner.add_space(6.0);
    inner.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Cancel").clicked() {
                action = Some(OverlayAction::Close);
            }
            let confirm_label = match mode {
                PickerMode::OpenFolder => "Select Current Folder",
                PickerMode::SaveAs(_) => "Save",
                PickerMode::OpenFile => "Open",
            };
            if ui.button(confirm_label).clicked() {
                let target = if mode == PickerMode::OpenFolder && !PathBuf::from(input.trim()).is_dir() {
                    current_dir.clone()
                } else {
                    PathBuf::from(input.trim())
                };
                action = Some(OverlayAction::ConfirmPathPicker(mode, target));
            }
        });
    });

    action
}

fn render_unsaved_prompt(
    ui: &mut egui::Ui,
    screen: Rect,
    pending: &PendingClose,
    doc_ids: &[DocId],
    docs: &HashMap<DocId, Document>,
    theme: &Theme,
) -> Option<OverlayAction> {
    let modal_rect = Rect::from_center_size(screen.center(), vec2(400.0, 140.0));
    modal_frame(ui, modal_rect, theme);

    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(modal_rect.shrink(14.0)));
    inner.label(
        egui::RichText::new("Unsaved Changes")
            .size(14.0)
            .strong()
            .color(theme.text),
    );
    inner.add_space(6.0);

    let names: Vec<String> = doc_ids
        .iter()
        .filter_map(|id| docs.get(id).map(|d| d.title.clone()))
        .collect();
    let msg = if names.len() == 1 {
        format!("Save changes to '{}' before closing?", names[0])
    } else {
        format!("Save changes to {} modified buffers before closing?", names.len())
    };
    inner.label(egui::RichText::new(msg).size(12.5).color(theme.text_secondary));
    inner.add_space(18.0);

    let mut action = None;
    inner.horizontal(|ui| {
        if ui.button("Save").clicked() {
            action = Some(OverlayAction::UnsavedSaveAll(pending.clone()));
        }
        if ui.button("Don't Save").clicked() {
            action = Some(OverlayAction::UnsavedDiscard(pending.clone()));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Cancel").clicked() {
                action = Some(OverlayAction::Close);
            }
        });
    });
    action
}

fn paint_fuzzy_label(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    matched_indices: &[usize],
    font_id: FontId,
    base_color: Color32,
    match_color: Color32,
) {
    let mut job = egui::text::LayoutJob::default();
    for (ci, ch) in text.chars().enumerate() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let color = if matched_indices.contains(&ci) {
            match_color
        } else {
            base_color
        };
        job.append(
            s,
            0.0,
            egui::TextFormat {
                font_id: font_id.clone(),
                color,
                ..Default::default()
            },
        );
    }
    let galley = painter.layout_job(job);
    painter.galley(pos2(pos.x, pos.y - galley.size().y * 0.5), galley, base_color);
}
