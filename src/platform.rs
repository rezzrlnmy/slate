use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Debug, Clone)]
pub enum DialogKind {
    OpenFile,
    SaveFile { default_name: String },
    OpenFolder,
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("slate");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("slate");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config").join("slate");
        }
    }
    PathBuf::from(".slate")
}

pub fn session_file_path() -> PathBuf {
    config_dir().join("session.json")
}

pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
    fallback: String,
}

impl Default for Clipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard {
    pub fn new() -> Self {
        Self {
            inner: arboard::Clipboard::new().ok(),
            fallback: String::new(),
        }
    }

    pub fn get_text(&mut self) -> String {
        if let Some(cb) = &mut self.inner {
            if let Ok(text) = cb.get_text() {
                self.fallback = text.clone();
                return text;
            }
        }
        self.fallback.clone()
    }

    pub fn set_text(&mut self, text: &str) {
        self.fallback = text.to_string();
        if let Some(cb) = &mut self.inner {
            let _ = cb.set_text(text.to_string());
        }
    }
}

pub fn open_native_file_dialog(
    start_dir: Option<PathBuf>,
    kind: DialogKind,
) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = run_dialog(start_dir.as_deref(), kind);
        let _ = tx.send(result);
    });
    rx
}

#[cfg(target_os = "linux")]
fn run_dialog(start_dir: Option<&std::path::Path>, kind: DialogKind) -> Option<PathBuf> {
    if let Some(path) = run_zenity(start_dir, &kind) {
        return Some(path);
    }
    run_kdialog(start_dir, &kind)
}

#[cfg(target_os = "linux")]
fn run_zenity(start_dir: Option<&std::path::Path>, kind: &DialogKind) -> Option<PathBuf> {
    let mut cmd = Command::new("zenity");
    cmd.arg("--file-selection");
    match kind {
        DialogKind::OpenFile => {
            cmd.arg("--title=Open File");
        }
        DialogKind::SaveFile { default_name } => {
            cmd.arg("--save").arg("--confirm-overwrite").arg("--title=Save File");
            if let Some(dir) = start_dir {
                cmd.arg(format!("--filename={}/{}", dir.display(), default_name));
            } else {
                cmd.arg(format!("--filename={}", default_name));
            }
        }
        DialogKind::OpenFolder => {
            cmd.arg("--directory").arg("--title=Open Folder");
        }
    }
    if !matches!(kind, DialogKind::SaveFile { .. }) {
        if let Some(dir) = start_dir {
            cmd.arg(format!("--filename={}/", dir.display()));
        }
    }

    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

#[cfg(target_os = "linux")]
fn run_kdialog(start_dir: Option<&std::path::Path>, kind: &DialogKind) -> Option<PathBuf> {
    let mut cmd = Command::new("kdialog");
    let start = start_dir
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".to_string());
    match kind {
        DialogKind::OpenFile => {
            cmd.arg("--getopenfilename").arg(start);
        }
        DialogKind::SaveFile { default_name } => {
            let target = start_dir
                .map(|p| p.join(default_name).display().to_string())
                .unwrap_or_else(|| default_name.clone());
            cmd.arg("--getsavefilename").arg(target);
        }
        DialogKind::OpenFolder => {
            cmd.arg("--getexistingdirectory").arg(start);
        }
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

#[cfg(windows)]
fn run_dialog(start_dir: Option<&std::path::Path>, kind: DialogKind) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let ps_escape = |s: &str| s.replace('\'', "''");
    let init_dir = start_dir
        .map(|p| ps_escape(&p.display().to_string()))
        .unwrap_or_default();

    let script = match kind {
        DialogKind::OpenFile => format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             if ('{init_dir}' -ne '') {{ $d.InitialDirectory = '{init_dir}' }}; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        ),
        DialogKind::SaveFile { default_name } => {
            let def = ps_escape(&default_name);
            format!(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 $d = New-Object System.Windows.Forms.SaveFileDialog; \
                 $d.FileName = '{def}'; \
                 if ('{init_dir}' -ne '') {{ $d.InitialDirectory = '{init_dir}' }}; \
                 if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
            )
        }
        DialogKind::OpenFolder => format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             if ('{init_dir}' -ne '') {{ $d.SelectedPath = '{init_dir}' }}; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}"
        ),
    };

    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn run_dialog(_start_dir: Option<&std::path::Path>, _kind: DialogKind) -> Option<PathBuf> {
    None
}
