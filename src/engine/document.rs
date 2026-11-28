use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::rope::{LineEnding, Rope};
use super::search::is_word_char;
use super::syntax::{Language, SyntaxCache, TokenSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct DocId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub line: usize,
    pub col: usize,
}

impl Position {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn collapsed(pos: Position) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    pub fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn start(&self) -> Position {
        self.anchor.min(self.head)
    }

    pub fn end(&self) -> Position {
        self.anchor.max(self.head)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum IndentStyle {
    Spaces(usize),
    Tabs,
}

impl IndentStyle {
    pub fn label(self) -> String {
        match self {
            IndentStyle::Spaces(n) => format!("Spaces: {}", n),
            IndentStyle::Tabs => "Tabs".to_string(),
        }
    }

    pub fn unit(self) -> String {
        match self {
            IndentStyle::Spaces(n) => " ".repeat(n),
            IndentStyle::Tabs => "\t".to_string(),
        }
    }

    pub fn width(self) -> usize {
        match self {
            IndentStyle::Spaces(n) => n.max(1),
            IndentStyle::Tabs => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    SmartHome,
    End,
    PageUp(usize),
    PageDown(usize),
    DocStart,
    DocEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditKind {
    InsertWord,
    DeleteBack,
    DeleteFwd,
    Other,
}

#[derive(Debug, Clone)]
struct EditOp {
    start_char: usize,
    deleted: String,
    inserted: String,
    before_sel: Selection,
    after_sel: Selection,
    kind: EditKind,
    timestamp: Instant,
}

const COALESCE_WINDOW: Duration = Duration::from_millis(600);
const MAX_UNDO_HISTORY: usize = 512;

pub struct Document {
    pub id: DocId,
    pub path: Option<PathBuf>,
    pub title: String,
    pub is_scratch: bool,
    pub rope: Rope,
    pub eol: LineEnding,
    pub indent: IndentStyle,
    pub language: Language,
    pub selection: Selection,
    pub preferred_col: Option<usize>,
    pub dirty: bool,
    pub version: u64,
    saved_undo_depth: Option<usize>,
    undo_stack: Vec<EditOp>,
    redo_stack: Vec<EditOp>,
    syntax_cache: SyntaxCache,
}

impl Document {
    pub fn new_untitled(id: DocId, index: usize) -> Self {
        Self {
            id,
            path: None,
            title: format!("untitled-{}", index),
            is_scratch: false,
            rope: Rope::new(),
            eol: default_line_ending(),
            indent: IndentStyle::Spaces(4),
            language: Language::PlainText,
            selection: Selection::default(),
            preferred_col: None,
            dirty: false,
            version: 0,
            saved_undo_depth: Some(0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            syntax_cache: SyntaxCache::default(),
        }
    }

    pub fn new_scratch(id: DocId, index: usize) -> Self {
        Self {
            id,
            path: None,
            title: format!("scratch-{}", index),
            is_scratch: true,
            rope: Rope::new(),
            eol: LineEnding::Lf,
            indent: IndentStyle::Spaces(4),
            language: Language::Markdown,
            selection: Selection::default(),
            preferred_col: None,
            dirty: false,
            version: 0,
            saved_undo_depth: Some(0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            syntax_cache: SyntaxCache::default(),
        }
    }

    pub fn from_scratch_content(id: DocId, title: String, content: &str) -> Self {
        let normalized = content.replace("\r\n", "\n");
        Self {
            id,
            path: None,
            title,
            is_scratch: true,
            rope: Rope::from_str(&normalized),
            eol: LineEnding::Lf,
            indent: IndentStyle::Spaces(4),
            language: Language::Markdown,
            selection: Selection::default(),
            preferred_col: None,
            dirty: false,
            version: 0,
            saved_undo_depth: Some(0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            syntax_cache: SyntaxCache::default(),
        }
    }

    pub fn from_file(id: DocId, path: PathBuf) -> io::Result<Self> {
        let bytes = fs::read(&path)?;
        let raw = String::from_utf8(bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "File is not valid UTF-8"))?;
        let eol = if raw.contains("\r\n") {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        };
        let normalized = raw.replace("\r\n", "\n");
        let indent = detect_indent_style(&normalized);
        let language = Language::from_path(&path);
        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();

        Ok(Self {
            id,
            path: Some(path),
            title,
            is_scratch: false,
            rope: Rope::from_str(&normalized),
            eol,
            indent,
            language,
            selection: Selection::default(),
            preferred_col: None,
            dirty: false,
            version: 0,
            saved_undo_depth: Some(0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            syntax_cache: SyntaxCache::default(),
        })
    }

    pub fn save(&mut self) -> io::Result<()> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No file path assigned"))?;
        self.write_to_path(&path)
    }

    pub fn save_as(&mut self, path: PathBuf) -> io::Result<()> {
        self.write_to_path(&path)?;
        self.title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();
        self.language = Language::from_path(&path);
        self.path = Some(path);
        self.is_scratch = false;
        self.syntax_cache.invalidate();
        Ok(())
    }

    fn write_to_path(&mut self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let content = self.rope.to_string_with_eol(self.eol);
        fs::write(path, content.as_bytes())?;
        self.dirty = false;
        self.saved_undo_depth = Some(self.undo_stack.len());
        Ok(())
    }

    fn update_dirty(&mut self) {
        self.dirty = if self.is_scratch {
            !self.rope.is_empty()
        } else {
            self.saved_undo_depth != Some(self.undo_stack.len())
        };
    }

    pub fn line_tokens(&mut self, line: usize) -> &[TokenSpan] {
        let rope = &self.rope;
        self.syntax_cache
            .get_line_tokens(self.version, self.language, line, |idx| rope.line(idx))
    }

    pub fn clamp_pos(&self, pos: Position) -> Position {
        let max_line = self.rope.len_lines().saturating_sub(1);
        let line = pos.line.min(max_line);
        let col = pos.col.min(self.rope.line_len_chars(line));
        Position { line, col }
    }

    pub fn pos_to_char(&self, pos: Position) -> usize {
        let p = self.clamp_pos(pos);
        self.rope.line_to_char(p.line) + p.col
    }

    pub fn char_to_pos(&self, char_idx: usize) -> Position {
        let idx = char_idx.min(self.rope.len_chars());
        let line = self.rope.char_to_line(idx);
        let line_start = self.rope.line_to_char(line);
        Position {
            line,
            col: idx.saturating_sub(line_start),
        }
    }

    fn apply_edit(
        &mut self,
        start_char: usize,
        end_char: usize,
        insert: &str,
        after_head_char: Option<usize>,
        kind: EditKind,
    ) {
        let before_sel = self.selection;
        let deleted = if end_char > start_char {
            self.rope.remove_char_range(start_char, end_char)
        } else {
            String::new()
        };
        if !insert.is_empty() {
            self.rope.insert_char_idx(start_char, insert);
        }
        let default_head = start_char + insert.chars().count();
        let head_char = after_head_char.unwrap_or(default_head);
        let after_pos = self.char_to_pos(head_char);
        let after_sel = Selection::collapsed(after_pos);
        self.selection = after_sel;
        self.preferred_col = None;

        self.version += 1;
        self.redo_stack.clear();
        if let Some(d) = self.saved_undo_depth {
            if self.undo_stack.len() < d {
                self.saved_undo_depth = None;
            }
        }

        let now = Instant::now();
        let can_coalesce = if self.saved_undo_depth == Some(self.undo_stack.len()) {
            false
        } else if let Some(last) = self.undo_stack.last_mut() {
            if now.duration_since(last.timestamp) <= COALESCE_WINDOW && last.kind == kind {
                match kind {
                    EditKind::InsertWord => {
                        let last_end = last.start_char + last.inserted.chars().count();
                        deleted.is_empty()
                            && start_char == last_end
                            && !insert.contains('\n')
                            && insert.chars().count() == 1
                            && !insert.chars().all(char::is_whitespace)
                    }
                    EditKind::DeleteBack => {
                        insert.is_empty()
                            && end_char == last.start_char
                            && deleted.chars().count() == 1
                            && !deleted.contains('\n')
                    }
                    EditKind::DeleteFwd => {
                        insert.is_empty()
                            && start_char == last.start_char
                            && deleted.chars().count() == 1
                            && !deleted.contains('\n')
                    }
                    EditKind::Other => false,
                }
            } else {
                false
            }
        } else {
            false
        };

        if can_coalesce {
            if let Some(last) = self.undo_stack.last_mut() {
                match kind {
                    EditKind::InsertWord => {
                        last.inserted.push_str(insert);
                    }
                    EditKind::DeleteBack => {
                        let mut combined = deleted;
                        combined.push_str(&last.deleted);
                        last.deleted = combined;
                        last.start_char = start_char;
                    }
                    EditKind::DeleteFwd => {
                        last.deleted.push_str(&deleted);
                    }
                    EditKind::Other => {}
                }
                last.after_sel = after_sel;
                last.timestamp = now;
                self.update_dirty();
                return;
            }
        }

        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
            self.saved_undo_depth = self.saved_undo_depth.and_then(|d| d.checked_sub(1));
        }
        self.undo_stack.push(EditOp {
            start_char,
            deleted,
            inserted: insert.to_string(),
            before_sel,
            after_sel,
            kind,
            timestamp: now,
        });
        self.update_dirty();
    }

    pub fn undo(&mut self) -> bool {
        let Some(op) = self.undo_stack.pop() else {
            return false;
        };
        let ins_chars = op.inserted.chars().count();
        if ins_chars > 0 {
            self.rope
                .remove_char_range(op.start_char, op.start_char + ins_chars);
        }
        if !op.deleted.is_empty() {
            self.rope.insert_char_idx(op.start_char, &op.deleted);
        }
        self.selection = Selection::new(
            self.clamp_pos(op.before_sel.anchor),
            self.clamp_pos(op.before_sel.head),
        );
        self.preferred_col = None;
        self.version += 1;
        self.redo_stack.push(op);
        self.update_dirty();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(op) = self.redo_stack.pop() else {
            return false;
        };
        let del_chars = op.deleted.chars().count();
        if del_chars > 0 {
            self.rope
                .remove_char_range(op.start_char, op.start_char + del_chars);
        }
        if !op.inserted.is_empty() {
            self.rope.insert_char_idx(op.start_char, &op.inserted);
        }
        self.selection = Selection::new(
            self.clamp_pos(op.after_sel.anchor),
            self.clamp_pos(op.after_sel.head),
        );
        self.preferred_col = None;
        self.version += 1;
        self.undo_stack.push(op);
        self.update_dirty();
        true
    }

    pub fn insert_text(&mut self, raw_text: &str) {
        let text = raw_text.replace("\r\n", "\n").replace('\r', "\n");
        if text.is_empty() && self.selection.is_empty() {
            return;
        }
        let start = self.pos_to_char(self.selection.start());
        let end = self.pos_to_char(self.selection.end());
        let kind = if text.chars().count() == 1 && !text.chars().all(char::is_whitespace) {
            EditKind::InsertWord
        } else {
            EditKind::Other
        };
        self.apply_edit(start, end, &text, None, kind);
    }

    pub fn insert_char_smart(&mut self, ch: char) {
        // Wrap selection in pair if non-empty and opening bracket/quote
        if !self.selection.is_empty() {
            if let Some(close) = matching_closer(ch) {
                let start_pos = self.selection.start();
                let end_pos = self.selection.end();
                let start = self.pos_to_char(start_pos);
                let end = self.pos_to_char(end_pos);
                let selected = self.rope.slice_chars(start, end);
                let wrapped = format!("{}{}{}", ch, selected, close);
                self.apply_edit(
                    start,
                    end,
                    &wrapped,
                    Some(start + 1 + selected.chars().count()),
                    EditKind::Other,
                );
                return;
            }
        }

        if self.selection.is_empty() {
            let cursor = self.pos_to_char(self.selection.head);
            let next_ch = self.rope.char_at(cursor);

            // Type-over closing delimiter if cursor already sits in front of it
            if matches!(ch, ')' | ']' | '}' | '"' | '\'') && next_ch == Some(ch) {
                let next_pos = self.char_to_pos(cursor + 1);
                self.selection = Selection::collapsed(next_pos);
                self.preferred_col = None;
                return;
            }

            // Auto-close pair when next char is whitespace, EOF, or closing delimiter
            if let Some(close) = matching_closer(ch) {
                let should_close = match next_ch {
                    None => true,
                    Some(nc) => nc.is_whitespace() || matches!(nc, ')' | ']' | '}' | ',' | ';'),
                };
                // Avoid auto-closing single quote in words/lifetimes like `don't` or `'a`
                let prev_ch = cursor.checked_sub(1).and_then(|i| self.rope.char_at(i));
                let quote_after_ident =
                    matches!(ch, '"' | '\'') && prev_ch.is_some_and(is_word_char);
                if should_close && !quote_after_ident {
                    let pair = format!("{}{}", ch, close);
                    self.apply_edit(cursor, cursor, &pair, Some(cursor + 1), EditKind::Other);
                    return;
                }
            }
        }

        let mut buf = [0u8; 4];
        self.insert_text(ch.encode_utf8(&mut buf));
    }

    pub fn insert_newline_auto_indent(&mut self) {
        let start = self.pos_to_char(self.selection.start());
        let end = self.pos_to_char(self.selection.end());
        let start_pos = self.char_to_pos(start);
        let line_str = self.rope.line(start_pos.line);
        let leading_indent: String = line_str
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();

        let before_cursor: String = line_str.chars().take(start_pos.col).collect();
        let trimmed_before = before_cursor.trim_end();
        let open_block = trimmed_before.ends_with('{')
            || trimmed_before.ends_with('[')
            || trimmed_before.ends_with('(')
            || trimmed_before.ends_with(':');

        let prev_char = start.checked_sub(1).and_then(|i| self.rope.char_at(i));
        let next_char = self.rope.char_at(end);
        let between_braces = self.selection.is_empty()
            && matches!(
                (prev_char, next_char),
                (Some('{'), Some('}')) | (Some('['), Some(']')) | (Some('('), Some(')'))
            );

        if between_braces {
            let inner_indent = format!("{}{}", leading_indent, self.indent.unit());
            let insert = format!("\n{}\n{}", inner_indent, leading_indent);
            let target_cursor = start + 1 + inner_indent.chars().count();
            self.apply_edit(start, end, &insert, Some(target_cursor), EditKind::Other);
        } else if open_block {
            let inner_indent = format!("{}{}", leading_indent, self.indent.unit());
            let insert = format!("\n{}", inner_indent);
            self.apply_edit(start, end, &insert, None, EditKind::Other);
        } else {
            let insert = format!("\n{}", leading_indent);
            self.apply_edit(start, end, &insert, None, EditKind::Other);
        }
    }

    pub fn insert_tab_or_indent(&mut self) {
        if !self.selection.is_empty() && self.selection.start().line != self.selection.end().line {
            self.indent_selection();
            return;
        }
        match self.indent {
            IndentStyle::Tabs => self.insert_text("\t"),
            IndentStyle::Spaces(width) => {
                let col = self.selection.start().col;
                let count = width - (col % width.max(1));
                self.insert_text(&" ".repeat(count));
            }
        }
    }

    pub fn backspace(&mut self) {
        if !self.selection.is_empty() {
            let start = self.pos_to_char(self.selection.start());
            let end = self.pos_to_char(self.selection.end());
            self.apply_edit(start, end, "", None, EditKind::Other);
            return;
        }
        let cursor = self.pos_to_char(self.selection.head);
        if cursor == 0 {
            return;
        }
        // Delete empty matching pair (`(|)` -> `|`)
        if let (Some(prev), Some(next)) =
            (self.rope.char_at(cursor - 1), self.rope.char_at(cursor))
        {
            if matching_closer(prev) == Some(next) {
                self.apply_edit(cursor - 1, cursor + 1, "", None, EditKind::Other);
                return;
            }
        }
        self.apply_edit(cursor - 1, cursor, "", None, EditKind::DeleteBack);
    }

    pub fn delete_forward(&mut self) {
        if !self.selection.is_empty() {
            let start = self.pos_to_char(self.selection.start());
            let end = self.pos_to_char(self.selection.end());
            self.apply_edit(start, end, "", None, EditKind::Other);
            return;
        }
        let cursor = self.pos_to_char(self.selection.head);
        if cursor >= self.rope.len_chars() {
            return;
        }
        self.apply_edit(cursor, cursor + 1, "", None, EditKind::DeleteFwd);
    }

    pub fn delete_word_backward(&mut self) {
        if !self.selection.is_empty() {
            self.backspace();
            return;
        }
        let end = self.pos_to_char(self.selection.head);
        let target = self.compute_word_left(self.selection.head);
        let start = self.pos_to_char(target);
        if start < end {
            self.apply_edit(start, end, "", None, EditKind::Other);
        }
    }

    pub fn delete_word_forward(&mut self) {
        if !self.selection.is_empty() {
            self.delete_forward();
            return;
        }
        let start = self.pos_to_char(self.selection.head);
        let target = self.compute_word_right(self.selection.head);
        let end = self.pos_to_char(target);
        if start < end {
            self.apply_edit(start, end, "", None, EditKind::Other);
        }
    }

    pub fn move_cursor(&mut self, motion: Motion, extend: bool) {
        if !extend && !self.selection.is_empty() {
            match motion {
                Motion::Left => {
                    self.selection = Selection::collapsed(self.selection.start());
                    self.preferred_col = None;
                    return;
                }
                Motion::Right => {
                    self.selection = Selection::collapsed(self.selection.end());
                    self.preferred_col = None;
                    return;
                }
                _ => {}
            }
        }

        let head = self.selection.head;
        let new_head = match motion {
            Motion::Left => {
                self.preferred_col = None;
                if head.col > 0 {
                    Position::new(head.line, head.col - 1)
                } else if head.line > 0 {
                    let prev_line = head.line - 1;
                    Position::new(prev_line, self.rope.line_len_chars(prev_line))
                } else {
                    head
                }
            }
            Motion::Right => {
                self.preferred_col = None;
                let line_len = self.rope.line_len_chars(head.line);
                if head.col < line_len {
                    Position::new(head.line, head.col + 1)
                } else if head.line + 1 < self.rope.len_lines() {
                    Position::new(head.line + 1, 0)
                } else {
                    head
                }
            }
            Motion::Up => {
                let target_col = self.preferred_col.unwrap_or(head.col);
                self.preferred_col = Some(target_col);
                if head.line > 0 {
                    let line = head.line - 1;
                    Position::new(line, target_col.min(self.rope.line_len_chars(line)))
                } else {
                    self.preferred_col = None;
                    Position::new(0, 0)
                }
            }
            Motion::Down => {
                let target_col = self.preferred_col.unwrap_or(head.col);
                self.preferred_col = Some(target_col);
                let max_line = self.rope.len_lines().saturating_sub(1);
                if head.line < max_line {
                    let line = head.line + 1;
                    Position::new(line, target_col.min(self.rope.line_len_chars(line)))
                } else {
                    self.preferred_col = None;
                    Position::new(max_line, self.rope.line_len_chars(max_line))
                }
            }
            Motion::WordLeft => {
                self.preferred_col = None;
                self.compute_word_left(head)
            }
            Motion::WordRight => {
                self.preferred_col = None;
                self.compute_word_right(head)
            }
            Motion::SmartHome => {
                self.preferred_col = None;
                let line_str = self.rope.line(head.line);
                let first_non_ws = line_str
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .count();
                let col = if head.col == first_non_ws || first_non_ws == line_str.chars().count() {
                    0
                } else {
                    first_non_ws
                };
                Position::new(head.line, col)
            }
            Motion::End => {
                self.preferred_col = None;
                Position::new(head.line, self.rope.line_len_chars(head.line))
            }
            Motion::PageUp(rows) => {
                let target_col = self.preferred_col.unwrap_or(head.col);
                self.preferred_col = Some(target_col);
                let line = head.line.saturating_sub(rows.max(1));
                Position::new(line, target_col.min(self.rope.line_len_chars(line)))
            }
            Motion::PageDown(rows) => {
                let target_col = self.preferred_col.unwrap_or(head.col);
                self.preferred_col = Some(target_col);
                let max_line = self.rope.len_lines().saturating_sub(1);
                let line = (head.line + rows.max(1)).min(max_line);
                Position::new(line, target_col.min(self.rope.line_len_chars(line)))
            }
            Motion::DocStart => {
                self.preferred_col = None;
                Position::new(0, 0)
            }
            Motion::DocEnd => {
                self.preferred_col = None;
                let max_line = self.rope.len_lines().saturating_sub(1);
                Position::new(max_line, self.rope.line_len_chars(max_line))
            }
        };

        if extend {
            self.selection.head = new_head;
        } else {
            self.selection = Selection::collapsed(new_head);
        }
    }

    fn compute_word_left(&self, pos: Position) -> Position {
        let idx = self.pos_to_char(pos);
        if idx == 0 {
            return Position::new(0, 0);
        }
        let mut i = idx;
        while i > 0 {
            if let Some(ch) = self.rope.char_at(i - 1) {
                if ch.is_whitespace() {
                    i -= 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if i > 0 {
            let first = self.rope.char_at(i - 1).unwrap_or(' ');
            let want_word = is_word_char(first);
            while i > 0 {
                let ch = self.rope.char_at(i - 1).unwrap_or(' ');
                if ch.is_whitespace() || is_word_char(ch) != want_word {
                    break;
                }
                i -= 1;
            }
        }
        self.char_to_pos(i)
    }

    fn compute_word_right(&self, pos: Position) -> Position {
        let len = self.rope.len_chars();
        let mut i = self.pos_to_char(pos);
        if i >= len {
            return pos;
        }
        let first = self.rope.char_at(i).unwrap_or(' ');
        if !first.is_whitespace() {
            let want_word = is_word_char(first);
            while i < len {
                let ch = self.rope.char_at(i).unwrap_or(' ');
                if ch.is_whitespace() || is_word_char(ch) != want_word {
                    break;
                }
                i += 1;
            }
        }
        while i < len {
            let ch = self.rope.char_at(i).unwrap_or(' ');
            if ch.is_whitespace() {
                i += 1;
            } else {
                break;
            }
        }
        self.char_to_pos(i)
    }

    pub fn select_all(&mut self) {
        let last_line = self.rope.len_lines().saturating_sub(1);
        let last_col = self.rope.line_len_chars(last_line);
        self.selection = Selection::new(Position::new(0, 0), Position::new(last_line, last_col));
        self.preferred_col = None;
    }

    pub fn select_word_at(&mut self, pos: Position) {
        let pos = self.clamp_pos(pos);
        let line_str = self.rope.line(pos.line);
        let chars: Vec<char> = line_str.chars().collect();
        if chars.is_empty() {
            self.selection = Selection::collapsed(pos);
            return;
        }
        let idx = pos.col.min(chars.len().saturating_sub(1));
        let target_is_word = is_word_char(chars[idx]);
        let mut start = idx;
        let mut end = idx + 1;
        while start > 0 && is_word_char(chars[start - 1]) == target_is_word && !chars[start - 1].is_whitespace() {
            if chars[idx].is_whitespace() != chars[start - 1].is_whitespace() {
                break;
            }
            start -= 1;
        }
        while end < chars.len() && is_word_char(chars[end]) == target_is_word {
            if chars[idx].is_whitespace() != chars[end].is_whitespace() {
                break;
            }
            end += 1;
        }
        self.selection = Selection::new(
            Position::new(pos.line, start),
            Position::new(pos.line, end),
        );
        self.preferred_col = None;
    }

    pub fn select_line(&mut self, line: usize) {
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        if line + 1 < self.rope.len_lines() {
            self.selection = Selection::new(Position::new(line, 0), Position::new(line + 1, 0));
        } else {
            self.selection = Selection::new(
                Position::new(line, 0),
                Position::new(line, self.rope.line_len_chars(line)),
            );
        }
        self.preferred_col = None;
    }

    fn selected_line_range(&self) -> (usize, usize) {
        let s = self.selection.start();
        let mut e = self.selection.end();
        if e.line > s.line && e.col == 0 {
            e.line -= 1;
        }
        (s.line, e.line)
    }

    pub fn indent_selection(&mut self) {
        let (first_line, last_line) = self.selected_line_range();
        let unit = self.indent.unit();
        let unit_chars = unit.chars().count();
        let block_start = self.rope.line_to_char(first_line);
        let block_end = if last_line + 1 < self.rope.len_lines() {
            self.rope.line_to_char(last_line + 1)
        } else {
            self.rope.len_chars()
        };

        let mut new_block = String::new();
        for l in first_line..=last_line {
            let line_str = self.rope.line(l);
            if !line_str.is_empty() || first_line == last_line {
                new_block.push_str(&unit);
            }
            new_block.push_str(&line_str);
            if l < last_line || last_line + 1 < self.rope.len_lines() {
                new_block.push('\n');
            }
        }

        let old_anchor = self.selection.anchor;
        let old_head = self.selection.head;
        self.apply_edit(block_start, block_end, &new_block, None, EditKind::Other);
        self.selection = Selection::new(
            self.clamp_pos(Position::new(old_anchor.line, old_anchor.col + unit_chars)),
            self.clamp_pos(Position::new(old_head.line, old_head.col + unit_chars)),
        );
        if let Some(last) = self.undo_stack.last_mut() {
            last.after_sel = self.selection;
        }
    }

    pub fn unindent_selection(&mut self) {
        let (first_line, last_line) = self.selected_line_range();
        let width = self.indent.width();
        let block_start = self.rope.line_to_char(first_line);
        let block_end = if last_line + 1 < self.rope.len_lines() {
            self.rope.line_to_char(last_line + 1)
        } else {
            self.rope.len_chars()
        };

        let mut new_block = String::new();
        let mut removed_first = 0usize;
        let mut removed_last = 0usize;

        for l in first_line..=last_line {
            let line_str = self.rope.line(l);
            let mut stripped = 0usize;
            if line_str.starts_with('\t') {
                stripped = 1;
            } else {
                for ch in line_str.chars().take(width) {
                    if ch == ' ' {
                        stripped += 1;
                    } else {
                        break;
                    }
                }
            }
            if l == first_line {
                removed_first = stripped;
            }
            if l == last_line {
                removed_last = stripped;
            }
            let byte_off = line_str
                .char_indices()
                .nth(stripped)
                .map(|(b, _)| b)
                .unwrap_or(line_str.len());
            new_block.push_str(&line_str[byte_off..]);
            if l < last_line || last_line + 1 < self.rope.len_lines() {
                new_block.push('\n');
            }
        }

        if removed_first == 0 && removed_last == 0 && first_line == last_line {
            return;
        }

        let old_anchor = self.selection.anchor;
        let old_head = self.selection.head;
        self.apply_edit(block_start, block_end, &new_block, None, EditKind::Other);

        let adj_anchor = Position::new(
            old_anchor.line,
            old_anchor.col.saturating_sub(if old_anchor.line == first_line {
                removed_first
            } else {
                removed_last
            }),
        );
        let adj_head = Position::new(
            old_head.line,
            old_head.col.saturating_sub(if old_head.line == first_line {
                removed_first
            } else {
                removed_last
            }),
        );
        self.selection = Selection::new(self.clamp_pos(adj_anchor), self.clamp_pos(adj_head));
        if let Some(last) = self.undo_stack.last_mut() {
            last.after_sel = self.selection;
        }
    }

    pub fn toggle_line_comment(&mut self) {
        let Some(prefix) = self.language.comment_prefix() else {
            return;
        };
        let (first_line, last_line) = self.selected_line_range();
        let mut all_commented = true;
        let mut min_indent = usize::MAX;

        for l in first_line..=last_line {
            let line = self.rope.line(l);
            if line.trim().is_empty() {
                continue;
            }
            let indent = line.chars().take_while(|c| c.is_whitespace()).count();
            min_indent = min_indent.min(indent);
            let trimmed = line.trim_start();
            if !trimmed.starts_with(prefix) {
                all_commented = false;
            }
        }
        if min_indent == usize::MAX {
            min_indent = 0;
        }

        let block_start = self.rope.line_to_char(first_line);
        let block_end = if last_line + 1 < self.rope.len_lines() {
            self.rope.line_to_char(last_line + 1)
        } else {
            self.rope.len_chars()
        };

        let mut new_block = String::new();
        for l in first_line..=last_line {
            let line = self.rope.line(l);
            if line.trim().is_empty() {
                new_block.push_str(&line);
            } else if all_commented {
                let ws_bytes = line.len() - line.trim_start().len();
                new_block.push_str(&line[..ws_bytes]);
                let after = &line[ws_bytes + prefix.len()..];
                if let Some(stripped) = after.strip_prefix(' ') {
                    new_block.push_str(stripped);
                } else {
                    new_block.push_str(after);
                }
            } else {
                let byte_idx = line
                    .char_indices()
                    .nth(min_indent)
                    .map(|(b, _)| b)
                    .unwrap_or(line.len());
                new_block.push_str(&line[..byte_idx]);
                new_block.push_str(prefix);
                new_block.push(' ');
                new_block.push_str(&line[byte_idx..]);
            }
            if l < last_line || last_line + 1 < self.rope.len_lines() {
                new_block.push('\n');
            }
        }

        let old_head = self.selection.head;
        self.apply_edit(block_start, block_end, &new_block, None, EditKind::Other);
        self.selection = Selection::collapsed(self.clamp_pos(old_head));
        if let Some(last) = self.undo_stack.last_mut() {
            last.after_sel = self.selection;
        }
    }

    pub fn move_lines_up(&mut self) {
        let (first_line, last_line) = self.selected_line_range();
        if first_line == 0 {
            return;
        }
        let above = self.rope.line(first_line - 1);
        let block_start = self.rope.line_to_char(first_line - 1);
        let block_end = if last_line + 1 < self.rope.len_lines() {
            self.rope.line_to_char(last_line + 1)
        } else {
            self.rope.len_chars()
        };

        let mut new_block = String::new();
        for l in first_line..=last_line {
            new_block.push_str(&self.rope.line(l));
            new_block.push('\n');
        }
        new_block.push_str(&above);
        if last_line + 1 < self.rope.len_lines() {
            new_block.push('\n');
        }

        let old_anchor = self.selection.anchor;
        let old_head = self.selection.head;
        self.apply_edit(block_start, block_end, &new_block, None, EditKind::Other);
        self.selection = Selection::new(
            self.clamp_pos(Position::new(old_anchor.line.saturating_sub(1), old_anchor.col)),
            self.clamp_pos(Position::new(old_head.line.saturating_sub(1), old_head.col)),
        );
        if let Some(last) = self.undo_stack.last_mut() {
            last.after_sel = self.selection;
        }
    }

    pub fn move_lines_down(&mut self) {
        let (first_line, last_line) = self.selected_line_range();
        if last_line + 1 >= self.rope.len_lines() {
            return;
        }
        let below = self.rope.line(last_line + 1);
        let block_start = self.rope.line_to_char(first_line);
        let block_end = if last_line + 2 < self.rope.len_lines() {
            self.rope.line_to_char(last_line + 2)
        } else {
            self.rope.len_chars()
        };

        let mut new_block = String::new();
        new_block.push_str(&below);
        for l in first_line..=last_line {
            new_block.push('\n');
            new_block.push_str(&self.rope.line(l));
        }
        if last_line + 2 < self.rope.len_lines() {
            new_block.push('\n');
        }

        let old_anchor = self.selection.anchor;
        let old_head = self.selection.head;
        self.apply_edit(block_start, block_end, &new_block, None, EditKind::Other);
        self.selection = Selection::new(
            self.clamp_pos(Position::new(old_anchor.line + 1, old_anchor.col)),
            self.clamp_pos(Position::new(old_head.line + 1, old_head.col)),
        );
        if let Some(last) = self.undo_stack.last_mut() {
            last.after_sel = self.selection;
        }
    }

    pub fn duplicate_line_or_selection(&mut self) {
        if self.selection.is_empty() {
            let line_idx = self.selection.head.line;
            let col = self.selection.head.col;
            let line = self.rope.line(line_idx);
            let line_end_char = self.rope.line_to_char(line_idx) + self.rope.line_len_chars(line_idx);
            let insert = format!("\n{}", line);
            self.apply_edit(line_end_char, line_end_char, &insert, None, EditKind::Other);
            self.selection = Selection::collapsed(self.clamp_pos(Position::new(line_idx + 1, col)));
            if let Some(last) = self.undo_stack.last_mut() {
                last.after_sel = self.selection;
            }
        } else {
            let start = self.pos_to_char(self.selection.start());
            let end = self.pos_to_char(self.selection.end());
            let text = self.rope.slice_chars(start, end);
            let text_len = text.chars().count();
            self.apply_edit(end, end, &text, Some(end + text_len), EditKind::Other);
            self.selection = Selection::new(self.char_to_pos(end), self.char_to_pos(end + text_len));
            if let Some(last) = self.undo_stack.last_mut() {
                last.after_sel = self.selection;
            }
        }
    }

    pub fn delete_selected_lines(&mut self) {
        let (first_line, last_line) = self.selected_line_range();
        let total = self.rope.len_lines();
        if total == 1 {
            let len = self.rope.len_chars();
            if len > 0 {
                self.apply_edit(0, len, "", Some(0), EditKind::Other);
            }
            return;
        }
        let (start, end) = if last_line + 1 < total {
            (
                self.rope.line_to_char(first_line),
                self.rope.line_to_char(last_line + 1),
            )
        } else {
            (
                self.rope.line_to_char(first_line).saturating_sub(1),
                self.rope.len_chars(),
            )
        };
        self.apply_edit(start, end, "", Some(start), EditKind::Other);
    }

    pub fn copy_text(&self) -> (String, bool) {
        if !self.selection.is_empty() {
            let start = self.pos_to_char(self.selection.start());
            let end = self.pos_to_char(self.selection.end());
            (self.rope.slice_chars(start, end), false)
        } else {
            let mut line = self.rope.line(self.selection.head.line);
            line.push('\n');
            (line, true)
        }
    }

    pub fn cut_text(&mut self) -> String {
        if !self.selection.is_empty() {
            let start = self.pos_to_char(self.selection.start());
            let end = self.pos_to_char(self.selection.end());
            let text = self.rope.slice_chars(start, end);
            self.apply_edit(start, end, "", Some(start), EditKind::Other);
            text
        } else {
            let (line_text, _) = self.copy_text();
            self.delete_selected_lines();
            line_text
        }
    }

    pub fn replace_range_chars(&mut self, start_char: usize, end_char: usize, replacement: &str) {
        self.apply_edit(start_char, end_char, replacement, None, EditKind::Other);
    }

    pub fn trim_trailing_whitespace(&mut self) {
        let content = self.rope.to_string();
        let trimmed: String = content
            .split('\n')
            .map(|l| l.trim_end_matches([' ', '\t']))
            .collect::<Vec<_>>()
            .join("\n");
        if trimmed != content {
            let total = self.rope.len_chars();
            let head = self.selection.head;
            self.apply_edit(0, total, &trimmed, None, EditKind::Other);
            self.selection = Selection::collapsed(self.clamp_pos(head));
            if let Some(last) = self.undo_stack.last_mut() {
                last.after_sel = self.selection;
            }
        }
    }

    pub fn selected_word(&self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        let s = self.selection.start();
        let e = self.selection.end();
        if s.line != e.line {
            return None;
        }
        let text = self.rope.slice_chars(self.pos_to_char(s), self.pos_to_char(e));
        if text.len() >= 2 && text.chars().all(is_word_char) {
            Some(text)
        } else {
            None
        }
    }

    pub fn find_matching_bracket(&self) -> Option<(Position, Position)> {
        let cursor = self.pos_to_char(self.selection.head);
        let candidates = [cursor, cursor.saturating_sub(1)];

        for &idx in &candidates {
            if idx >= self.rope.len_chars() {
                continue;
            }
            let Some(ch) = self.rope.char_at(idx) else {
                continue;
            };
            let (target, forward) = match ch {
                '(' => (')', true),
                '[' => (']', true),
                '{' => ('}', true),
                ')' => ('(', false),
                ']' => ('[', false),
                '}' => ('{', false),
                _ => continue,
            };

            let mut depth = 0i32;
            let max_scan = 20_000usize;
            if forward {
                let limit = (idx + max_scan).min(self.rope.len_chars());
                for j in idx..limit {
                    match self.rope.char_at(j) {
                        Some(c) if c == ch => depth += 1,
                        Some(c) if c == target => {
                            depth -= 1;
                            if depth == 0 {
                                return Some((self.char_to_pos(idx), self.char_to_pos(j)));
                            }
                        }
                        _ => {}
                    }
                }
            } else {
                let min_idx = idx.saturating_sub(max_scan);
                for j in (min_idx..=idx).rev() {
                    match self.rope.char_at(j) {
                        Some(c) if c == ch => depth += 1,
                        Some(c) if c == target => {
                            depth -= 1;
                            if depth == 0 {
                                return Some((self.char_to_pos(j), self.char_to_pos(idx)));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        None
    }

    pub fn selection_stats(&self) -> Option<(usize, usize)> {
        if self.selection.is_empty() {
            return None;
        }
        let s = self.pos_to_char(self.selection.start());
        let e = self.pos_to_char(self.selection.end());
        let lines = self.selection.end().line - self.selection.start().line + 1;
        Some((e - s, lines))
    }
}

fn matching_closer(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' => Some('\''),
        _ => None,
    }
}

fn default_line_ending() -> LineEnding {
    if cfg!(windows) {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    }
}

fn detect_indent_style(text: &str) -> IndentStyle {
    let mut tab_lines = 0usize;
    let mut two_space_lines = 0usize;
    let mut four_space_lines = 0usize;

    for line in text.lines().take(200) {
        if line.starts_with('\t') {
            tab_lines += 1;
        } else {
            let spaces = line.chars().take_while(|c| *c == ' ').count();
            if spaces >= 4 && spaces % 4 == 0 {
                four_space_lines += 1;
            } else if spaces >= 2 && spaces % 2 == 0 {
                two_space_lines += 1;
            }
        }
    }

    if tab_lines > four_space_lines && tab_lines > two_space_lines {
        IndentStyle::Tabs
    } else if two_space_lines > four_space_lines {
        IndentStyle::Spaces(2)
    } else {
        IndentStyle::Spaces(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_undo_redo_and_dirty_state() {
        let mut doc = Document::new_untitled(DocId(1), 1);
        assert!(!doc.dirty);
        doc.insert_text("a");
        doc.insert_text("b");
        doc.insert_text("c");
        assert_eq!(doc.rope.to_string(), "abc");
        assert!(doc.dirty);
        // Coalesced into 1 undo step
        assert!(doc.undo());
        assert_eq!(doc.rope.to_string(), "");
        assert!(!doc.dirty);
        assert!(doc.redo());
        assert_eq!(doc.rope.to_string(), "abc");
        assert!(doc.dirty);
    }

    #[test]
    fn auto_indent_brackets_and_comments() {
        let mut doc = Document::new_untitled(DocId(2), 1);
        doc.language = Language::Rust;
        doc.insert_text("fn main() ");
        doc.insert_char_smart('{');
        assert_eq!(doc.rope.to_string(), "fn main() {}");
        doc.insert_newline_auto_indent();
        assert_eq!(doc.rope.to_string(), "fn main() {\n    \n}");
        assert_eq!(doc.selection.head, Position::new(1, 4));

        doc.insert_text("let x = 1;");
        doc.toggle_line_comment();
        assert_eq!(doc.rope.line(1), "    // let x = 1;");
        doc.toggle_line_comment();
        assert_eq!(doc.rope.line(1), "    let x = 1;");
    }

    #[test]
    fn move_lines_and_brackets() {
        let mut doc = Document::new_untitled(DocId(3), 1);
        doc.insert_text("one\ntwo\n(abc)");
        doc.selection = Selection::collapsed(Position::new(1, 1));
        doc.move_lines_up();
        assert_eq!(doc.rope.to_string(), "two\none\n(abc)");
        doc.move_lines_down();
        assert_eq!(doc.rope.to_string(), "one\ntwo\n(abc)");
        doc.selection = Selection::collapsed(Position::new(2, 0));
        assert_eq!(
            doc.find_matching_bracket(),
            Some((Position::new(2, 0), Position::new(2, 4)))
        );
    }
}
