use std::cmp::max;
use std::sync::Arc;

const MAX_LEAF_BYTES: usize = 2048;
const MIN_LEAF_BYTES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::CrLf => "CRLF",
        }
    }
}

#[derive(Debug, Clone)]
enum Node {
    Leaf {
        text: String,
        chars: usize,
        newlines: usize,
    },
    Branch {
        left: Arc<Node>,
        right: Arc<Node>,
        bytes: usize,
        chars: usize,
        newlines: usize,
        height: u16,
    },
}

impl Node {
    fn leaf(text: String) -> Arc<Self> {
        let chars = text.chars().count();
        let newlines = text.bytes().filter(|&b| b == b'\n').count();
        Arc::new(Node::Leaf {
            text,
            chars,
            newlines,
        })
    }

    fn branch(left: Arc<Node>, right: Arc<Node>) -> Arc<Self> {
        let bytes = left.len_bytes() + right.len_bytes();
        let chars = left.len_chars() + right.len_chars();
        let newlines = left.newlines() + right.newlines();
        let height = 1 + max(left.height(), right.height());
        Arc::new(Node::Branch {
            left,
            right,
            bytes,
            chars,
            newlines,
            height,
        })
    }

    #[inline]
    fn len_bytes(&self) -> usize {
        match self {
            Node::Leaf { text, .. } => text.len(),
            Node::Branch { bytes, .. } => *bytes,
        }
    }

    #[inline]
    fn len_chars(&self) -> usize {
        match self {
            Node::Leaf { chars, .. } => *chars,
            Node::Branch { chars, .. } => *chars,
        }
    }

    #[inline]
    fn newlines(&self) -> usize {
        match self {
            Node::Leaf { newlines, .. } => *newlines,
            Node::Branch { newlines, .. } => *newlines,
        }
    }

    #[inline]
    fn height(&self) -> u16 {
        match self {
            Node::Leaf { .. } => 1,
            Node::Branch { height, .. } => *height,
        }
    }

    fn balance_factor(&self) -> i32 {
        match self {
            Node::Leaf { .. } => 0,
            Node::Branch { left, right, .. } => left.height() as i32 - right.height() as i32,
        }
    }

    fn rotate_left(node: &Arc<Node>) -> Arc<Node> {
        if let Node::Branch { left, right, .. } = node.as_ref() {
            if let Node::Branch {
                left: rl,
                right: rr,
                ..
            } = right.as_ref()
            {
                let new_left = Node::branch(Arc::clone(left), Arc::clone(rl));
                return Node::branch(new_left, Arc::clone(rr));
            }
        }
        Arc::clone(node)
    }

    fn rotate_right(node: &Arc<Node>) -> Arc<Node> {
        if let Node::Branch { left, right, .. } = node.as_ref() {
            if let Node::Branch {
                left: ll,
                right: lr,
                ..
            } = left.as_ref()
            {
                let new_right = Node::branch(Arc::clone(lr), Arc::clone(right));
                return Node::branch(Arc::clone(ll), new_right);
            }
        }
        Arc::clone(node)
    }

    fn balance(left: Arc<Node>, right: Arc<Node>) -> Arc<Node> {
        let node = Node::branch(left, right);
        let bf = node.balance_factor();
        if bf > 1 {
            if let Node::Branch { left, right, .. } = node.as_ref() {
                if left.balance_factor() < 0 {
                    let rotated_left = Node::rotate_left(left);
                    return Node::rotate_right(&Node::branch(rotated_left, Arc::clone(right)));
                }
                return Node::rotate_right(&node);
            }
        } else if bf < -1 {
            if let Node::Branch { left, right, .. } = node.as_ref() {
                if right.balance_factor() > 0 {
                    let rotated_right = Node::rotate_right(right);
                    return Node::rotate_left(&Node::branch(Arc::clone(left), rotated_right));
                }
                return Node::rotate_left(&node);
            }
        }
        node
    }

    fn join(left: Arc<Node>, right: Arc<Node>) -> Arc<Node> {
        if left.len_bytes() == 0 {
            return right;
        }
        if right.len_bytes() == 0 {
            return left;
        }
        if left.len_bytes() + right.len_bytes() <= MAX_LEAF_BYTES {
            if let (Node::Leaf { text: lt, .. }, Node::Leaf { text: rt, .. }) =
                (left.as_ref(), right.as_ref())
            {
                let mut combined = String::with_capacity(lt.len() + rt.len());
                combined.push_str(lt);
                combined.push_str(rt);
                return Node::leaf(combined);
            }
        }
        let lh = left.height() as i32;
        let rh = right.height() as i32;
        if (lh - rh).abs() <= 1 {
            return Node::branch(left, right);
        }
        if lh > rh + 1 {
            if let Node::Branch {
                left: ll,
                right: lr,
                ..
            } = left.as_ref()
            {
                let new_right = Node::join(Arc::clone(lr), right);
                return Node::balance(Arc::clone(ll), new_right);
            }
        } else if rh > lh + 1 {
            if let Node::Branch {
                left: rl,
                right: rr,
                ..
            } = right.as_ref()
            {
                let new_left = Node::join(left, Arc::clone(rl));
                return Node::balance(new_left, Arc::clone(rr));
            }
        }
        Node::balance(left, right)
    }

    fn from_str_balanced(s: &str) -> Arc<Node> {
        if s.len() <= MAX_LEAF_BYTES {
            return Node::leaf(s.to_string());
        }
        let mut chunks = Vec::new();
        let mut start = 0;
        while start < s.len() {
            let mut end = (start + MAX_LEAF_BYTES).min(s.len());
            while end > start && !s.is_char_boundary(end) {
                end -= 1;
            }
            if end == start {
                // Single char somehow > MAX_LEAF_BYTES (impossible for UTF-8, max 4 bytes)
                end = s.len();
            }
            chunks.push(Node::leaf(s[start..end].to_string()));
            start = end;
        }
        Self::build_from_leaves(&chunks)
    }

    fn build_from_leaves(leaves: &[Arc<Node>]) -> Arc<Node> {
        debug_assert!(!leaves.is_empty());
        if leaves.len() == 1 {
            return Arc::clone(&leaves[0]);
        }
        let mid = leaves.len() / 2;
        let left = Self::build_from_leaves(&leaves[..mid]);
        let right = Self::build_from_leaves(&leaves[mid..]);
        Node::join(left, right)
    }

    fn split_at_char(&self, char_idx: usize) -> (Arc<Node>, Arc<Node>) {
        if char_idx == 0 {
            return (Node::leaf(String::new()), Arc::new(self.clone()));
        }
        if char_idx >= self.len_chars() {
            return (Arc::new(self.clone()), Node::leaf(String::new()));
        }
        match self {
            Node::Leaf { text, .. } => {
                let byte_idx = char_to_byte_idx(text, char_idx);
                let left = Node::leaf(text[..byte_idx].to_string());
                let right = Node::leaf(text[byte_idx..].to_string());
                (left, right)
            }
            Node::Branch { left, right, .. } => {
                let lc = left.len_chars();
                if char_idx < lc {
                    let (ll, lr) = left.split_at_char(char_idx);
                    (ll, Node::join(lr, Arc::clone(right)))
                } else if char_idx == lc {
                    (Arc::clone(left), Arc::clone(right))
                } else {
                    let (rl, rr) = right.split_at_char(char_idx - lc);
                    (Node::join(Arc::clone(left), rl), rr)
                }
            }
        }
    }

    fn char_at(&self, char_idx: usize) -> Option<char> {
        if char_idx >= self.len_chars() {
            return None;
        }
        match self {
            Node::Leaf { text, .. } => text.chars().nth(char_idx),
            Node::Branch { left, right, .. } => {
                let lc = left.len_chars();
                if char_idx < lc {
                    left.char_at(char_idx)
                } else {
                    right.char_at(char_idx - lc)
                }
            }
        }
    }

    fn line_to_char(&self, line_idx: usize) -> usize {
        if line_idx == 0 {
            return 0;
        }
        if line_idx > self.newlines() {
            return self.len_chars();
        }
        match self {
            Node::Leaf { text, .. } => {
                let mut seen_newlines = 0;
                for (ci, ch) in text.chars().enumerate() {
                    if ch == '\n' {
                        seen_newlines += 1;
                        if seen_newlines == line_idx {
                            return ci + 1;
                        }
                    }
                }
                self.len_chars()
            }
            Node::Branch { left, right, .. } => {
                let l_nl = left.newlines();
                if line_idx <= l_nl {
                    left.line_to_char(line_idx)
                } else {
                    left.len_chars() + right.line_to_char(line_idx - l_nl)
                }
            }
        }
    }

    fn char_to_line(&self, char_idx: usize) -> usize {
        if char_idx == 0 {
            return 0;
        }
        if char_idx >= self.len_chars() {
            return self.newlines();
        }
        match self {
            Node::Leaf { text, .. } => {
                let mut nl = 0;
                for (ci, ch) in text.chars().enumerate() {
                    if ci >= char_idx {
                        break;
                    }
                    if ch == '\n' {
                        nl += 1;
                    }
                }
                nl
            }
            Node::Branch { left, right, .. } => {
                let lc = left.len_chars();
                if char_idx < lc {
                    left.char_to_line(char_idx)
                } else {
                    left.newlines() + right.char_to_line(char_idx - lc)
                }
            }
        }
    }

    fn collect_slice(&self, start: usize, end: usize, out: &mut String) {
        if start >= end || start >= self.len_chars() {
            return;
        }
        let end = end.min(self.len_chars());
        match self {
            Node::Leaf { text, .. } => {
                let b_start = char_to_byte_idx(text, start);
                let b_end = char_to_byte_idx(text, end);
                out.push_str(&text[b_start..b_end]);
            }
            Node::Branch { left, right, .. } => {
                let lc = left.len_chars();
                if start < lc {
                    left.collect_slice(start, end.min(lc), out);
                }
                if end > lc {
                    right.collect_slice(start.saturating_sub(lc), end - lc, out);
                }
            }
        }
    }

    fn collect_all(&self, out: &mut String) {
        match self {
            Node::Leaf { text, .. } => out.push_str(text),
            Node::Branch { left, right, .. } => {
                left.collect_all(out);
                right.collect_all(out);
            }
        }
    }

    fn maybe_rebalance_small(&self) -> Arc<Node> {
        match self {
            Node::Branch { left, right, .. } => {
                if left.len_bytes() + right.len_bytes() <= MIN_LEAF_BYTES {
                    let mut s = String::with_capacity(left.len_bytes() + right.len_bytes());
                    left.collect_all(&mut s);
                    right.collect_all(&mut s);
                    return Node::leaf(s);
                }
                Node::join(Arc::clone(left), Arc::clone(right))
            }
            Node::Leaf { .. } => Arc::new(self.clone()),
        }
    }
}

#[inline]
fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Balanced chunked UTF-8 text rope tracking bytes, Unicode scalar chars, and newlines.
#[derive(Debug, Clone)]
pub struct Rope {
    root: Arc<Node>,
}

impl Default for Rope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rope {
    pub fn new() -> Self {
        Self {
            root: Node::leaf(String::new()),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        Self {
            root: Node::from_str_balanced(s),
        }
    }

    #[inline]
    pub fn len_bytes(&self) -> usize {
        self.root.len_bytes()
    }

    #[inline]
    pub fn len_chars(&self) -> usize {
        self.root.len_chars()
    }

    #[inline]
    pub fn len_lines(&self) -> usize {
        self.root.newlines() + 1
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    pub fn insert_char_idx(&mut self, char_idx: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let idx = char_idx.min(self.len_chars());
        let (left, right) = self.root.split_at_char(idx);
        let mid = Node::from_str_balanced(text);
        self.root = Node::join(Node::join(left, mid), right);
    }

    pub fn remove_char_range(&mut self, start: usize, end: usize) -> String {
        let len = self.len_chars();
        let start = start.min(len);
        let end = end.min(len);
        if start >= end {
            return String::new();
        }
        let (left, rest) = self.root.split_at_char(start);
        let (removed, right) = rest.split_at_char(end - start);
        let mut out = String::with_capacity(removed.len_bytes());
        removed.collect_all(&mut out);
        self.root = Node::join(left, right).maybe_rebalance_small();
        out
    }

    pub fn line_to_char(&self, line_idx: usize) -> usize {
        self.root.line_to_char(line_idx)
    }

    pub fn char_to_line(&self, char_idx: usize) -> usize {
        self.root.char_to_line(char_idx)
    }

    /// Returns the line text without its trailing `\n`.
    pub fn line(&self, line_idx: usize) -> String {
        if line_idx >= self.len_lines() {
            return String::new();
        }
        let start = self.line_to_char(line_idx);
        let next_start = if line_idx + 1 < self.len_lines() {
            self.line_to_char(line_idx + 1)
        } else {
            self.len_chars()
        };
        let mut end = next_start;
        if end > start && self.char_at(end - 1) == Some('\n') {
            end -= 1;
        }
        let mut s = self.slice_chars(start, end);
        if s.ends_with('\r') {
            s.pop();
        }
        s
    }

    /// Returns the number of characters in `line_idx`, excluding trailing `\n`.
    pub fn line_len_chars(&self, line_idx: usize) -> usize {
        if line_idx >= self.len_lines() {
            return 0;
        }
        let start = self.line_to_char(line_idx);
        let next_start = if line_idx + 1 < self.len_lines() {
            self.line_to_char(line_idx + 1)
        } else {
            self.len_chars()
        };
        let mut end = next_start;
        if end > start && self.char_at(end - 1) == Some('\n') {
            end -= 1;
        }
        end.saturating_sub(start)
    }

    pub fn slice_chars(&self, start: usize, end: usize) -> String {
        if start >= end {
            return String::new();
        }
        let mut out = String::new();
        self.root.collect_slice(start, end, &mut out);
        out
    }

    pub fn char_at(&self, char_idx: usize) -> Option<char> {
        self.root.char_at(char_idx)
    }

    pub fn to_string_with_eol(&self, eol: LineEnding) -> String {
        let raw = self.to_string();
        match eol {
            LineEnding::Lf => raw,
            LineEnding::CrLf => raw.replace('\n', "\r\n"),
        }
    }
}

impl std::fmt::Display for Rope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = String::with_capacity(self.len_bytes());
        self.root.collect_all(&mut s);
        f.write_str(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_basic_rope() {
        let r = Rope::new();
        assert_eq!(r.len_bytes(), 0);
        assert_eq!(r.len_chars(), 0);
        assert_eq!(r.len_lines(), 1);
        assert_eq!(r.line(0), "");
        assert_eq!(r.line_len_chars(0), 0);
        assert_eq!(r.char_to_line(0), 0);
        assert_eq!(r.line_to_char(0), 0);
    }

    #[test]
    fn utf8_and_multiline_operations() {
        let mut r = Rope::from_str("halo dunia\nbaris kedua 🚀\nakhir");
        assert_eq!(r.len_lines(), 3);
        assert_eq!(r.line(0), "halo dunia");
        assert_eq!(r.line(1), "baris kedua 🚀");
        assert_eq!(r.line(2), "akhir");
        assert_eq!(r.line_len_chars(1), "baris kedua 🚀".chars().count());
        assert_eq!(r.char_to_line(0), 0);
        assert_eq!(r.char_to_line(10), 0); // '\n'
        assert_eq!(r.char_to_line(11), 1); // 'b'
        assert_eq!(r.line_to_char(2), 25);

        r.insert_char_idx(23, "✨");
        assert_eq!(r.line(1), "baris kedua ✨🚀");

        let removed = r.remove_char_range(5, 11);
        assert_eq!(removed, "dunia\n");
        assert_eq!(r.len_lines(), 2);
        assert_eq!(r.line(0), "halo baris kedua ✨🚀");
    }

    #[test]
    fn large_50k_lines_performance_and_correctness() {
        let mut source = String::with_capacity(50_000 * 16);
        for i in 0..50_000 {
            source.push_str(&format!("line_{:05}_payload\n", i));
        }
        let mut r = Rope::from_str(&source);
        assert_eq!(r.len_lines(), 50_001);
        assert_eq!(r.line(25_432), "line_25432_payload");
        assert_eq!(r.line(50_000), "");

        let target = r.line_to_char(25_432);
        assert_eq!(r.char_to_line(target), 25_432);
        r.insert_char_idx(target, "// ");
        assert_eq!(r.line(25_432), "// line_25432_payload");

        let del_start = r.line_to_char(100);
        let del_end = r.line_to_char(200);
        r.remove_char_range(del_start, del_end);
        assert_eq!(r.len_lines(), 49_901);
        assert_eq!(r.line(100), "line_00200_payload");
    }

    #[test]
    fn line_ending_conversion() {
        let r = Rope::from_str("a\nb\nc");
        assert_eq!(r.to_string_with_eol(LineEnding::Lf), "a\nb\nc");
        assert_eq!(r.to_string_with_eol(LineEnding::CrLf), "a\r\nb\r\nc");
    }
}
