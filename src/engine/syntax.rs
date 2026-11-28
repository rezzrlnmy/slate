use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Language {
    PlainText,
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Go,
    C,
    Cpp,
    Json,
    Toml,
    Yaml,
    Markdown,
    Html,
    Css,
    Shell,
    Sql,
    Lua,
}

impl Language {
    pub fn from_path(path: &Path) -> Self {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match file_name.as_str() {
            "cargo.toml" | "pyproject.toml" => return Language::Toml,
            "makefile" | "dockerfile" | ".bashrc" | ".zshrc" | ".profile" | ".gitignore" => {
                return Language::Shell
            }
            "package.json" | "tsconfig.json" => return Language::Json,
            _ => {}
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match ext.as_str() {
            "rs" => Language::Rust,
            "js" | "mjs" | "cjs" | "jsx" => Language::JavaScript,
            "ts" | "mts" | "cts" | "tsx" => Language::TypeScript,
            "py" | "pyw" | "pyi" => Language::Python,
            "go" => Language::Go,
            "c" | "h" => Language::C,
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Language::Cpp,
            "json" | "jsonc" => Language::Json,
            "toml" => Language::Toml,
            "yaml" | "yml" => Language::Yaml,
            "md" | "markdown" | "mdx" => Language::Markdown,
            "html" | "htm" | "xml" | "svg" => Language::Html,
            "css" | "scss" | "sass" => Language::Css,
            "sh" | "bash" | "zsh" | "fish" => Language::Shell,
            "sql" => Language::Sql,
            "lua" => Language::Lua,
            _ => Language::PlainText,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Language::PlainText => "Plain Text",
            Language::Rust => "Rust",
            Language::JavaScript => "JavaScript",
            Language::TypeScript => "TypeScript",
            Language::Python => "Python",
            Language::Go => "Go",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::Json => "JSON",
            Language::Toml => "TOML",
            Language::Yaml => "YAML",
            Language::Markdown => "Markdown",
            Language::Html => "HTML",
            Language::Css => "CSS",
            Language::Shell => "Shell",
            Language::Sql => "SQL",
            Language::Lua => "Lua",
        }
    }

    pub fn comment_prefix(self) -> Option<&'static str> {
        match self {
            Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Go
            | Language::C
            | Language::Cpp
            | Language::Css => Some("//"),
            Language::Python | Language::Toml | Language::Yaml | Language::Shell => Some("#"),
            Language::Sql | Language::Lua => Some("--"),
            Language::PlainText | Language::Json | Language::Markdown | Language::Html => None,
        }
    }

    fn line_comment_bytes(self) -> Option<&'static [u8]> {
        match self {
            Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Go
            | Language::C
            | Language::Cpp
            | Language::Css => Some(b"//"),
            Language::Python | Language::Toml | Language::Yaml | Language::Shell => Some(b"#"),
            Language::Sql | Language::Lua => Some(b"--"),
            Language::PlainText | Language::Json | Language::Markdown | Language::Html => None,
        }
    }

    fn supports_c_block_comment(self) -> bool {
        matches!(
            self,
            Language::Rust
                | Language::JavaScript
                | Language::TypeScript
                | Language::Go
                | Language::C
                | Language::Cpp
                | Language::Css
                | Language::Sql
        )
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Language::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
                "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match",
                "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
                "super", "trait", "true", "type", "unsafe", "use", "where", "while",
            ],
            Language::JavaScript | Language::TypeScript => &[
                "as",
                "async",
                "await",
                "break",
                "case",
                "catch",
                "class",
                "const",
                "continue",
                "debugger",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "export",
                "extends",
                "false",
                "finally",
                "for",
                "from",
                "function",
                "if",
                "implements",
                "import",
                "in",
                "instanceof",
                "interface",
                "let",
                "new",
                "null",
                "of",
                "package",
                "private",
                "protected",
                "public",
                "readonly",
                "return",
                "static",
                "super",
                "switch",
                "this",
                "throw",
                "true",
                "try",
                "type",
                "typeof",
                "undefined",
                "var",
                "void",
                "while",
                "with",
                "yield",
            ],
            Language::Python => &[
                "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
                "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
                "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass",
                "raise", "return", "self", "try", "while", "with", "yield",
            ],
            Language::Go => &[
                "break",
                "case",
                "chan",
                "const",
                "continue",
                "default",
                "defer",
                "else",
                "fallthrough",
                "false",
                "for",
                "func",
                "go",
                "goto",
                "if",
                "import",
                "interface",
                "map",
                "nil",
                "package",
                "range",
                "return",
                "select",
                "struct",
                "switch",
                "true",
                "type",
                "var",
            ],
            Language::C | Language::Cpp => &[
                "auto",
                "break",
                "case",
                "class",
                "const",
                "constexpr",
                "continue",
                "default",
                "delete",
                "do",
                "else",
                "enum",
                "explicit",
                "extern",
                "false",
                "for",
                "friend",
                "goto",
                "if",
                "inline",
                "namespace",
                "new",
                "noexcept",
                "nullptr",
                "operator",
                "override",
                "private",
                "protected",
                "public",
                "return",
                "sizeof",
                "static",
                "struct",
                "switch",
                "template",
                "this",
                "throw",
                "true",
                "try",
                "typedef",
                "typename",
                "union",
                "using",
                "virtual",
                "volatile",
                "while",
            ],
            Language::Json => &["true", "false", "null"],
            Language::Toml | Language::Yaml => &["true", "false", "null", "yes", "no"],
            Language::Shell => &[
                "if", "then", "else", "elif", "fi", "case", "esac", "for", "while", "until", "do",
                "done", "in", "function", "return", "exit", "export", "local", "readonly", "true",
                "false",
            ],
            Language::Sql => &[
                "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE",
                "CREATE", "TABLE", "ALTER", "DROP", "JOIN", "INNER", "LEFT", "RIGHT", "ON", "AND",
                "OR", "NOT", "NULL", "AS", "ORDER", "BY", "GROUP", "HAVING", "LIMIT", "OFFSET",
                "PRIMARY", "KEY", "INDEX", "DISTINCT", "UNION", "select", "from", "where",
                "insert", "into", "values", "update", "set", "delete", "create", "table", "join",
                "on", "and", "or", "not", "null", "as", "order", "by", "group", "limit",
            ],
            Language::Lua => &[
                "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto",
                "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true",
                "until", "while",
            ],
            Language::PlainText | Language::Markdown | Language::Html | Language::Css => &[],
        }
    }

    fn types(self) -> &'static [&'static str] {
        match self {
            Language::Rust => &[
                "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str",
                "u8", "u16", "u32", "u64", "u128", "usize", "String", "Vec", "Option", "Result",
                "Box", "Arc", "Rc", "HashMap", "HashSet", "Path", "PathBuf", "Ok", "Err", "Some",
                "None",
            ],
            Language::TypeScript | Language::JavaScript => &[
                "string", "number", "boolean", "object", "unknown", "never", "any", "Promise",
                "Array", "Record", "Map", "Set", "Date", "Error",
            ],
            Language::Python => &[
                "int", "float", "str", "bool", "list", "dict", "tuple", "set", "bytes", "object",
                "Exception",
            ],
            Language::Go => &[
                "bool", "byte", "complex64", "complex128", "error", "float32", "float64", "int",
                "int8", "int16", "int32", "int64", "rune", "string", "uint", "uint8", "uint16",
                "uint32", "uint64", "uintptr", "any",
            ],
            Language::C | Language::Cpp => &[
                "void", "bool", "char", "short", "int", "long", "float", "double", "signed",
                "unsigned", "size_t", "ssize_t", "int8_t", "int16_t", "int32_t", "int64_t",
                "uint8_t", "uint16_t", "uint32_t", "uint64_t", "std", "string", "vector",
            ],
            Language::Sql => &[
                "INT", "INTEGER", "BIGINT", "TEXT", "VARCHAR", "BOOLEAN", "TIMESTAMP", "UUID",
                "FLOAT", "JSONB",
            ],
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Normal,
    Keyword,
    Type,
    Function,
    String,
    Number,
    Comment,
    Operator,
    Macro,
    Key,
    Heading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineState {
    #[default]
    Normal,
    BlockComment(u8),
    MultiString(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenSpan {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

#[derive(Debug, Clone)]
struct CachedLine {
    end_state: LineState,
    tokens: Vec<TokenSpan>,
}

/// Lazily caches per-line syntax highlighting state and token spans for a document version.
#[derive(Debug, Clone, Default)]
pub struct SyntaxCache {
    version: u64,
    lines: Vec<CachedLine>,
}

impl SyntaxCache {
    pub fn invalidate(&mut self) {
        self.lines.clear();
    }

    /// Ensures lines `0..=target_line` are tokenized for `(version, language)`.
    pub fn get_line_tokens<'a, F>(
        &'a mut self,
        version: u64,
        language: Language,
        target_line: usize,
        mut fetch_line: F,
    ) -> &'a [TokenSpan]
    where
        F: FnMut(usize) -> String,
    {
        if self.version != version {
            self.version = version;
            self.lines.clear();
        }

        while self.lines.len() <= target_line {
            let idx = self.lines.len();
            let prev_state = if idx == 0 {
                LineState::Normal
            } else {
                self.lines[idx - 1].end_state
            };
            let line_text = fetch_line(idx);
            let (tokens, end_state) = tokenize_line(language, &line_text, prev_state);
            self.lines.push(CachedLine { end_state, tokens });
        }

        &self.lines[target_line].tokens
    }
}

pub fn tokenize_line(
    lang: Language,
    line: &str,
    mut state: LineState,
) -> (Vec<TokenSpan>, LineState) {
    if lang == Language::PlainText || line.is_empty() {
        return (
            if line.is_empty() {
                Vec::new()
            } else {
                vec![TokenSpan {
                    start: 0,
                    end: line.len(),
                    kind: TokenKind::Normal,
                }]
            },
            LineState::Normal,
        );
    }

    if lang == Language::Markdown {
        return tokenize_markdown(line);
    }
    if lang == Language::Html {
        return tokenize_html(line, state);
    }

    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut spans: Vec<TokenSpan> = Vec::new();

    // Handle continuation from previous line
    match state {
        LineState::BlockComment(depth) if depth > 0 => {
            let start = 0;
            let mut d = depth;
            while i < len {
                if lang == Language::Rust && i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*'
                {
                    d = d.saturating_add(1);
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    d -= 1;
                    if d == 0 {
                        state = LineState::Normal;
                        break;
                    }
                } else {
                    i = next_char_boundary(line, i);
                }
            }
            if d > 0 {
                state = LineState::BlockComment(d);
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Comment,
            });
            if state != LineState::Normal {
                return (spans, state);
            }
        }
        LineState::MultiString(quote) => {
            let start = 0;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i = next_char_boundary(line, i + 1);
                    continue;
                }
                if bytes[i] == quote as u8 {
                    i += 1;
                    state = LineState::Normal;
                    break;
                }
                i = next_char_boundary(line, i);
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::String,
            });
            if state != LineState::Normal {
                return (spans, state);
            }
        }
        _ => {}
    }

    // TOML section headers `[package]`
    if lang == Language::Toml {
        let trimmed_start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(len);
        if trimmed_start < len && bytes[trimmed_start] == b'[' {
            if let Some(close_rel) = line[trimmed_start..].find(']') {
                let end = trimmed_start + close_rel + 1;
                if trimmed_start > 0 {
                    spans.push(TokenSpan {
                        start: 0,
                        end: trimmed_start,
                        kind: TokenKind::Normal,
                    });
                }
                spans.push(TokenSpan {
                    start: trimmed_start,
                    end,
                    kind: TokenKind::Heading,
                });
                i = end;
            }
        }
    }

    let line_comment = lang.line_comment_bytes();

    while i < len {
        // Line comment
        if let Some(lc) = line_comment {
            if bytes[i..].starts_with(lc) {
                spans.push(TokenSpan {
                    start: i,
                    end: len,
                    kind: TokenKind::Comment,
                });
                return (merge_spans(spans), state);
            }
        }

        // Block comment start
        if lang.supports_c_block_comment() && i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*'
        {
            let start = i;
            i += 2;
            let mut depth: u8 = 1;
            while i < len {
                if lang == Language::Rust && i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*'
                {
                    depth = depth.saturating_add(1);
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i = next_char_boundary(line, i);
                }
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Comment,
            });
            if depth > 0 {
                return (merge_spans(spans), LineState::BlockComment(depth));
            }
            continue;
        }

        // Preprocessor / Attributes / Decorators
        if (matches!(lang, Language::C | Language::Cpp | Language::Rust) && bytes[i] == b'#')
            || (lang == Language::Python && bytes[i] == b'@')
        {
            if matches!(lang, Language::C | Language::Cpp) {
                spans.push(TokenSpan {
                    start: i,
                    end: len,
                    kind: TokenKind::Macro,
                });
                return (merge_spans(spans), state);
            } else if lang == Language::Rust && i + 1 < len && (bytes[i + 1] == b'[' || bytes[i + 1] == b'!') {
                spans.push(TokenSpan {
                    start: i,
                    end: len,
                    kind: TokenKind::Macro,
                });
                return (merge_spans(spans), state);
            } else if lang == Language::Python {
                let start = i;
                i += 1;
                while i < len && (is_ident_continue(bytes[i]) || bytes[i] == b'.') {
                    i += 1;
                }
                spans.push(TokenSpan {
                    start,
                    end: i,
                    kind: TokenKind::Macro,
                });
                continue;
            }
        }

        // Strings
        if bytes[i] == b'"' || bytes[i] == b'\'' || (matches!(lang, Language::JavaScript | Language::TypeScript) && bytes[i] == b'`')
        {
            // In Rust, `'` might be a lifetime like `'a` or `'static` rather than a char literal
            if lang == Language::Rust && bytes[i] == b'\'' {
                let is_char_lit = (i + 2 < len && bytes[i + 1] == b'\\')
                    || (i + 2 < len && bytes[i + 2] == b'\'');
                if !is_char_lit {
                    let start = i;
                    i += 1;
                    while i < len && is_ident_continue(bytes[i]) {
                        i += 1;
                    }
                    spans.push(TokenSpan {
                        start,
                        end: i,
                        kind: TokenKind::Type,
                    });
                    continue;
                }
            }

            let quote = bytes[i] as char;
            let start = i;
            i += 1;
            let mut closed = false;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i = next_char_boundary(line, i + 1);
                    continue;
                }
                if bytes[i] == quote as u8 {
                    i += 1;
                    closed = true;
                    break;
                }
                i = next_char_boundary(line, i);
            }
            let kind = if lang == Language::Json && is_followed_by_colon(bytes, i) {
                TokenKind::Key
            } else {
                TokenKind::String
            };
            spans.push(TokenSpan {
                start,
                end: i,
                kind,
            });
            if !closed && quote == '`' {
                return (merge_spans(spans), LineState::MultiString(quote));
            }
            continue;
        }

        // Numbers
        if bytes[i].is_ascii_digit()
            && (i == 0 || !is_ident_continue(bytes[i - 1]))
        {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'_'
                    || (bytes[i] == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()))
            {
                i += 1;
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Number,
            });
            continue;
        }

        // Identifiers / Keywords / Types / Functions / Keys / Macros
        if is_ident_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < len && (is_ident_continue(bytes[i]) || (lang == Language::Css && bytes[i] == b'-')) {
                i += 1;
            }
            let word = &line[start..i];
            let kind = if matches!(lang, Language::Toml | Language::Yaml) && is_followed_by_assign_or_colon(bytes, i, lang) {
                TokenKind::Key
            } else if lang == Language::Rust && i < len && bytes[i] == b'!' {
                i += 1;
                TokenKind::Macro
            } else if lang.keywords().contains(&word) {
                TokenKind::Keyword
            } else if lang.types().contains(&word) {
                TokenKind::Type
            } else if is_followed_by_paren(bytes, i) {
                TokenKind::Function
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && word.chars().any(|c| c.is_ascii_lowercase())
            {
                TokenKind::Type
            } else {
                TokenKind::Normal
            };
            spans.push(TokenSpan {
                start,
                end: i,
                kind,
            });
            continue;
        }

        // Operators & punctuation
        if is_operator_byte(bytes[i]) {
            let start = i;
            i += 1;
            while i < len && is_operator_byte(bytes[i]) {
                i += 1;
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Operator,
            });
            continue;
        }

        // Whitespace / UTF-8 non-ASCII
        let start = i;
        while i < len
            && !is_ident_start(bytes[i])
            && !bytes[i].is_ascii_digit()
            && !is_operator_byte(bytes[i])
            && bytes[i] != b'"'
            && bytes[i] != b'\''
            && bytes[i] != b'`'
            && bytes[i] != b'#'
            && bytes[i] != b'@'
        {
            i = next_char_boundary(line, i);
        }
        if i == start {
            i = next_char_boundary(line, i);
        }
        spans.push(TokenSpan {
            start,
            end: i,
            kind: TokenKind::Normal,
        });
    }

    (merge_spans(spans), state)
}

fn tokenize_markdown(line: &str) -> (Vec<TokenSpan>, LineState) {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        return (
            vec![TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::Heading,
            }],
            LineState::Normal,
        );
    }
    if trimmed.starts_with("```") {
        return (
            vec![TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::Comment,
            }],
            LineState::Normal,
        );
    }
    if trimmed.starts_with('>') {
        return (
            vec![TokenSpan {
                start: 0,
                end: line.len(),
                kind: TokenKind::Comment,
            }],
            LineState::Normal,
        );
    }

    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'`' {
                i = next_char_boundary(line, i);
            }
            if i < bytes.len() {
                i += 1;
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::String,
            });
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b'`' {
                i = next_char_boundary(line, i);
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Normal,
            });
        }
    }
    (merge_spans(spans), LineState::Normal)
}

fn tokenize_html(line: &str, mut state: LineState) -> (Vec<TokenSpan>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut spans = Vec::new();
    let mut i = 0;

    if let LineState::BlockComment(1) = state {
        if let Some(end_rel) = line.find("-->") {
            let end = end_rel + 3;
            spans.push(TokenSpan {
                start: 0,
                end,
                kind: TokenKind::Comment,
            });
            i = end;
            state = LineState::Normal;
        } else {
            return (
                vec![TokenSpan {
                    start: 0,
                    end: len,
                    kind: TokenKind::Comment,
                }],
                LineState::BlockComment(1),
            );
        }
    }

    while i < len {
        if bytes[i..].starts_with(b"<!--") {
            if let Some(end_rel) = line[i + 4..].find("-->") {
                let end = i + 4 + end_rel + 3;
                spans.push(TokenSpan {
                    start: i,
                    end,
                    kind: TokenKind::Comment,
                });
                i = end;
            } else {
                spans.push(TokenSpan {
                    start: i,
                    end: len,
                    kind: TokenKind::Comment,
                });
                return (merge_spans(spans), LineState::BlockComment(1));
            }
        } else if bytes[i] == b'<' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'/' || bytes[i] == b'!' || bytes[i] == b'-') {
                i += 1;
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Keyword,
            });
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < len && bytes[i] != quote {
                i = next_char_boundary(line, i);
            }
            if i < len {
                i += 1;
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::String,
            });
        } else {
            let start = i;
            i = next_char_boundary(line, i);
            while i < len && bytes[i] != b'<' && bytes[i] != b'"' && bytes[i] != b'\'' {
                i = next_char_boundary(line, i);
            }
            spans.push(TokenSpan {
                start,
                end: i,
                kind: TokenKind::Normal,
            });
        }
    }

    (merge_spans(spans), state)
}

#[inline]
fn next_char_boundary(s: &str, idx: usize) -> usize {
    let mut next = idx + 1;
    while next < s.len() && !s.is_char_boundary(next) {
        next += 1;
    }
    next.min(s.len())
}

#[inline]
fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[inline]
fn is_operator_byte(b: u8) -> bool {
    matches!(
        b,
        b'=' | b'+' | b'-' | b'*' | b'/' | b'%' | b'!' | b'<' | b'>' | b'&' | b'|' | b'^' | b':' | b';'
    )
}

fn is_followed_by_paren(bytes: &[u8], mut i: usize) -> bool {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i < bytes.len() && bytes[i] == b'('
}

fn is_followed_by_colon(bytes: &[u8], mut i: usize) -> bool {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i < bytes.len() && bytes[i] == b':'
}

fn is_followed_by_assign_or_colon(bytes: &[u8], mut i: usize, lang: Language) -> bool {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return false;
    }
    match lang {
        Language::Toml => bytes[i] == b'=',
        Language::Yaml => bytes[i] == b':',
        _ => false,
    }
}

fn merge_spans(spans: Vec<TokenSpan>) -> Vec<TokenSpan> {
    let mut out: Vec<TokenSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        if span.start >= span.end {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if last.kind == span.kind && last.end == span.start {
                last.end = span.end;
                continue;
            }
        }
        out.push(span);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_multiline_comment_and_keywords() {
        let mut cache = SyntaxCache::default();
        let lines = [
            "fn main() {",
            "    /* start comment",
            "       still comment */ let x = 42;",
            "}",
        ];
        let t0 = cache
            .get_line_tokens(1, Language::Rust, 0, |i| lines[i].to_string())
            .to_vec();
        assert_eq!(t0[0].kind, TokenKind::Keyword); // fn
        assert_eq!(&lines[0][t0[0].start..t0[0].end], "fn");
        assert!(t0.iter().any(|s| s.kind == TokenKind::Function && &lines[0][s.start..s.end] == "main"));

        let t2 = cache
            .get_line_tokens(1, Language::Rust, 2, |i| lines[i].to_string())
            .to_vec();
        assert_eq!(t2[0].kind, TokenKind::Comment);
        assert!(t2.iter().any(|s| s.kind == TokenKind::Keyword && &lines[2][s.start..s.end] == "let"));
        assert!(t2.iter().any(|s| s.kind == TokenKind::Number && &lines[2][s.start..s.end] == "42"));
    }

    #[test]
    fn language_detection() {
        assert_eq!(Language::from_path(Path::new("Cargo.toml")), Language::Toml);
        assert_eq!(Language::from_path(Path::new("src/main.rs")), Language::Rust);
        assert_eq!(Language::from_path(Path::new("app.tsx")), Language::TypeScript);
        assert_eq!(Language::from_path(Path::new("README.md")), Language::Markdown);
    }
}
