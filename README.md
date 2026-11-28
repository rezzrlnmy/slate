# Slate

Ultra-lightweight native text editor written in Rust for Linux and Windows, designed for fast multitasking without UI bloat.

## Design Philosophy

- **Pure Rust Text Engine**: Custom balanced chunked UTF-8 rope (`src/engine/rope.rs`), coalesced undo/redo, bracket matching, and incremental viewport-bounded syntax highlighting with zero regex or web-engine dependencies.
- **Built for Multitasking**: Recursive horizontal/vertical split panes (`Ctrl+\`, `Ctrl+Shift+\`), quick-switch pane focus (`Ctrl+1..4`), persistent scratchpads (`Ctrl+Alt+N`), instant fuzzy Quick Open (`Ctrl+P`), and background workspace search (`Ctrl+Shift+F`).
- **Restrained Native UI**: GPU-accelerated canvas (`eframe`/`egui` over `glow`), custom vector stroke icons, hairline 1px dividers, virtualized line rendering, and three curated themes (`Graphite`, `Alabaster`, `Nordic`).

## Architecture

- `src/engine/` — Pure Rust headless text engine (`rope`, `document`, `syntax`, `search`, `workspace`, `session`)
- `src/ui/` — Virtualized editor canvas, recursive split tree, sidebar explorer/search, command overlays, vector icons, and themes
- `src/platform.rs` — Cross-platform config paths, clipboard integration, and non-blocking OS file dialogs

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+P` | Quick Open (open buffers + workspace files; `Ctrl+Enter` opens in split) |
| `Ctrl+Shift+P` | Command Palette |
| `Ctrl+N` / `Ctrl+Alt+N` | New Buffer / New Persistent Scratchpad |
| `Ctrl+O` / `Ctrl+Shift+O` | Open File / Open Folder |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+Alt+S` | Save All Modified Files |
| `Ctrl+W` / `Ctrl+Shift+W` | Close Tab / Close Split Pane |
| `Ctrl+\` / `Ctrl+Shift+\` | Split Right / Split Down |
| `Ctrl+1..4` | Focus Split Pane 1–4 |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / Previous Tab |
| `Ctrl+B` | Toggle Sidebar |
| `Ctrl+F` / `Ctrl+H` | Find / Find & Replace |
| `Ctrl+Shift+F` | Search Across Workspace |
| `Ctrl+G` | Go to Line (`line` or `line:col`) |
| `Ctrl+/` | Toggle Line Comment |
| `Alt+Up` / `Alt+Down` | Move Line(s) Up / Down |
| `Ctrl+D` / `Ctrl+Shift+K` | Duplicate Line or Selection / Delete Line(s) |
| `Alt+Z` | Toggle Word Wrap |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Zoom In / Out / Reset |

## Building from Source

### Linux

Install Wayland/X11/OpenGL development headers, then build:

```bash
# Debian / Ubuntu
sudo apt-get install libxkbcommon-dev libwayland-dev libx11-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libgl1-mesa-dev

cargo build --release
./target/release/slate
```

### Windows

Requires Rust (MSVC toolchain):

```powershell
cargo build --release
.\target\release\slate.exe
```

## License

MIT
