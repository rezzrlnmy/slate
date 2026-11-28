use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::document::Position;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScratchSession {
    pub key: String,
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedSplitDir {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SavedSplitNode {
    Leaf {
        tabs: Vec<String>,
        active_tab: usize,
    },
    Split {
        dir: SavedSplitDir,
        ratio: f32,
        first: Box<SavedSplitNode>,
        second: Box<SavedSplitNode>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionData {
    pub workspace_root: Option<PathBuf>,
    pub theme: String,
    pub font_size: f32,
    pub word_wrap: bool,
    pub relative_line_numbers: bool,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub split_layout: Option<SavedSplitNode>,
    pub scratch_buffers: Vec<ScratchSession>,
    pub cursor_positions: HashMap<String, Position>,
    pub active_pane_index: usize,
}

impl Default for SessionData {
    fn default() -> Self {
        Self {
            workspace_root: None,
            theme: "Graphite".to_string(),
            font_size: 14.0,
            word_wrap: false,
            relative_line_numbers: false,
            sidebar_open: true,
            sidebar_width: 240.0,
            split_layout: None,
            scratch_buffers: Vec::new(),
            cursor_positions: HashMap::new(),
            active_pane_index: 0,
        }
    }
}

pub fn load_session(path: &Path) -> Option<SessionData> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_session(path: &Path, data: &SessionData) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(data) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, json.as_bytes()).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrip_session_persistence() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("slate_session_{}.json", ts));

        let mut data = SessionData::default();
        data.theme = "Nordic".to_string();
        data.font_size = 15.0;
        data.cursor_positions
            .insert("src/main.rs".to_string(), Position::new(10, 4));
        data.scratch_buffers.push(ScratchSession {
            key: "scratch:1".to_string(),
            title: "scratch-1".to_string(),
            content: "todo notes".to_string(),
        });

        save_session(&path, &data);
        let loaded = load_session(&path).expect("session should load");
        assert_eq!(loaded.theme, "Nordic");
        assert_eq!(loaded.font_size, 15.0);
        assert_eq!(
            loaded.cursor_positions.get("src/main.rs"),
            Some(&Position::new(10, 4))
        );
        assert_eq!(loaded.scratch_buffers.len(), 1);

        let _ = fs::remove_file(&path);
    }
}
