use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

use super::rope::Rope;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub line: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub start_char: usize,
    pub end_char: usize,
}

pub fn find_all_in_rope(rope: &Rope, query: &str, opts: SearchOptions) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let query_chars: Vec<char> = if opts.case_sensitive {
        query.chars().collect()
    } else {
        query.chars().flat_map(|c| c.to_lowercase()).collect()
    };
    let q_len = query_chars.len();
    if q_len == 0 {
        return Vec::new();
    }

    let mut matches = Vec::new();
    let total_lines = rope.len_lines();

    for line_idx in 0..total_lines {
        let line = rope.line(line_idx);
        if line.is_empty() {
            continue;
        }
        let line_start_char = rope.line_to_char(line_idx);
        let raw_chars: Vec<char> = line.chars().collect();
        if raw_chars.len() < q_len {
            continue;
        }

        if opts.case_sensitive {
            let mut col = 0;
            while col + q_len <= raw_chars.len() {
                if raw_chars[col..col + q_len] == query_chars[..] {
                    if !opts.whole_word || is_whole_word(&raw_chars, col, col + q_len) {
                        matches.push(SearchMatch {
                            line: line_idx,
                            start_col: col,
                            end_col: col + q_len,
                            start_char: line_start_char + col,
                            end_char: line_start_char + col + q_len,
                        });
                        col += q_len;
                        continue;
                    }
                }
                col += 1;
            }
        } else {
            // Fast path when each char maps 1:1 to lowercase; handles multi-char lowercases cleanly via byte matching on lowercased strings
            let line_lower = line.to_lowercase();
            let query_lower = query.to_lowercase();
            if line_lower.len() < query_lower.len() {
                continue;
            }
            // If char counts match (almost all ASCII/Indonesian/European text), map indices directly
            let lower_chars: Vec<char> = line_lower.chars().collect();
            if lower_chars.len() == raw_chars.len() && lower_chars.len() >= q_len {
                let mut col = 0;
                while col + q_len <= lower_chars.len() {
                    if lower_chars[col..col + q_len] == query_chars[..] {
                        if !opts.whole_word || is_whole_word(&raw_chars, col, col + q_len) {
                            matches.push(SearchMatch {
                                line: line_idx,
                                start_col: col,
                                end_col: col + q_len,
                                start_char: line_start_char + col,
                                end_char: line_start_char + col + q_len,
                            });
                            col += q_len;
                            continue;
                        }
                    }
                    col += 1;
                }
            } else {
                // Fallback byte search on lowercased line
                let mut offset = 0;
                while let Some(pos) = line_lower[offset..].find(&query_lower) {
                    let abs_byte = offset + pos;
                    let start_col = line_lower[..abs_byte].chars().count();
                    let end_col = start_col + q_len;
                    if !opts.whole_word || is_whole_word(&raw_chars, start_col, end_col) {
                        matches.push(SearchMatch {
                            line: line_idx,
                            start_col,
                            end_col,
                            start_char: line_start_char + start_col,
                            end_char: line_start_char + end_col,
                        });
                    }
                    offset = abs_byte + query_lower.len().max(1);
                }
            }
        }
    }

    matches
}

fn is_whole_word(chars: &[char], start: usize, end: usize) -> bool {
    let left_ok = start == 0 || !is_word_char(chars[start - 1]);
    let right_ok = end >= chars.len() || !is_word_char(chars[end]);
    left_ok && right_ok
}

#[inline]
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Fuzzy match `query` against `candidate`. Returns `(score, matched_char_indices)`.
pub fn fuzzy_match(query: &str, candidate: &str) -> Option<(i32, Vec<usize>)> {
    let q_chars: Vec<char> = query.trim().chars().collect();
    if q_chars.is_empty() {
        return Some((0, Vec::new()));
    }
    let c_chars: Vec<char> = candidate.chars().collect();
    if c_chars.len() < q_chars.len() {
        return None;
    }

    let q_lower: Vec<char> = q_chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let c_lower: Vec<char> = c_chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();

    // Quick subsequence verification
    let mut qi = 0;
    let mut matched_indices = Vec::with_capacity(q_lower.len());
    for (ci, &cc) in c_lower.iter().enumerate() {
        if qi < q_lower.len() && cc == q_lower[qi] {
            matched_indices.push(ci);
            qi += 1;
        }
    }
    if qi < q_lower.len() {
        return None;
    }

    // Score match quality: consecutive, boundary hits, filename hits, exact case
    let last_sep = c_chars
        .iter()
        .rposition(|&c| c == '/' || c == '\\')
        .map(|p| p + 1)
        .unwrap_or(0);

    let mut score: i32 = 100;
    let mut prev_idx: Option<usize> = None;

    for (mi, &ci) in matched_indices.iter().enumerate() {
        score += 10;
        if c_chars[ci] == q_chars[mi] {
            score += 4;
        }
        if ci >= last_sep {
            score += 8;
        }
        if let Some(prev) = prev_idx {
            if ci == prev + 1 {
                score += 18;
            } else {
                score -= ((ci - prev) as i32).min(12);
            }
        }
        if ci == 0 || ci == last_sep {
            score += 20;
        } else {
            let prev_c = c_chars[ci - 1];
            if matches!(prev_c, '/' | '\\' | '_' | '-' | '.' | ' ') {
                score += 16;
            } else if prev_c.is_lowercase() && c_chars[ci].is_uppercase() {
                score += 14;
            }
        }
        prev_idx = Some(ci);
    }

    // Prefer shorter candidates
    score -= (c_chars.len() as i32) / 3;
    Some((score, matched_indices))
}

#[derive(Debug, Clone)]
pub struct WorkspaceSearchResult {
    pub path: PathBuf,
    pub rel_path: String,
    pub line: usize,
    pub col: usize,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub enum WorkspaceSearchEvent {
    Batch(Vec<WorkspaceSearchResult>),
    Done { files_scanned: usize },
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    "__pycache__",
    ".next",
    ".venv",
    ".cargo",
];

const MAX_SEARCH_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TOTAL_RESULTS: usize = 500;

pub fn spawn_workspace_search(
    root: PathBuf,
    query: String,
    opts: SearchOptions,
    cancel: Arc<AtomicBool>,
) -> Receiver<WorkspaceSearchEvent> {
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        if query.is_empty() {
            let _ = tx.send(WorkspaceSearchEvent::Done { files_scanned: 0 });
            return;
        }

        let mut stack = vec![root.clone()];
        let mut batch = Vec::new();
        let mut total_results = 0;
        let mut files_scanned = 0;

        while let Some(dir) = stack.pop() {
            if cancel.load(Ordering::Relaxed) || total_results >= MAX_TOTAL_RESULTS {
                break;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut dirs = Vec::new();
            let mut files = Vec::new();

            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if let Ok(ft) = entry.file_type() {
                    if ft.is_dir() {
                        if !SKIP_DIRS.contains(&name_str.as_ref()) {
                            dirs.push(path);
                        }
                    } else if ft.is_file() {
                        files.push(path);
                    }
                }
            }

            dirs.sort();
            files.sort();
            for d in dirs.into_iter().rev() {
                stack.push(d);
            }

            for file_path in files {
                if cancel.load(Ordering::Relaxed) || total_results >= MAX_TOTAL_RESULTS {
                    break;
                }
                let Ok(meta) = fs::metadata(&file_path) else {
                    continue;
                };
                if meta.len() > MAX_SEARCH_FILE_BYTES {
                    continue;
                }
                let Ok(bytes) = fs::read(&file_path) else {
                    continue;
                };
                // Skip binary files (NUL byte in first 1024 bytes)
                let check_len = bytes.len().min(1024);
                if bytes[..check_len].contains(&0) {
                    continue;
                }
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                files_scanned += 1;

                let rel_path = file_path
                    .strip_prefix(&root)
                    .unwrap_or(&file_path)
                    .to_string_lossy()
                    .replace('\\', "/");

                let rope = Rope::from_str(&text.replace("\r\n", "\n"));
                let file_matches = find_all_in_rope(&rope, &query, opts);
                for m in file_matches {
                    if total_results >= MAX_TOTAL_RESULTS {
                        break;
                    }
                    let line_text = rope.line(m.line);
                    let preview = truncate_preview(&line_text, m.start_col, 100);
                    batch.push(WorkspaceSearchResult {
                        path: file_path.clone(),
                        rel_path: rel_path.clone(),
                        line: m.line,
                        col: m.start_col,
                        preview,
                    });
                    total_results += 1;
                }

                if batch.len() >= 25 {
                    let _ = tx.send(WorkspaceSearchEvent::Batch(std::mem::take(&mut batch)));
                }
            }
        }

        if !batch.is_empty() {
            let _ = tx.send(WorkspaceSearchEvent::Batch(batch));
        }
        let _ = tx.send(WorkspaceSearchEvent::Done { files_scanned });
    });

    rx
}

fn truncate_preview(line: &str, col: usize, max_chars: usize) -> String {
    let trimmed_leading = line.len() - line.trim_start().len();
    let trimmed = line.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= max_chars {
        return trimmed.to_string();
    }
    let adj_col = col.saturating_sub(line[..trimmed_leading].chars().count());
    let start = adj_col.saturating_sub(max_chars / 3);
    let end = (start + max_chars).min(chars.len());
    let mut out = String::new();
    if start > 0 {
        out.push_str("...");
    }
    for ch in &chars[start..end] {
        out.push(*ch);
    }
    if end < chars.len() {
        out.push_str("...");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_case_and_whole_word() {
        let rope = Rope::from_str("fn foo_bar() {\n  let foo = Foo + foo;\n}");
        let all = find_all_in_rope(
            &rope,
            "foo",
            SearchOptions {
                case_sensitive: false,
                whole_word: false,
            },
        );
        assert_eq!(all.len(), 4);

        let whole = find_all_in_rope(
            &rope,
            "foo",
            SearchOptions {
                case_sensitive: true,
                whole_word: true,
            },
        );
        assert_eq!(whole.len(), 2);
        assert_eq!(whole[0].line, 1);
        assert_eq!(whole[0].start_col, 6);
    }

    #[test]
    fn fuzzy_ranking_prefers_filename_and_boundaries() {
        let a = fuzzy_match("edv", "src/ui/editor_view.rs").unwrap();
        let b = fuzzy_match("edv", "src/engine/document_validator_extra.rs").unwrap();
        assert!(a.0 > b.0);
        assert!(fuzzy_match("xyz", "src/main.rs").is_none());
    }
}
