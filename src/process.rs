// src/process.rs
use anyhow::{anyhow, Result};
use crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste,
        EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers, MouseEventKind,
    },
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use std::{
    fs::{self, OpenOptions},
    hash::{Hash, Hasher},
    io::{stdout, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncBufReadExt, process::Command};

#[cfg(unix)]
use nix::sys::resource::{getrusage, UsageWho};

// ==========================================
// 1. PROCESS EXECUTION & RESOURCE TRACKING
// ==========================================

#[derive(Debug, Clone)]
pub struct ProcessResult {
    pub success: bool,
    pub output: String,
}

fn shell_invocation(cmd_str: &str) -> (String, [&str; 2]) {
    if cfg!(target_os = "windows") {
        ("cmd".to_string(), ["/C", cmd_str])
    } else {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        (shell, ["-c", cmd_str])
    }
}

pub async fn run_bash_cmd(cmd_str: &str) -> Result<ProcessResult> {
    let (shell, args) = shell_invocation(cmd_str);

    let output = Command::new(&shell)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?
        .wait_with_output()
        .await?;

    let success = output.status.success();

    #[cfg(unix)]
    let max_rss_kb = getrusage(UsageWho::RUSAGE_CHILDREN)
        .map(|u| u.max_rss())
        .unwrap_or(0);
    #[cfg(not(unix))]
    let max_rss_kb: i64 = 0;

    let stdout_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr_str = String::from_utf8_lossy(&output.stderr).trim().to_string();

    let mut text = match (stdout_str.is_empty(), stderr_str.is_empty()) {
        (false, false) => format!("{}\n{}", stdout_str, stderr_str),
        (false, true) => stdout_str,
        (true, false) => stderr_str,
        (true, true) => String::new(),
    };

    if max_rss_kb > 0 {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("[Kernel Stats: Peak RAM {} KB]", max_rss_kb));
    }

    Ok(ProcessResult {
        success,
        output: text,
    })
}

/// Suspend the TUI: leave alt screen, disable raw mode, mouse and bracketed paste.
fn suspend_terminal() -> Result<()> {
    stdout().execute(DisableBracketedPaste)?;
    stdout().execute(DisableMouseCapture)?;
    stdout().execute(LeaveAlternateScreen)?;
    disable_raw_mode()?;
    Ok(())
}

/// Resume the TUI: re-enable raw mode and re-enter alt screen.
fn resume_terminal() -> Result<()> {
    enable_raw_mode()?;
    if let Err(e) = stdout().execute(EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(e.into());
    }
    if let Err(e) = stdout().execute(EnableMouseCapture) {
        let _ = stdout().execute(LeaveAlternateScreen);
        let _ = disable_raw_mode();
        return Err(e.into());
    }
    if let Err(e) = stdout().execute(EnableBracketedPaste) {
        let _ = stdout().execute(DisableMouseCapture);
        let _ = stdout().execute(LeaveAlternateScreen);
        let _ = disable_raw_mode();
        return Err(e.into());
    }
    Ok(())
}

pub async fn run_interactive_cmd(cmd_str: &str) -> Result<()> {
    // IMPORTANT: do NOT create a TerminalGuard here.
    // A local guard's Drop would call suspend() after we restore,
    // tearing down the terminal that main()'s guard still believes is active.
    // That was the root cause of "CLI went invincible after acel".
    suspend_terminal()?;

    let (shell, args) = shell_invocation(cmd_str);

    let wait_res = async {
        let mut child = Command::new(&shell)
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;

        child.wait().await.map_err(anyhow::Error::from)
    }
    .await;

    let status = match wait_res {
        Ok(s) => s,
        Err(e) => {
            let _ = resume_terminal();
            return Err(e);
        }
    };

    println!(
        "\n\x1b[32m[Process completed with exit status: {}]\x1b[0m",
        status
    );
    println!("\x1b[33mPress ENTER to return to ELIDE...\x1b[0m");

    let mut pause_buf = String::new();
    let mut stdin = tokio::io::BufReader::new(tokio::io::stdin());
    let _ = stdin.read_line(&mut pause_buf).await;

    resume_terminal()?;

    if !status.success() {
        return Err(anyhow!(
            "Interactive command failed with exit status: {}",
            status
        ));
    }

    Ok(())
}

// ==========================================
// 2. TERMINAL MANAGEMENT & INPUT EVENTS
// ==========================================

#[derive(Debug, Clone)]
pub enum InputEvent {
    Key(KeyEvent),
    Paste(String),
    Resize,
    ScrollUp,
    ScrollDown,
    Tick,
}

pub struct TerminalGuard {
    suspended: bool,
}

impl TerminalGuard {
    pub fn init() -> Result<Self> {
        let mut guard = Self { suspended: true };
        guard.resume()?;
        Ok(guard)
    }

    pub fn suspend(&mut self) -> Result<()> {
        if self.suspended {
            return Ok(());
        }
        suspend_terminal()?;
        self.suspended = true;
        Ok(())
    }

    pub fn resume(&mut self) -> Result<()> {
        if !self.suspended {
            return Ok(());
        }
        resume_terminal()?;
        self.suspended = false;
        Ok(())
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = self.suspend();
    }
}

pub fn poll_event(timeout: Duration) -> Result<InputEvent> {
    if !event::poll(timeout)? {
        return Ok(InputEvent::Tick);
    }

    match event::read()? {
        Event::Key(key) => Ok(InputEvent::Key(key)),
        Event::Paste(s) => Ok(InputEvent::Paste(s)),
        Event::Resize(_, _) => Ok(InputEvent::Resize),
        Event::Mouse(mouse) => match mouse.kind {
            MouseEventKind::ScrollUp => Ok(InputEvent::ScrollUp),
            MouseEventKind::ScrollDown => Ok(InputEvent::ScrollDown),
            _ => Ok(InputEvent::Tick),
        },
        _ => Ok(InputEvent::Tick),
    }
}

pub fn is_alt_t(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::ALT) && key.code == KeyCode::Char('t')
}

pub fn is_esc(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc
}

// ==========================================
// 3. DISK RECOVERY CACHE
// ==========================================

/// Platform-appropriate user cache directory (base, before the
/// `elide/recovery` suffix).
///
/// - Linux:   `$XDG_CACHE_HOME` or `~/.cache`
/// - macOS:   `~/Library/Caches`
/// - Windows: `%LOCALAPPDATA%`
/// - Fallback: system temp dir (rare — only if no HOME/USERPROFILE)
fn user_cache_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if cfg!(target_os = "macos") {
            return home.join("Library").join("Caches");
        }
        return home.join(".cache");
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local);
    }
    std::env::temp_dir()
}

#[derive(Debug, Clone)]
pub struct RecoveryCache {
    pub cache_dir: PathBuf,
}

impl RecoveryCache {
    pub fn new() -> Self {
        // Was: std::env::temp_dir().join("elide_recovery")
        //
        // Why the change:
        //  1. /tmp gets wiped on reboot on most Linux distros, which broke
        //     crash recovery across a power cycle. ~/.cache/... survives.
        //  2. /tmp/elide_recovery/ was created with the default umask
        //     (typically 0755), so on a shared machine other users could
        //     read your unsaved snapshots. We chmod to 0700 below.
        let cache_dir = user_cache_dir().join("elide").join("recovery");
        let _ = fs::create_dir_all(&cache_dir);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&cache_dir, fs::Permissions::from_mode(0o700));
        }

        Self { cache_dir }
    }

    fn normalize_key(file_path: &str) -> String {
        fs::canonicalize(file_path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| file_path.to_string())
    }

    pub fn cache_path_for(&self, file_path: &str) -> PathBuf {
        let key = Self::normalize_key(file_path);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        self.cache_dir
            .join(format!("elide_{:016x}.buf", hasher.finish()))
    }

    pub fn write_recovery_cache(&self, file_path: &str, lines: &[String]) -> Result<PathBuf> {
        let _ = fs::create_dir_all(&self.cache_dir);
        let target = self.cache_path_for(file_path);
        let mut content = lines.join("\n");
        content.push('\n');
        fs::write(&target, content)?;

        // On unix, tighten the file permission too (paranoia — 0644 would
        // be readable by other users on the same machine).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o600));
        }

        Ok(target)
    }

    pub fn load_recovery_cache(&self, file_path: &str) -> Option<Vec<String>> {
        let target = self.cache_path_for(file_path);
        if !Path::new(&target).exists() {
            return None;
        }
        let raw = fs::read_to_string(&target).ok()?;
        let normalized = raw.strip_suffix('\n').unwrap_or(&raw);
        let lines: Vec<String> = if normalized.is_empty() {
            vec![String::new()]
        } else {
            normalized.split('\n').map(|s| s.to_string()).collect()
        };
        Some(lines)
    }

    pub fn clear_recovery_cache(&self, file_path: &str) {
        let target = self.cache_path_for(file_path);
        let _ = fs::remove_file(target);
    }
}

impl Default for RecoveryCache {
    fn default() -> Self {
        Self::new()
    }
}

// ==========================================
// 4. SESSION LOGGING
// ==========================================

#[derive(Debug, Clone)]
pub struct KernelTracer {
    pub active: bool,
}

impl KernelTracer {
    pub fn init() -> Self {
        let _ = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open("elide_debug.log");

        let tracer = Self { active: true };
        tracer.log_event("ELIDE session log initialized.");
        tracer
    }

    pub fn log_event(&self, event: &str) {
        if self.active {
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open("elide_debug.log")
            {
                let _ = writeln!(file, "[DEBUG] {}", event);
            }
        }
    }
}

// ==========================================
// UNIT TESTS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_helpers() {
        let alt_t_event = KeyEvent::new(KeyCode::Char('t'), KeyModifiers::ALT);
        assert!(is_alt_t(&alt_t_event));

        let esc_event = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        assert!(is_esc(&esc_event));
    }

    #[test]
    fn test_recovery_cache_lifecycle() {
        // NOTE: `cache` doesn't need to be `mut` — all RecoveryCache
        // methods take `&self`. This was the "unused mut" warning.
        let cache = RecoveryCache::new();
        let test_path = std::env::temp_dir()
            .join("elide_test_target.rs")
            .to_string_lossy()
            .to_string();
        cache.clear_recovery_cache(&test_path);

        let lines = vec![
            "fn main() {".to_string(),
            "    println!(\"hi\");".to_string(),
            "}".to_string(),
        ];
        cache.write_recovery_cache(&test_path, &lines).unwrap();

        let loaded = cache.load_recovery_cache(&test_path).unwrap();
        assert_eq!(loaded, lines);

        cache.clear_recovery_cache(&test_path);
        assert!(cache.load_recovery_cache(&test_path).is_none());
    }

    #[test]
    fn test_kernel_tracer() {
        let tracer = KernelTracer::init();
        assert!(tracer.active);
        tracer.log_event("Unit test log event");
    }
}