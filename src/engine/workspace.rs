use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    "__pycache__",
    ".next",
    ".venv",
];

#[derive(Debug, Clone)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

pub struct Workspace {
    pub root: Option<PathBuf>,
    pub root_name: String,
    pub git_branch: Option<String>,
    pub show_hidden: bool,
    expanded_dirs: HashSet<PathBuf>,
    pub visible_entries: Vec<TreeEntry>,
    pub indexed_files: Vec<PathBuf>,
    index_rx: Option<Receiver<Vec<PathBuf>>>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            root: None,
            root_name: String::from("No Folder"),
            git_branch: None,
            show_hidden: false,
            expanded_dirs: HashSet::new(),
            visible_entries: Vec::new(),
            indexed_files: Vec::new(),
            index_rx: None,
        }
    }

    pub fn set_root(&mut self, root: PathBuf) {
        let canonical = fs::canonicalize(&root).unwrap_or(root);
        self.root_name = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| canonical.to_string_lossy().to_string());
        self.git_branch = read_git_branch(&canonical);
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(canonical.clone());
        self.root = Some(canonical.clone());
        self.rebuild_tree();
        self.start_file_indexing(canonical);
    }

    pub fn refresh(&mut self) {
        if let Some(root) = self.root.clone() {
            self.git_branch = read_git_branch(&root);
            self.rebuild_tree();
            self.start_file_indexing(root);
        }
    }

    pub fn toggle_dir(&mut self, path: &Path) {
        let key = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.expanded_dirs.contains(&key) {
            self.expanded_dirs.remove(&key);
        } else {
            self.expanded_dirs.insert(key);
        }
        self.rebuild_tree();
    }

    pub fn poll_index(&mut self) -> bool {
        if let Some(rx) = &self.index_rx {
            if let Ok(files) = rx.try_recv() {
                self.indexed_files = files;
                self.index_rx = None;
                return true;
            }
        }
        false
    }

    pub fn relative_display(&self, path: &Path) -> String {
        if let Some(root) = &self.root {
            if let Ok(rel) = path.strip_prefix(root) {
                return rel.to_string_lossy().replace('\\', "/");
            }
        }
        path.to_string_lossy().replace('\\', "/")
    }

    fn rebuild_tree(&mut self) {
        self.visible_entries.clear();
        let Some(root) = self.root.clone() else {
            return;
        };
        self.collect_dir(&root, 0);
    }

    fn collect_dir(&mut self, dir: &Path, depth: usize) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            let path = entry.path();
            let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            if is_dir {
                dirs.push((name, path));
            } else {
                files.push((name, path));
            }
        }

        dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        for (name, path) in dirs {
            let expanded = self.expanded_dirs.contains(&path);
            self.visible_entries.push(TreeEntry {
                path: path.clone(),
                name,
                is_dir: true,
                depth,
                expanded,
            });
            if expanded && depth < 12 {
                self.collect_dir(&path, depth + 1);
            }
        }

        for (name, path) in files {
            self.visible_entries.push(TreeEntry {
                path,
                name,
                is_dir: false,
                depth,
                expanded: false,
            });
        }
    }

    fn start_file_indexing(&mut self, root: PathBuf) {
        let show_hidden = self.show_hidden;
        let (tx, rx) = mpsc::channel();
        self.index_rx = Some(rx);

        thread::spawn(move || {
            let mut result = Vec::new();
            let mut stack = vec![root.clone()];
            const MAX_INDEXED: usize = 20_000;

            while let Some(dir) = stack.pop() {
                if result.len() >= MAX_INDEXED {
                    break;
                }
                let Ok(entries) = fs::read_dir(&dir) else {
                    continue;
                };
                let mut subdirs = Vec::new();
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if SKIP_DIRS.contains(&name.as_str()) {
                        continue;
                    }
                    if !show_hidden && name.starts_with('.') {
                        continue;
                    }
                    let path = entry.path();
                    if let Ok(ft) = entry.file_type() {
                        if ft.is_dir() {
                            subdirs.push(path);
                        } else if ft.is_file() {
                            if let Ok(rel) = path.strip_prefix(&root) {
                                result.push(rel.to_path_buf());
                            }
                        }
                    }
                }
                stack.extend(subdirs);
            }
            result.sort();
            let _ = tx.send(result);
        });
    }
}

/// Reads `.git/HEAD` directly in <0.1ms without spawning git.
pub fn read_git_branch(start: &Path) -> Option<String> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        let git_path = dir.join(".git");
        let head_path = if git_path.is_dir() {
            git_path.join("HEAD")
        } else if git_path.is_file() {
            // Worktree `.git` file containing `gitdir: ...`
            if let Ok(content) = fs::read_to_string(&git_path) {
                if let Some(rest) = content.trim().strip_prefix("gitdir:") {
                    let gd = PathBuf::from(rest.trim());
                    let resolved = if gd.is_absolute() { gd } else { dir.join(gd) };
                    resolved.join("HEAD")
                } else {
                    cur = dir.parent();
                    continue;
                }
            } else {
                cur = dir.parent();
                continue;
            }
        } else {
            cur = dir.parent();
            continue;
        };

        if let Ok(head) = fs::read_to_string(head_path) {
            let trimmed = head.trim();
            if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                return Some(branch.to_string());
            }
            if trimmed.len() >= 7 {
                return Some(trimmed[..7].to_string());
            }
        }
        return None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn workspace_tree_and_git_branch() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("slate_ws_test_{}", ts));
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]\n").unwrap();
        fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();

        let mut ws = Workspace::new();
        ws.set_root(dir.clone());
        assert_eq!(ws.git_branch.as_deref(), Some("main"));
        assert!(ws.visible_entries.iter().any(|e| e.name == "src" && e.is_dir));
        assert!(ws
            .visible_entries
            .iter()
            .any(|e| e.name == "Cargo.toml" && !e.is_dir));

        ws.toggle_dir(&dir.join("src"));
        assert!(ws
            .visible_entries
            .iter()
            .any(|e| e.name == "main.rs" && e.depth == 1));

        let _ = fs::remove_dir_all(&dir);
    }
}
