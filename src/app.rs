use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use egui::{pos2, Key, Modifiers, Rect};

use crate::engine::document::{DocId, Document, IndentStyle, Position, Selection};
use crate::engine::rope::LineEnding;
use crate::engine::session::{load_session, save_session, ScratchSession, SessionData};
use crate::engine::workspace::Workspace;
use crate::platform::{open_native_file_dialog, session_file_path, Clipboard, DialogKind};
use crate::ui::editor_view::{render_split_node, EditorAction, FindState, RenderViewCtx};
use crate::ui::fonts::configure_fonts;
use crate::ui::overlays::{
    list_dir_entries, render_overlay, CommandId, OverlayAction, OverlayState, PendingClose,
    PickerMode,
};
use crate::ui::sidebar::{render_sidebar, SidebarAction, SidebarState, SidebarTab};
use crate::ui::split::{PaneId, SplitDir, SplitTree};
use crate::ui::status_bar::{render_status_bar, StatusAction};
use crate::ui::theme::{apply_theme, ThemeId};

pub struct SlateApp {
    docs: HashMap<DocId, Document>,
    next_doc_id: u64,
    untitled_counter: usize,
    scratch_counter: usize,
    splits: SplitTree,
    active_pane: PaneId,
    workspace: Workspace,
    sidebar: SidebarState,
    find: FindState,
    overlay: OverlayState,
    theme_id: ThemeId,
    font_size: f32,
    word_wrap: bool,
    relative_line_numbers: bool,
    clipboard: Clipboard,
    pending_os_dialog: Option<(PickerMode, Receiver<Option<PathBuf>>)>,
    flash: Option<(String, Instant)>,
    last_session_save: Instant,
    session_dirty: bool,
    confirmed_quit: bool,
}

impl SlateApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup_paths: Vec<PathBuf>) -> Self {
        configure_fonts(&cc.egui_ctx);

        let mut app = Self {
            docs: HashMap::new(),
            next_doc_id: 1,
            untitled_counter: 1,
            scratch_counter: 1,
            splits: SplitTree::new(None),
            active_pane: PaneId(1),
            workspace: Workspace::new(),
            sidebar: SidebarState::new(),
            find: FindState::default(),
            overlay: OverlayState::None,
            theme_id: ThemeId::Graphite,
            font_size: 14.0,
            word_wrap: false,
            relative_line_numbers: false,
            clipboard: Clipboard::new(),
            pending_os_dialog: None,
            flash: None,
            last_session_save: Instant::now(),
            session_dirty: false,
            confirmed_quit: false,
        };

        if startup_paths.is_empty() {
            app.restore_session();
        } else {
            app.open_startup_paths(startup_paths);
        }

        if app.docs.is_empty() {
            let doc_id = app.create_scratch_buffer();
            if let Some(p) = app.splits.find_pane_mut(app.active_pane) {
                p.open_doc(doc_id);
            }
        }

        apply_theme(&cc.egui_ctx, &app.theme_id.palette());
        app
    }

    fn alloc_doc_id(&mut self) -> DocId {
        let id = DocId(self.next_doc_id);
        self.next_doc_id += 1;
        id
    }

    fn set_flash(&mut self, msg: impl Into<String>) {
        self.flash = Some((msg.into(), Instant::now()));
    }

    fn open_startup_paths(&mut self, paths: Vec<PathBuf>) {
        let mut first_dir: Option<PathBuf> = None;
        let mut files = Vec::new();
        for p in paths {
            if p.is_dir() {
                if first_dir.is_none() {
                    first_dir = Some(p);
                }
            } else {
                files.push(p);
            }
        }
        if let Some(dir) = first_dir {
            self.workspace.set_root(dir);
        } else if let Some(first_file) = files.first() {
            if let Some(parent) = first_file.parent().filter(|p| !p.as_os_str().is_empty()) {
                if let Ok(abs) = fs::canonicalize(parent) {
                    self.workspace.set_root(abs);
                }
            }
        }
        for file in files {
            self.open_file_in_pane(file, self.active_pane, None);
        }
    }

    fn restore_session(&mut self) {
        let Some(data) = load_session(&session_file_path()) else {
            return;
        };
        self.theme_id = ThemeId::from_name(&data.theme);
        self.font_size = data.font_size.clamp(10.0, 28.0);
        self.word_wrap = data.word_wrap;
        self.relative_line_numbers = data.relative_line_numbers;
        self.sidebar.open = data.sidebar_open;
        self.sidebar.width = data.sidebar_width.clamp(180.0, 440.0);

        if let Some(root) = data.workspace_root {
            if root.is_dir() {
                self.workspace.set_root(root);
            }
        }

        let mut key_to_doc: HashMap<String, DocId> = HashMap::new();
        for scratch in &data.scratch_buffers {
            let id = self.alloc_doc_id();
            let mut doc = Document::from_scratch_content(id, scratch.title.clone(), &scratch.content);
            if let Some(&pos) = data.cursor_positions.get(&scratch.key) {
                doc.selection = Selection::collapsed(doc.clamp_pos(pos));
            }
            doc.dirty = !doc.rope.is_empty();
            self.scratch_counter += 1;
            self.docs.insert(id, doc);
            key_to_doc.insert(scratch.key.clone(), id);
        }

        let cursor_map = data.cursor_positions;
        if let Some(saved_tree) = data.split_layout {
            let mut resolve = |key: &str| -> Option<DocId> {
                if let Some(&id) = key_to_doc.get(key) {
                    return Some(id);
                }
                let path = PathBuf::from(key);
                if !path.is_file() {
                    return None;
                }
                let id = self.alloc_doc_id();
                if let Ok(mut doc) = Document::from_file(id, path) {
                    if let Some(&pos) = cursor_map.get(key) {
                        doc.selection = Selection::collapsed(doc.clamp_pos(pos));
                    }
                    self.docs.insert(id, doc);
                    key_to_doc.insert(key.to_string(), id);
                    Some(id)
                } else {
                    None
                }
            };
            self.splits = SplitTree::from_saved(&saved_tree, &mut resolve);
            let ids = self.splits.pane_ids_in_order();
            self.active_pane = ids
                .get(data.active_pane_index)
                .copied()
                .unwrap_or_else(|| self.splits.first_pane_id());
        }
    }

    fn save_session_now(&mut self) {
        let mut scratch_buffers = Vec::new();
        let mut cursor_positions = HashMap::new();
        let mut doc_keys: HashMap<DocId, String> = HashMap::new();

        for (&id, doc) in &self.docs {
            let key = if doc.is_scratch {
                let k = format!("scratch:{}", doc.title);
                scratch_buffers.push(ScratchSession {
                    key: k.clone(),
                    title: doc.title.clone(),
                    content: doc.rope.to_string(),
                });
                k
            } else if let Some(path) = &doc.path {
                path.to_string_lossy().to_string()
            } else {
                continue;
            };
            cursor_positions.insert(key.clone(), doc.selection.head);
            doc_keys.insert(id, key);
        }

        let split_layout = Some(self.splits.to_saved(&|id| doc_keys.get(&id).cloned()));
        let active_pane_index = self
            .splits
            .pane_ids_in_order()
            .iter()
            .position(|&p| p == self.active_pane)
            .unwrap_or(0);

        let data = SessionData {
            workspace_root: self.workspace.root.clone(),
            theme: self.theme_id.name().to_string(),
            font_size: self.font_size,
            word_wrap: self.word_wrap,
            relative_line_numbers: self.relative_line_numbers,
            sidebar_open: self.sidebar.open,
            sidebar_width: self.sidebar.width,
            split_layout,
            scratch_buffers,
            cursor_positions,
            active_pane_index,
        };
        save_session(&session_file_path(), &data);
        self.last_session_save = Instant::now();
        self.session_dirty = false;
    }

    fn create_untitled_buffer(&mut self) -> DocId {
        let id = self.alloc_doc_id();
        let doc = Document::new_untitled(id, self.untitled_counter);
        self.untitled_counter += 1;
        self.docs.insert(id, doc);
        id
    }

    fn create_scratch_buffer(&mut self) -> DocId {
        let id = self.alloc_doc_id();
        let doc = Document::new_scratch(id, self.scratch_counter);
        self.scratch_counter += 1;
        self.docs.insert(id, doc);
        self.session_dirty = true;
        id
    }

    fn open_file_in_pane(
        &mut self,
        path: PathBuf,
        pane_id: PaneId,
        jump_to: Option<Position>,
    ) {
        let canonical = fs::canonicalize(&path).unwrap_or(path);
        if let Some((&existing_id, _)) = self
            .docs
            .iter()
            .find(|(_, d)| d.path.as_ref() == Some(&canonical))
        {
            if let Some(pos) = jump_to {
                if let Some(doc) = self.docs.get_mut(&existing_id) {
                    doc.selection = Selection::collapsed(doc.clamp_pos(pos));
                }
            }
            if let Some(pane) = self.splits.find_pane_mut(pane_id) {
                pane.open_doc(existing_id);
            }
            self.active_pane = pane_id;
            self.session_dirty = true;
            return;
        }

        let id = self.alloc_doc_id();
        match Document::from_file(id, canonical.clone()) {
            Ok(mut doc) => {
                if let Some(pos) = jump_to {
                    doc.selection = Selection::collapsed(doc.clamp_pos(pos));
                }
                self.docs.insert(id, doc);
                if let Some(pane) = self.splits.find_pane_mut(pane_id) {
                    pane.open_doc(id);
                }
                self.active_pane = pane_id;
                self.session_dirty = true;
            }
            Err(err) => {
                self.set_flash(format!("Open failed: {}", err));
            }
        }
    }

    fn active_doc_id(&self) -> Option<DocId> {
        self.splits
            .find_pane(self.active_pane)
            .and_then(|p| p.active_doc())
    }

    fn save_doc(&mut self, doc_id: DocId) {
        let needs_path = self.docs.get(&doc_id).is_some_and(|d| d.path.is_none());
        if needs_path {
            self.open_path_picker(PickerMode::SaveAs(doc_id));
            return;
        }
        if let Some(doc) = self.docs.get_mut(&doc_id) {
            match doc.save() {
                Ok(()) => {
                    let title = doc.title.clone();
                    self.set_flash(format!("Saved {}", title));
                    self.session_dirty = true;
                }
                Err(err) => self.set_flash(format!("Save failed: {}", err)),
            }
        }
    }

    fn save_all_docs(&mut self) {
        let ids: Vec<DocId> = self
            .docs
            .values()
            .filter(|d| d.dirty && !d.is_scratch && d.path.is_some())
            .map(|d| d.id)
            .collect();
        let count = ids.len();
        for id in ids {
            if let Some(doc) = self.docs.get_mut(&id) {
                let _ = doc.save();
            }
        }
        self.set_flash(format!("Saved {} file(s)", count));
        self.session_dirty = true;
    }

    fn request_close_tab(&mut self, pane_id: PaneId, doc_id: DocId) {
        let should_prompt = self
            .docs
            .get(&doc_id)
            .is_some_and(|d| d.dirty && !d.is_scratch);
        let tab_occurrences = self.count_doc_tabs(doc_id);
        if should_prompt && tab_occurrences <= 1 {
            self.overlay = OverlayState::UnsavedPrompt {
                pending: PendingClose::Tab { pane_id, doc_id },
                doc_ids: vec![doc_id],
            };
        } else {
            self.force_close_tab(pane_id, doc_id);
        }
    }

    fn count_doc_tabs(&self, doc_id: DocId) -> usize {
        fn count(node: &crate::ui::split::SplitNode, doc_id: DocId) -> usize {
            match node {
                crate::ui::split::SplitNode::Leaf(p) => {
                    p.tabs.iter().filter(|&&d| d == doc_id).count()
                }
                crate::ui::split::SplitNode::Split { first, second, .. } => {
                    count(first, doc_id) + count(second, doc_id)
                }
            }
        }
        count(&self.splits.root, doc_id)
    }

    fn force_close_tab(&mut self, pane_id: PaneId, doc_id: DocId) {
        if let Some(pane) = self.splits.find_pane_mut(pane_id) {
            pane.close_doc(doc_id);
        }
        if !self.splits.is_doc_open_anywhere(doc_id) {
            self.docs.remove(&doc_id);
        }
        self.session_dirty = true;
    }

    fn open_path_picker(&mut self, mode: PickerMode) {
        let start_dir = self
            .active_doc_id()
            .and_then(|id| self.docs.get(&id))
            .and_then(|d| d.path.as_ref())
            .and_then(|p| p.parent().map(|pp| pp.to_path_buf()))
            .or_else(|| self.workspace.root.clone())
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));

        let entries = list_dir_entries(&start_dir);
        let mut input = format!("{}/", start_dir.display().to_string().trim_end_matches(['/', '\\']));
        if let PickerMode::SaveAs(doc_id) = mode {
            if let Some(doc) = self.docs.get(&doc_id) {
                input.push_str(&doc.title);
            }
        }
        self.overlay = OverlayState::PathPicker {
            mode,
            current_dir: start_dir,
            input,
            entries,
            selected: 0,
            focus: true,
        };
    }

    fn launch_os_dialog(&mut self, mode: PickerMode) {
        let start_dir = self.workspace.root.clone();
        let kind = match mode {
            PickerMode::OpenFile => DialogKind::OpenFile,
            PickerMode::OpenFolder => DialogKind::OpenFolder,
            PickerMode::SaveAs(id) => DialogKind::SaveFile {
                default_name: self
                    .docs
                    .get(&id)
                    .map(|d| d.title.clone())
                    .unwrap_or_else(|| "untitled.txt".to_string()),
            },
        };
        self.pending_os_dialog = Some((mode, open_native_file_dialog(start_dir, kind)));
    }

    fn execute_command(&mut self, ctx: &egui::Context, cmd: CommandId) {
        match cmd {
            CommandId::NewBuffer => {
                let id = self.create_untitled_buffer();
                if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                    p.open_doc(id);
                }
                self.session_dirty = true;
            }
            CommandId::NewScratch => {
                let id = self.create_scratch_buffer();
                if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                    p.open_doc(id);
                }
            }
            CommandId::OpenFile => self.open_path_picker(PickerMode::OpenFile),
            CommandId::OpenFolder => self.open_path_picker(PickerMode::OpenFolder),
            CommandId::Save => {
                if let Some(id) = self.active_doc_id() {
                    self.save_doc(id);
                }
            }
            CommandId::SaveAs => {
                if let Some(id) = self.active_doc_id() {
                    self.open_path_picker(PickerMode::SaveAs(id));
                }
            }
            CommandId::SaveAll => self.save_all_docs(),
            CommandId::CloseTab => {
                if let Some(id) = self.active_doc_id() {
                    self.request_close_tab(self.active_pane, id);
                }
            }
            CommandId::SplitVertical => {
                let doc = self.active_doc_id();
                if let Some(new_pane) = self.splits.split_pane(self.active_pane, SplitDir::Vertical, doc) {
                    self.active_pane = new_pane;
                    self.session_dirty = true;
                }
            }
            CommandId::SplitHorizontal => {
                let doc = self.active_doc_id();
                if let Some(new_pane) = self.splits.split_pane(self.active_pane, SplitDir::Horizontal, doc) {
                    self.active_pane = new_pane;
                    self.session_dirty = true;
                }
            }
            CommandId::ClosePane => {
                if let Some(next_focus) = self.splits.close_pane(self.active_pane) {
                    self.active_pane = next_focus;
                    self.session_dirty = true;
                }
            }
            CommandId::ToggleSidebar => {
                self.sidebar.open = !self.sidebar.open;
                self.session_dirty = true;
            }
            CommandId::Find => {
                self.find.open = true;
                self.find.show_replace = false;
                self.find.focus_find = true;
                if let Some(id) = self.active_doc_id() {
                    if let Some(w) = self.docs.get(&id).and_then(|d| d.selected_word()) {
                        self.find.query = w;
                    }
                }
            }
            CommandId::FindReplace => {
                self.find.open = true;
                self.find.show_replace = true;
                self.find.focus_find = true;
            }
            CommandId::WorkspaceSearch => {
                self.sidebar.open = true;
                self.sidebar.active_tab = SidebarTab::Search;
                self.sidebar.focus_search = true;
            }
            CommandId::GoToLine => {
                self.overlay = OverlayState::GoToLine {
                    input: String::new(),
                    focus: true,
                };
            }
            CommandId::ToggleWordWrap => {
                self.word_wrap = !self.word_wrap;
                self.session_dirty = true;
            }
            CommandId::ToggleRelativeLines => {
                self.relative_line_numbers = !self.relative_line_numbers;
                self.session_dirty = true;
            }
            CommandId::ToggleComment => {
                if let Some(id) = self.active_doc_id() {
                    if let Some(doc) = self.docs.get_mut(&id) {
                        doc.toggle_line_comment();
                    }
                }
            }
            CommandId::TrimWhitespace => {
                if let Some(id) = self.active_doc_id() {
                    if let Some(doc) = self.docs.get_mut(&id) {
                        doc.trim_trailing_whitespace();
                        self.set_flash("Trimmed trailing whitespace");
                    }
                }
            }
            CommandId::CycleTheme => {
                self.theme_id = self.theme_id.next();
                apply_theme(ctx, &self.theme_id.palette());
                self.session_dirty = true;
            }
            CommandId::ZoomIn => {
                self.font_size = (self.font_size + 1.0).min(28.0);
                self.session_dirty = true;
            }
            CommandId::ZoomOut => {
                self.font_size = (self.font_size - 1.0).max(10.0);
                self.session_dirty = true;
            }
            CommandId::ZoomReset => {
                self.font_size = 14.0;
                self.session_dirty = true;
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let cmd_alt = Modifiers::COMMAND | Modifiers::ALT;

        let mut run_cmd: Option<CommandId> = None;

        ctx.input_mut(|i| {
            // Most specific modifier combinations first!
            if i.consume_key(cmd_shift, Key::P) {
                self.overlay = OverlayState::CommandPalette {
                    query: String::new(),
                    selected: 0,
                    focus: true,
                };
            } else if i.consume_key(Modifiers::COMMAND, Key::P) {
                self.overlay = OverlayState::QuickOpen {
                    query: String::new(),
                    selected: 0,
                    focus: true,
                };
            } else if i.consume_key(cmd_shift, Key::O) {
                run_cmd = Some(CommandId::OpenFolder);
            } else if i.consume_key(Modifiers::COMMAND, Key::O) {
                run_cmd = Some(CommandId::OpenFile);
            } else if i.consume_key(cmd_shift, Key::S) {
                run_cmd = Some(CommandId::SaveAs);
            } else if i.consume_key(cmd_alt, Key::S) {
                run_cmd = Some(CommandId::SaveAll);
            } else if i.consume_key(Modifiers::COMMAND, Key::S) {
                run_cmd = Some(CommandId::Save);
            } else if i.consume_key(cmd_alt, Key::N) {
                run_cmd = Some(CommandId::NewScratch);
            } else if i.consume_key(Modifiers::COMMAND, Key::N) {
                run_cmd = Some(CommandId::NewBuffer);
            } else if i.consume_key(cmd_shift, Key::W) {
                run_cmd = Some(CommandId::ClosePane);
            } else if i.consume_key(Modifiers::COMMAND, Key::W) {
                run_cmd = Some(CommandId::CloseTab);
            } else if i.consume_key(cmd_shift, Key::Backslash) {
                run_cmd = Some(CommandId::SplitHorizontal);
            } else if i.consume_key(Modifiers::COMMAND, Key::Backslash) {
                run_cmd = Some(CommandId::SplitVertical);
            } else if i.consume_key(cmd_shift, Key::F) {
                run_cmd = Some(CommandId::WorkspaceSearch);
            } else if i.consume_key(Modifiers::COMMAND, Key::F) {
                run_cmd = Some(CommandId::Find);
            } else if i.consume_key(Modifiers::COMMAND, Key::H) {
                run_cmd = Some(CommandId::FindReplace);
            } else if i.consume_key(Modifiers::COMMAND, Key::B) {
                run_cmd = Some(CommandId::ToggleSidebar);
            } else if i.consume_key(Modifiers::COMMAND, Key::G) {
                run_cmd = Some(CommandId::GoToLine);
            } else if i.consume_key(Modifiers::ALT, Key::Z) {
                run_cmd = Some(CommandId::ToggleWordWrap);
            } else if i.consume_key(Modifiers::COMMAND, Key::Equals)
                || i.consume_key(Modifiers::COMMAND, Key::Plus)
            {
                run_cmd = Some(CommandId::ZoomIn);
            } else if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                run_cmd = Some(CommandId::ZoomOut);
            } else if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                run_cmd = Some(CommandId::ZoomReset);
            } else if i.consume_key(cmd_shift, Key::Tab) {
                if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                    p.prev_tab();
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::Tab) {
                if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                    p.next_tab();
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::Num1) {
                if let Some(&pid) = self.splits.pane_ids_in_order().first() {
                    self.active_pane = pid;
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::Num2) {
                if let Some(&pid) = self.splits.pane_ids_in_order().get(1) {
                    self.active_pane = pid;
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::Num3) {
                if let Some(&pid) = self.splits.pane_ids_in_order().get(2) {
                    self.active_pane = pid;
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::Num4) {
                if let Some(&pid) = self.splits.pane_ids_in_order().get(3) {
                    self.active_pane = pid;
                }
            }
        });

        if let Some(cmd) = run_cmd {
            self.execute_command(ctx, cmd);
        }
    }

    fn poll_background(&mut self) {
        self.workspace.poll_index();
        self.sidebar.poll_search();

        if let Some((mode, rx)) = &self.pending_os_dialog {
            if let Ok(opt_path) = rx.try_recv() {
                let mode = *mode;
                self.pending_os_dialog = None;
                if let Some(path) = opt_path {
                    self.apply_picker_result(mode, path);
                    self.overlay = OverlayState::None;
                }
            }
        }

        if let Some((_, t)) = &self.flash {
            if t.elapsed() > Duration::from_secs(3) {
                self.flash = None;
            }
        }
    }

    fn apply_picker_result(&mut self, mode: PickerMode, path: PathBuf) {
        match mode {
            PickerMode::OpenFile => {
                self.open_file_in_pane(path, self.active_pane, None);
            }
            PickerMode::OpenFolder => {
                if path.is_dir() {
                    self.workspace.set_root(path);
                    self.sidebar.open = true;
                    self.sidebar.active_tab = SidebarTab::Files;
                    self.session_dirty = true;
                }
            }
            PickerMode::SaveAs(doc_id) => {
                if let Some(doc) = self.docs.get_mut(&doc_id) {
                    match doc.save_as(path) {
                        Ok(()) => {
                            let title = doc.title.clone();
                            self.set_flash(format!("Saved {}", title));
                            self.workspace.refresh();
                            self.session_dirty = true;
                        }
                        Err(e) => self.set_flash(format!("Save failed: {}", e)),
                    }
                }
            }
        }
    }
}

impl eframe::App for SlateApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();

        // Handle dropped files/folders
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| df.path.clone())
                .collect()
        });
        for p in dropped {
            if p.is_dir() {
                self.workspace.set_root(p);
                self.sidebar.open = true;
                self.session_dirty = true;
            } else {
                self.open_file_in_pane(p, self.active_pane, None);
            }
        }

        // Handle window close with unsaved changes
        if ctx.input(|i| i.viewport().close_requested()) && !self.confirmed_quit {
            let dirty_docs: Vec<DocId> = self
                .docs
                .values()
                .filter(|d| d.dirty && !d.is_scratch)
                .map(|d| d.id)
                .collect();
            if !dirty_docs.is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.overlay = OverlayState::UnsavedPrompt {
                    pending: PendingClose::AppQuit,
                    doc_ids: dirty_docs,
                };
            } else {
                self.save_session_now();
            }
        }

        self.handle_global_shortcuts(ctx);

        let theme = self.theme_id.palette();
        let screen_rect = ctx.screen_rect();
        let status_h = 24.0;
        let main_rect = Rect::from_min_max(
            screen_rect.min,
            pos2(screen_rect.right(), (screen_rect.bottom() - status_h).max(screen_rect.top() + 40.0)),
        );
        let status_rect = Rect::from_min_max(pos2(screen_rect.left(), main_rect.bottom()), screen_rect.max);

        let mut sidebar_actions = Vec::new();
        let mut editor_actions = Vec::new();
        let mut status_actions = Vec::new();
        let mut any_text_input_focused = ctx.wants_keyboard_input();
        let block_editor_input = self.overlay.is_open();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme.canvas))
            .show(ctx, |ui| {
                // Sidebar
                let work_rect = if self.sidebar.open {
                    let sb_w = self.sidebar.width.min((main_rect.width() - 220.0).max(160.0));
                    let sb_rect = Rect::from_min_max(
                        main_rect.min,
                        pos2(main_rect.left() + sb_w, main_rect.bottom()),
                    );
                    let active_path = self
                        .active_doc_id()
                        .and_then(|id| self.docs.get(&id))
                        .and_then(|d| d.path.clone());
                    sidebar_actions = render_sidebar(
                        ctx,
                        ui,
                        sb_rect,
                        &mut self.sidebar,
                        &mut self.workspace,
                        active_path.as_ref(),
                        &theme,
                    );
                    Rect::from_min_max(pos2(sb_rect.right(), main_rect.top()), main_rect.max)
                } else {
                    main_rect
                };

                // Re-check wants_keyboard_input after sidebar inputs
                if ui.ctx().wants_keyboard_input() {
                    any_text_input_focused = true;
                }

                // Split Editor Panes
                let total_panes = self.splits.pane_count();
                let mut view_ctx = RenderViewCtx {
                    docs: &mut self.docs,
                    active_pane: self.active_pane,
                    total_panes,
                    theme: &theme,
                    font_size: self.font_size,
                    word_wrap: self.word_wrap,
                    relative_line_numbers: self.relative_line_numbers,
                    find: &mut self.find,
                    clipboard: &mut self.clipboard,
                    block_editor_input,
                    any_text_input_focused: &mut any_text_input_focused,
                };
                render_split_node(
                    ctx,
                    ui,
                    &mut self.splits.root,
                    work_rect,
                    &mut view_ctx,
                    &mut editor_actions,
                );

                // Status Bar
                let active_doc = self.active_doc_id().and_then(|id| self.docs.get(&id));
                let flash_str = self.flash.as_ref().map(|(s, _)| s.as_str());
                status_actions = render_status_bar(
                    ui,
                    status_rect,
                    active_doc,
                    &self.workspace,
                    self.word_wrap,
                    self.theme_id,
                    &theme,
                    flash_str,
                );
            });

        // Process Sidebar actions
        for act in sidebar_actions {
            match act {
                SidebarAction::OpenFile(path, in_split) => {
                    let target = if in_split {
                        self.splits
                            .split_pane(self.active_pane, SplitDir::Vertical, None)
                            .unwrap_or(self.active_pane)
                    } else {
                        self.active_pane
                    };
                    self.open_file_in_pane(path, target, None);
                }
                SidebarAction::OpenFileAt(path, line, col) => {
                    self.open_file_in_pane(path, self.active_pane, Some(Position::new(line, col)));
                    if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                        p.follow_cursor = true;
                    }
                }
                SidebarAction::OpenFolderDialog => self.open_path_picker(PickerMode::OpenFolder),
                SidebarAction::CreateFile(path) => {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if !path.exists() {
                        let _ = fs::write(&path, b"");
                    }
                    self.workspace.refresh();
                    self.open_file_in_pane(path, self.active_pane, None);
                }
                SidebarAction::RefreshWorkspace => {
                    self.workspace.refresh();
                }
            }
        }

        // Process Editor actions
        for act in editor_actions {
            match act {
                EditorAction::FocusPane(pid) => self.active_pane = pid,
                EditorAction::SelectTab(pid, idx) => {
                    if let Some(p) = self.splits.find_pane_mut(pid) {
                        if idx < p.tabs.len() {
                            p.active_tab = idx;
                        }
                    }
                }
                EditorAction::CloseTab(pid, did) => self.request_close_tab(pid, did),
                EditorAction::NewTab(pid) => {
                    self.active_pane = pid;
                    let id = self.create_untitled_buffer();
                    if let Some(p) = self.splits.find_pane_mut(pid) {
                        p.open_doc(id);
                    }
                }
                EditorAction::NewScratch(pid) => {
                    self.active_pane = pid;
                    let id = self.create_scratch_buffer();
                    if let Some(p) = self.splits.find_pane_mut(pid) {
                        p.open_doc(id);
                    }
                }
                EditorAction::Split(pid, dir) => {
                    let doc = self.splits.find_pane(pid).and_then(|p| p.active_doc());
                    if let Some(new_p) = self.splits.split_pane(pid, dir, doc) {
                        self.active_pane = new_p;
                        self.session_dirty = true;
                    }
                }
                EditorAction::ClosePane(pid) => {
                    if let Some(next_p) = self.splits.close_pane(pid) {
                        self.active_pane = next_p;
                        self.session_dirty = true;
                    }
                }
                EditorAction::OpenQuickOpen => {
                    self.overlay = OverlayState::QuickOpen {
                        query: String::new(),
                        selected: 0,
                        focus: true,
                    };
                }
                EditorAction::OpenFileDialog => self.open_path_picker(PickerMode::OpenFile),
                EditorAction::SaveDoc(did) => self.save_doc(did),
                EditorAction::DocEdited => self.session_dirty = true,
            }
        }

        // Process Status actions
        for act in status_actions {
            match act {
                StatusAction::ToggleSidebar => self.execute_command(ctx, CommandId::ToggleSidebar),
                StatusAction::GoToLine => self.execute_command(ctx, CommandId::GoToLine),
                StatusAction::ToggleIndentStyle => {
                    if let Some(id) = self.active_doc_id() {
                        if let Some(doc) = self.docs.get_mut(&id) {
                            doc.indent = match doc.indent {
                                IndentStyle::Spaces(4) => IndentStyle::Spaces(2),
                                IndentStyle::Spaces(2) => IndentStyle::Tabs,
                                _ => IndentStyle::Spaces(4),
                            };
                        }
                    }
                }
                StatusAction::ToggleLineEnding => {
                    if let Some(id) = self.active_doc_id() {
                        if let Some(doc) = self.docs.get_mut(&id) {
                            doc.eol = match doc.eol {
                                LineEnding::Lf => LineEnding::CrLf,
                                LineEnding::CrLf => LineEnding::Lf,
                            };
                            doc.dirty = true;
                        }
                    }
                }
                StatusAction::ToggleWordWrap => {
                    self.execute_command(ctx, CommandId::ToggleWordWrap);
                }
                StatusAction::CycleTheme => self.execute_command(ctx, CommandId::CycleTheme),
            }
        }

        // Overlay rendering & action handling
        if let Some(ov_act) = render_overlay(
            ctx,
            screen_rect,
            &mut self.overlay,
            &self.docs,
            &self.workspace,
            &theme,
        ) {
            match ov_act {
                OverlayAction::Close => self.overlay = OverlayState::None,
                OverlayAction::OpenWorkspaceFile(path, in_split) => {
                    self.overlay = OverlayState::None;
                    let target = if in_split {
                        self.splits
                            .split_pane(self.active_pane, SplitDir::Vertical, None)
                            .unwrap_or(self.active_pane)
                    } else {
                        self.active_pane
                    };
                    self.open_file_in_pane(path, target, None);
                }
                OverlayAction::FocusOpenDoc(doc_id, in_split) => {
                    self.overlay = OverlayState::None;
                    let target = if in_split {
                        self.splits
                            .split_pane(self.active_pane, SplitDir::Vertical, Some(doc_id))
                            .unwrap_or(self.active_pane)
                    } else {
                        if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                            p.open_doc(doc_id);
                        }
                        self.active_pane
                    };
                    self.active_pane = target;
                }
                OverlayAction::RunCommand(cmd) => {
                    self.overlay = OverlayState::None;
                    self.execute_command(ctx, cmd);
                }
                OverlayAction::JumpToLine(line, col) => {
                    self.overlay = OverlayState::None;
                    if let Some(id) = self.active_doc_id() {
                        if let Some(doc) = self.docs.get_mut(&id) {
                            let pos = doc.clamp_pos(Position::new(line, col));
                            doc.selection = Selection::collapsed(pos);
                            if let Some(p) = self.splits.find_pane_mut(self.active_pane) {
                                p.follow_cursor = true;
                            }
                        }
                    }
                }
                OverlayAction::ConfirmPathPicker(mode, path) => {
                    self.overlay = OverlayState::None;
                    self.apply_picker_result(mode, path);
                }
                OverlayAction::RequestOsDialog(mode) => {
                    self.launch_os_dialog(mode);
                }
                OverlayAction::UnsavedSaveAll(pending) => {
                    self.overlay = OverlayState::None;
                    match pending {
                        PendingClose::Tab { pane_id, doc_id } => {
                            let has_path = self.docs.get(&doc_id).is_some_and(|d| d.path.is_some());
                            if has_path {
                                self.save_doc(doc_id);
                                self.force_close_tab(pane_id, doc_id);
                            } else {
                                self.open_path_picker(PickerMode::SaveAs(doc_id));
                            }
                        }
                        PendingClose::AppQuit => {
                            self.save_all_docs();
                            let still_untitled = self
                                .docs
                                .values()
                                .find(|d| d.dirty && !d.is_scratch && d.path.is_none())
                                .map(|d| d.id);
                            if let Some(uid) = still_untitled {
                                self.open_path_picker(PickerMode::SaveAs(uid));
                            } else {
                                self.confirmed_quit = true;
                                self.save_session_now();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                }
                OverlayAction::UnsavedDiscard(pending) => {
                    self.overlay = OverlayState::None;
                    match pending {
                        PendingClose::Tab { pane_id, doc_id } => {
                            self.force_close_tab(pane_id, doc_id);
                        }
                        PendingClose::AppQuit => {
                            self.confirmed_quit = true;
                            self.save_session_now();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
            }
        }

        // Periodic auto-save of session state (scratchpads, layout, cursors)
        if self.session_dirty && self.last_session_save.elapsed() > Duration::from_secs(5) {
            self.save_session_now();
        }
    }
}
