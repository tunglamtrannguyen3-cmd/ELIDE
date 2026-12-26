// src/main.rs
#![warn(clippy::all, clippy::perf)]

mod editor;
mod palette;
mod lsp;
mod process;
mod colors;
mod filetree;
mod screen;

use anyhow::Result;
use colors::{palette_for, Theme, ThemePalette};
use crossterm::{
    event::{KeyCode, KeyModifiers},
    style::Color,
    terminal,
};
use editor::{Editor, SystemClipboard};
use filetree::FileTree;
use lsp::{Diagnostic, LspClient};
use palette::Palette;
use process::{InputEvent, KernelTracer, TerminalGuard};
use std::{
    collections::HashMap,
    io::{stdout, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::mpsc;
use unicode_width::UnicodeWidthStr;

// ==========================================
// SYNTAX HIGHLIGHTING
// ==========================================

fn is_keyword(w: &str) -> bool {
    matches!(w,
        "fn" | "let" | "mut" | "pub" | "struct" | "enum" | "impl" | "trait" |
        "use" | "mod" | "if" | "else" | "for" | "while" | "loop" | "match" |
        "return" | "async" | "await" | "move" | "const" | "static" | "unsafe" |
        "extern" | "crate" | "self" | "super" | "Self" | "where" | "as" | "in" |
        "procedure" | "function" | "is" | "begin" | "end" | "then" | "elsif" |
        "case" | "when" | "declare" | "package" | "with" | "type" |
        "def" | "class" | "import" | "from" | "pass" | "elif" | "lambda" |
        "func" | "var" | "go" | "defer" | "chan" | "select" | "range" |
        "true" | "false" | "nil" | "null" | "None" | "Some" | "Ok" | "Err"
    )
}

fn flush_word(buf: &mut String, spans: &mut Vec<(String, Color)>, p: &ThemePalette) {
    let word = std::mem::take(buf);
    if word.is_empty() {
        return;
    }
    let color = if is_keyword(&word) {
        p.keyword
    } else if word.chars().all(|c| c.is_ascii_digit()) {
        p.number
    } else if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        p.type_color
    } else {
        p.text
    };
    spans.push((word, color));
}

fn highlight_line(line: &str, p: &ThemePalette) -> Vec<(String, Color)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return vec![(String::new(), p.text)];
    }

    if trimmed.starts_with("//")
        || trimmed.starts_with("--")
        || trimmed.starts_with("#")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
    {
        return vec![(line.to_string(), p.comment)];
    }

    let indent_len = line.len() - trimmed.len();
    let indent = &line[..indent_len];

    let mut spans = Vec::new();
    if !indent.is_empty() {
        spans.push((indent.to_string(), p.text));
    }

    let mut buf = String::new();
    let mut in_string: Option<char> = None;

    for c in trimmed.chars() {
        if let Some(q) = in_string {
            buf.push(c);
            if c == q {
                spans.push((std::mem::take(&mut buf), p.string));
                in_string = None;
            }
            continue;
        }

        match c {
            '"' | '\'' => {
                flush_word(&mut buf, &mut spans, p);
                buf.push(c);
                in_string = Some(c);
            }
            ' ' | '\t' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | ':' | '<'
            | '>' | '=' | '+' | '-' | '*' | '/' | '&' | '|' | '!' | '.' => {
                flush_word(&mut buf, &mut spans, p);
                spans.push((c.to_string(), p.punctuation));
            }
            _ => buf.push(c),
        }
    }
    if !buf.is_empty() {
        flush_word(&mut buf, &mut spans, p);
    }

    if spans.is_empty() {
        spans.push((String::new(), p.text));
    }
    spans
}

fn file_icon_color(name: &str, is_dir: bool, p: &ThemePalette) -> Color {
    if is_dir {
        return p.folder_icon;
    }
    let lower = name.to_lowercase();
    if lower.ends_with(".rs") {
        p.rust_file
    } else if lower.ends_with(".toml")
        || lower.ends_with(".json")
        || lower.ends_with(".yaml")
        || lower.ends_with(".yml")
        || lower.ends_with(".ini")
        || lower.ends_with(".cfg")
    {
        p.config_file
    } else if lower.ends_with(".sh") || lower.ends_with(".exe") {
        p.executable
    } else {
        p.text
    }
}

// ==========================================
// FILE FINDER HELPERS
// ==========================================

fn collect_workspace_files(root: &Path, max: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();

    fn visit(dir: &Path, files: &mut Vec<PathBuf>, max: usize) {
        if files.len() >= max {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if files.len() >= max {
                return;
            }
            let p = entry.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.')
                || name == "target"
                || name == "node_modules"
                || name == "build"
                || name == "dist"
                || name.ends_with(".log")
                || name.ends_with('~')
            {
                continue;
            }
            if p.is_dir() {
                visit(&p, files, max);
            } else if p.is_file() {
                files.push(p);
            }
        }
    }

    visit(root, &mut files, max);
    files
}

fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let q = query.to_lowercase();
    let t = text.to_lowercase();

    let basename = t.rsplit('/').next().unwrap_or(&t);
    if basename.contains(&q) {
        return Some(1000);
    }
    if t.contains(&q) {
        return Some(500);
    }

    let qc: Vec<char> = q.chars().collect();
    let mut qi = 0;
    for c in t.chars() {
        if qi < qc.len() && c == qc[qi] {
            qi += 1;
        }
    }
    if qi == qc.len() {
        Some(100)
    } else {
        None
    }
}

// ==========================================
// STATE
// ==========================================

#[derive(Clone, Debug)]
struct BufferState {
    lines: Vec<String>,
    dirty: bool,
    line_ending: String,
    trailing_newline: bool,
}

struct AppState {
    editor: Editor,
    palette: Palette,
    lsp_client: LspClient,
    current_diagnostics: HashMap<String, Vec<Diagnostic>>,
    command_history: Vec<(String, bool)>,
    terminal_scroll: usize,
    clipboard: String,
    system_clipboard: SystemClipboard,
    doc_version: u32,
    buffer_cache: HashMap<String, BufferState>,
    should_exit: bool,
    show_lsp_pane: bool,
    file_tree: FileTree,
    current_theme: Theme,
    recovery: process::RecoveryCache,
    show_file_finder: bool,
    file_finder_query: String,
    file_finder_selected: usize,
    file_finder_candidates: Vec<PathBuf>,
    show_help: bool,
    help_command: Option<String>,
    help_scroll: usize,
}

impl AppState {
    fn new() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
        Self {
            editor: Editor::new(),
            palette: Palette::new(),
            lsp_client: LspClient::new(),
            current_diagnostics: HashMap::new(),
            command_history: Vec::new(),
            terminal_scroll: 0,
            clipboard: String::new(),
            system_clipboard: SystemClipboard::new(),
            doc_version: 1,
            buffer_cache: HashMap::new(),
            should_exit: false,
            show_lsp_pane: false,
            file_tree: FileTree::new(cwd),
            current_theme: Theme::default(),
            recovery: process::RecoveryCache::new(),
            show_file_finder: false,
            file_finder_query: String::new(),
            file_finder_selected: 0,
            file_finder_candidates: Vec::new(),
            show_help: false,
            help_command: None,
            help_scroll: 0,
        }
    }

    fn push_output(&mut self, msg: String, ok: bool) {
        self.command_history.push((msg, ok));
        self.terminal_scroll = 0;
    }

    fn normalize_path(p: &str) -> String {
        std::fs::canonicalize(p)
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_else(|_| p.to_string())
    }

    fn get_filtered_files(&self) -> Vec<&PathBuf> {
        if self.file_finder_query.is_empty() {
            let mut all: Vec<&PathBuf> = self.file_finder_candidates.iter().collect();
            all.sort();
            return all;
        }
        let mut scored: Vec<(i32, &PathBuf)> = self
            .file_finder_candidates
            .iter()
            .filter_map(|p| {
                let display = p
                    .strip_prefix(&self.file_tree.root)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_string();
                fuzzy_score(&self.file_finder_query, &display).map(|s| (s, p))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        scored.into_iter().map(|(_, p)| p).collect()
    }

    fn cache_current_buffer(&mut self) {
        if let Some(ref f) = self.editor.filename {
            let key = Self::normalize_path(f);
            self.buffer_cache.insert(
                key,
                BufferState {
                    lines: self.editor.lines.clone(),
                    dirty: self.editor.is_dirty,
                    line_ending: self.editor.line_ending.clone(),
                    trailing_newline: self.editor.trailing_newline,
                },
            );
        }
    }

    fn leave_current_buffer(&mut self) {
        let Some(f) = self.editor.filename.clone() else {
            return;
        };
        let key = Self::normalize_path(&f);

        if self.editor.is_dirty {
            let mut content = self.editor.lines.join(&self.editor.line_ending);
            if self.editor.trailing_newline {
                content.push_str(&self.editor.line_ending);
            }
            match std::fs::write(&key, content) {
                Ok(_) => {
                    self.editor.is_dirty = false;
                    self.recovery.clear_recovery_cache(&key);
                    self.command_history
                        .push((format!("auto-saved: {}", key), true));
                }
                Err(e) => {
                    self.command_history
                        .push((format!("auto-save failed: {}: {}", key, e), false));
                }
            }
        }

        self.buffer_cache.insert(
            key,
            BufferState {
                lines: self.editor.lines.clone(),
                dirty: self.editor.is_dirty,
                line_ending: self.editor.line_ending.clone(),
                trailing_newline: self.editor.trailing_newline,
            },
        );
    }

    fn sync_editor_after_change(&mut self) {
        if let Some(ref f) = self.editor.filename {
            self.doc_version += 1;
            let text = self.editor.lines.join("\n");
            let _ = self.lsp_client.notify_change(f, self.doc_version, &text);
            if self.editor.is_dirty {
                let _ = self.recovery.write_recovery_cache(f, &self.editor.lines);
            }
        }
    }

    /// Auto-start the appropriate LSP when a file is opened whose language
    /// has no LSP running. Guarantees at most one LSP process runs at a
    /// time:
    ///   - Same language already running → no-op
    ///   - Different language running → push a hint, don't disrupt
    ///   - No LSP running + known default → start
    /// Manual `lsp <cmd>` always works as an explicit override — it shuts
    /// down the current LSP (via init_workspace's built-in teardown) and
    /// starts the new one.
    async fn auto_lsp_if_needed(
        &mut self,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) {
        let Some(filename) = self.editor.filename.clone() else {
            return;
        };
        let file_lang = lsp::get_language_id(&filename);

        // Only auto-start for the primary coding languages. Auto-starting
        // marksman for a README or texlab for a .tex would be surprising.
        if !matches!(
            file_lang,
            "rust" | "c" | "cpp" | "python" | "go" | "javascript" | "typescript"
        ) {
            return;
        }

        // LSP already running for this language — nothing to do.
        if self.lsp_client.language_id == file_lang {
            return;
        }

        // No known default LSP for this language — user must run `lsp <cmd>`
        // manually (e.g. for a language not in default_lsp_for's table).
        let Some(cmd) = lsp::default_lsp_for(file_lang) else {
            return;
        };

        // A DIFFERENT LSP is running. Don't disrupt it — the user might
        // still be working with it. Push a hint so they can run `lsp <cmd>`
        // to explicitly switch (which shuts down the current LSP first).
        if self.lsp_client.language_id != "plaintext" {
            self.push_output(
                format!(
                    "💡 '{}' needs LSP '{}' (running: {}). Run 'lsp {}' to switch.",
                    filename, cmd, self.lsp_client.language_id, cmd
                ),
                true,
            );
            return;
        }

        // No LSP running — auto-start the default one for this language.
        let curr = self.file_tree.root.to_string_lossy().to_string();
        match self
            .lsp_client
            .init_workspace(cmd, file_lang, &curr, diag_tx.clone())
            .await
        {
            Ok(_) => {
                self.show_lsp_pane = true;
                // Sync the buffer so the LSP sees the editor content, not
                // the disk version the workspace walker opened.
                if let Some(ref f) = self.editor.filename {
                    self.doc_version += 1;
                    let text = self.editor.lines.join("\n");
                    let _ = self.lsp_client.notify_change(f, self.doc_version, &text);
                }
                self.push_output(format!("🔗 LSP auto-started: {}", cmd), true);
            }
            Err(e) => {
                self.push_output(format!("LSP auto-start ({}): {}", cmd, e), false);
            }
        }
    }

    async fn open_buffered_file(
        &mut self,
        path_str: &str,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) -> Result<()> {
        let canonical = Self::normalize_path(path_str);

        let same_as_current = match self.editor.filename.as_deref() {
            Some(f) => Self::normalize_path(f) == canonical,
            None => false,
        };
        if !same_as_current {
            self.leave_current_buffer();
        }

        if let Some(buf) = self.buffer_cache.get(&canonical).cloned() {
            self.editor.lines = buf.lines;
            self.editor.filename = Some(canonical.clone());
            self.editor.cursor = editor::Cursor { row: 0, col: 0 };
            self.editor.is_dirty = buf.dirty;
            self.editor.line_ending = buf.line_ending;
            self.editor.trailing_newline = buf.trailing_newline;

            let text = self.editor.lines.join("\n");
            self.doc_version += 1;
            let _ = self.lsp_client.open_file(&canonical, &text);
            let _ = self.lsp_client.notify_change(&canonical, self.doc_version, &text);
        } else if let Some(lines) = self.recovery.load_recovery_cache(&canonical) {
            let (ending, trailing) = if let Ok(raw) = std::fs::read_to_string(&canonical) {
                let e = if raw.contains("\r\n") { "\r\n".to_string() } else { "\n".to_string() };
                let t = raw.ends_with('\n');
                (e, t)
            } else {
                ("\n".to_string(), true)
            };

            self.editor.lines = lines;
            self.editor.filename = Some(canonical.clone());
            self.editor.cursor = editor::Cursor { row: 0, col: 0 };
            self.editor.is_dirty = true;
            self.editor.line_ending = ending;
            self.editor.trailing_newline = trailing;

            self.buffer_cache.insert(
                canonical.clone(),
                BufferState {
                    lines: self.editor.lines.clone(),
                    dirty: true,
                    line_ending: self.editor.line_ending.clone(),
                    trailing_newline: self.editor.trailing_newline,
                },
            );

            self.command_history
                .push((format!("♻ Recovered: {}", canonical), true));

            let text = self.editor.lines.join("\n");
            self.doc_version += 1;
            let _ = self.lsp_client.open_file(&canonical, &text);
        } else {
            self.editor.open(&canonical)?;
            let buf = BufferState {
                lines: self.editor.lines.clone(),
                dirty: self.editor.is_dirty,
                line_ending: self.editor.line_ending.clone(),
                trailing_newline: self.editor.trailing_newline,
            };
            self.buffer_cache.insert(canonical.clone(), buf);
            self.editor.filename = Some(canonical.clone());

            let text = self.editor.lines.join("\n");
            self.doc_version += 1;
            let _ = self.lsp_client.open_file(&canonical, &text);
            let _ = self.lsp_client.notify_change(&canonical, self.doc_version, &text);
        }

        self.auto_lsp_if_needed(diag_tx).await;
        Ok(())
    }

    async fn new_buffered_file(
        &mut self,
        path_str: &str,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) -> Result<()> {
        let canonical = Self::normalize_path(path_str);
        if std::path::Path::new(&canonical).exists() {
            return self.open_buffered_file(&canonical, diag_tx).await;
        }

        self.leave_current_buffer();

        if let Some(lines) = self.recovery.load_recovery_cache(&canonical) {
            self.editor.filename = Some(canonical.clone());
            self.editor.lines = lines;
            self.editor.cursor = editor::Cursor { row: 0, col: 0 };
            self.editor.is_dirty = true;
            self.editor.line_ending = "\n".to_string();
            self.editor.trailing_newline = true;

            self.buffer_cache.insert(
                canonical.clone(),
                BufferState {
                    lines: self.editor.lines.clone(),
                    dirty: true,
                    line_ending: "\n".to_string(),
                    trailing_newline: true,
                },
            );
            self.command_history
                .push((format!("♻ Recovered new: {}", canonical), true));

            let text = self.editor.lines.join("\n");
            self.doc_version += 1;
            let _ = self.lsp_client.open_file(&canonical, &text);
        } else {
            self.editor.filename = Some(canonical.clone());
            self.editor.lines = vec![String::new()];
            self.editor.cursor = editor::Cursor { row: 0, col: 0 };
            self.editor.is_dirty = true;
            self.editor.line_ending = "\n".to_string();
            self.editor.trailing_newline = true;
            self.buffer_cache.insert(
                canonical.clone(),
                BufferState {
                    lines: self.editor.lines.clone(),
                    dirty: true,
                    line_ending: "\n".to_string(),
                    trailing_newline: true,
                },
            );
            self.doc_version += 1;
            let _ = self.lsp_client.open_file(&canonical, "");
        }

        self.auto_lsp_if_needed(diag_tx).await;
        Ok(())
    }

    fn save_all_buffers(&mut self) -> Result<String, String> {
        self.cache_current_buffer();
        if self.buffer_cache.is_empty() {
            return self.editor.save().map_err(|e| e.to_string());
        }
        let mut saved = 0;
        for (path, buf) in &self.buffer_cache {
            if !buf.dirty {
                continue;
            }
            let mut content = buf.lines.join(&buf.line_ending);
            if buf.trailing_newline {
                content.push_str(&buf.line_ending);
            }
            std::fs::write(path, content).map_err(|e| format!("save {}: {}", path, e))?;
            self.recovery.clear_recovery_cache(path);
            saved += 1;
        }
        for buf in self.buffer_cache.values_mut() {
            buf.dirty = false;
        }
        self.editor.is_dirty = false;
        Ok(format!("Saved {} buffer(s).", saved))
    }

    fn handle_paste_input(&mut self, text: &str) {
        if self.show_file_finder {
            let line = text.lines().next().unwrap_or("");
            self.file_finder_query.push_str(line);
            self.file_finder_selected = 0;
            return;
        }
        let text = text.replace("\r\n", "\n");
        if self.palette.is_active {
            self.palette.input_buffer.push_str(&text);
        } else if self.editor.filename.is_some() {
            for c in text.chars() {
                if c == '\n' {
                    self.editor.insert_newline();
                } else {
                    self.editor.insert_char(c);
                }
            }
            self.sync_editor_after_change();
        }
    }

    async fn handle_key_input(
        &mut self,
        key: crossterm::event::KeyEvent,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) -> bool {
        let is_alt = |c: char| {
            key.modifiers.contains(KeyModifiers::ALT) && key.code == KeyCode::Char(c)
        };

        // ── Help modal — checked FIRST so no other shortcut fires while open ──
        if self.show_help {
            match key.code {
                KeyCode::Esc => {
                    self.show_help = false;
                    self.help_scroll = 0;
                    self.help_command = None;
                }
                KeyCode::PageUp => {
                    self.help_scroll = self.help_scroll.saturating_sub(5);
                }
                KeyCode::PageDown => {
                    self.help_scroll = self.help_scroll.saturating_add(5);
                }
                _ => {}
            }
            return !self.should_exit;
        }

        // ── Ctrl shortcuts ────────────────────────────────────────
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('p') => {
                    if self.show_file_finder {
                        self.show_file_finder = false;
                    } else {
                        self.file_finder_candidates =
                            collect_workspace_files(&self.file_tree.root, 5000);
                        self.file_finder_query.clear();
                        self.file_finder_selected = 0;
                        self.show_file_finder = true;
                    }
                    return !self.should_exit;
                }
                KeyCode::Char('s') if !self.show_file_finder => {
                    if self.editor.filename.is_some() {
                        match self.editor.save() {
                            Ok(msg) => {
                                if let Some(ref f) = self.editor.filename {
                                    let k = Self::normalize_path(f);
                                    self.recovery.clear_recovery_cache(&k);
                                }
                                self.cache_current_buffer();
                                self.command_history.push((msg, true));
                            }
                            Err(e) => {
                                self.command_history
                                    .push((format!("Save Error: {}", e), false));
                            }
                        }
                    } else {
                        self.command_history.push((
                            "No file to save — use 'new <filename>' first.".into(),
                            false,
                        ));
                    }
                    return !self.should_exit;
                }
                KeyCode::Char('z') if !self.show_file_finder => {
                    self.editor.end_typing_group();
                    self.palette.reset_history_nav();
                    if self.editor.undo() {
                        self.sync_editor_after_change();
                    }
                    return !self.should_exit;
                }
                KeyCode::Char('y') if !self.show_file_finder => {
                    self.editor.end_typing_group();
                    self.palette.reset_history_nav();
                    if self.editor.redo() {
                        self.sync_editor_after_change();
                    }
                    return !self.should_exit;
                }
                _ => {}
            }
        }

        // ── File finder modal ─────────────────────────────────────
        if self.show_file_finder {
            let is_plain = key.modifiers == KeyModifiers::NONE
                || key.modifiers == KeyModifiers::SHIFT;
            match key.code {
                KeyCode::Esc => {
                    self.show_file_finder = false;
                }
                KeyCode::Enter => {
                    let chosen = self
                        .get_filtered_files()
                        .get(self.file_finder_selected)
                        .map(|p| p.to_path_buf());
                    self.show_file_finder = false;
                    if let Some(path) = chosen {
                        let s = path.to_string_lossy().to_string();
                        if let Err(e) = self.open_buffered_file(&s, diag_tx).await {
                            self.command_history.push((format!("open: {}", e), false));
                        }
                    }
                }
                KeyCode::Up if is_plain => {
                    self.file_finder_selected = self.file_finder_selected.saturating_sub(1);
                }
                KeyCode::Down if is_plain => {
                    let max = self.get_filtered_files().len();
                    if max > 0 && self.file_finder_selected + 1 < max {
                        self.file_finder_selected += 1;
                    }
                }
                KeyCode::Char(c) if is_plain => {
                    self.file_finder_query.push(c);
                    self.file_finder_selected = 0;
                }
                KeyCode::Backspace if is_plain => {
                    self.file_finder_query.pop();
                    self.file_finder_selected = 0;
                }
                _ => {}
            }
            return !self.should_exit;
        }

        // ── Alt hotkeys ───────────────────────────────────────────
        if is_alt('e') {
            self.file_tree.refresh();
            self.file_tree.is_visible = !self.file_tree.is_visible;
        } else if is_alt('l') {
            self.show_lsp_pane = !self.show_lsp_pane;
        } else if process::is_alt_t(&key) {
            self.palette.is_active = !self.palette.is_active;
            if self.palette.is_active {
                self.palette.reset_history_nav();
            }
        } else if process::is_esc(&key) {
            if self.file_tree.is_visible {
                self.file_tree.is_visible = false;
            } else if self.palette.is_active {
                self.palette.is_active = false;
            }
        } else if self.file_tree.is_visible {
            match key.code {
                KeyCode::Up => self.file_tree.move_selection(-1),
                KeyCode::Down => self.file_tree.move_selection(1),
                KeyCode::Enter => {
                    if let Some(path) = self.file_tree.toggle_selected() {
                        let p = path.to_string_lossy().to_string();
                        if let Err(e) = self.open_buffered_file(&p, diag_tx).await {
                            self.command_history.push((format!("open: {}", e), false));
                        }
                        self.file_tree.is_visible = false;
                    }
                }
                KeyCode::Backspace => {
                    if self.file_tree.go_up() {
                        self.command_history.push((
                            format!("📁 Up to {}", self.file_tree.root.display()),
                            true,
                        ));
                    } else {
                        self.command_history
                            .push(("Already at filesystem root.".into(), false));
                    }
                }
                _ => {}
            }
        } else if self.palette.is_active {
            self.handle_terminal_input(key, diag_tx).await;
        } else {
            self.handle_editor_input(key);
        }
        !self.should_exit
    }

    async fn handle_terminal_input(
        &mut self,
        key: crossterm::event::KeyEvent,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) {
        match key.code {
            KeyCode::Enter => {
                let raw = self.palette.input_buffer.trim().to_string();

                if !raw.is_empty() {
                    self.palette.push_history(raw.clone());
                }

                let action = self.palette.parse_command(self.editor.filename.as_deref());
                match action {
                    palette::PaletteAction::Quit => {
                        if let Some(ref f) = self.editor.filename {
                            if self.editor.is_dirty {
                                let _ = self.recovery.write_recovery_cache(f, &self.editor.lines);
                            }
                        }
                        self.cache_current_buffer();
                        self.should_exit = true;
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::Discard => {
                        self.cache_current_buffer();
                        for (path, buf) in &self.buffer_cache {
                            if buf.dirty {
                                self.recovery.clear_recovery_cache(path);
                            }
                        }
                        if let Some(ref f) = self.editor.filename {
                            if self.editor.is_dirty {
                                self.recovery.clear_recovery_cache(f);
                            }
                        }
                        self.should_exit = true;
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::Help(ref cmd) => {
                        self.show_help = true;
                        self.help_command = cmd.clone();
                        self.help_scroll = 0;
                        self.palette.is_active = false;
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::SaveAll => {
                        match self.save_all_buffers() {
                            Ok(m) => self.push_output(m, true),
                            Err(e) => self.push_output(e, false),
                        }
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::Tree => {
                        self.file_tree.refresh();
                        self.file_tree.is_visible = !self.file_tree.is_visible;
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::New(ref f) if !f.is_empty() => {
                        match self.new_buffered_file(f, diag_tx).await {
                            Ok(_) => self.push_output(format!("new: {}", f), true),
                            Err(e) => self.push_output(format!("new err: {}", e), false),
                        }
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::Code(ref f)
                    | palette::PaletteAction::Switch(ref f)
                        if !f.is_empty() =>
                    {
                        match self.open_buffered_file(f, diag_tx).await {
                            Ok(_) => self.push_output(format!("open: {}", f), true),
                            Err(e) => self.push_output(format!("open err: {}", e), false),
                        }
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::CopyTerm => {
                        let text: String = self
                            .command_history
                            .iter()
                            .map(|(m, _)| m.clone())
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.clipboard = text.clone();
                        let _ = self.system_clipboard.set_text(&text);
                        self.push_output("copied history".into(), true);
                        self.palette.input_buffer.clear();
                        return;
                    }
                    palette::PaletteAction::CopyLsp => {
                        let text: String = self
                            .current_diagnostics
                            .iter()
                            .flat_map(|(u, ds)| {
                                let f = u.rsplit('/').next().unwrap_or(u);
                                ds.iter().map(move |d| format!("{}:L{}: {}", f, d.line, d.message))
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.clipboard = text.clone();
                        let _ = self.system_clipboard.set_text(&text);
                        self.push_output("copied LSP".into(), true);
                        self.palette.input_buffer.clear();
                        return;
                    }
                    _ => {}
                }

                let lsp_cmd = match &action {
                    palette::PaletteAction::SetLsp(c) if !c.is_empty() => Some(c.clone()),
                    _ => None,
                };

                let (msg, ok) = self
                    .palette
                    .execute_action(
                        action,
                        &mut self.editor,
                        &mut self.clipboard,
                        &mut self.system_clipboard,
                    )
                    .await;

                self.current_theme = self.editor.current_theme;
                self.sync_editor_after_change();

                if ok && !self.editor.is_dirty {
                    if let Some(ref f) = self.editor.filename {
                        let k = Self::normalize_path(f);
                        self.recovery.clear_recovery_cache(&k);
                    }
                }

                if let Some(cmd) = lsp_cmd {
                    // Manual `lsp <cmd>` — user explicitly requested this
                    // LSP. init_workspace shuts down any running LSP first,
                    // so there's never more than one alive.
                    let curr = self.file_tree.root.to_string_lossy().to_string();
                    let lang = self
                        .editor
                        .filename
                        .as_deref()
                        .map(lsp::get_language_id)
                        .unwrap_or_else(|| {
                            lsp::detect_workspace_language(&curr).unwrap_or("plaintext")
                        });
                    match self
                        .lsp_client
                        .init_workspace(&cmd, lang, &curr, diag_tx.clone())
                        .await
                    {
                        Ok(_) => {
                            self.show_lsp_pane = true;
                            // Buffer sync so the LSP sees editor content, not
                            // the disk version the walker opened.
                            if let Some(ref f) = self.editor.filename {
                                self.doc_version += 1;
                                let text = self.editor.lines.join("\n");
                                let _ = self.lsp_client.notify_change(f, self.doc_version, &text);
                            }
                            self.push_output(format!("LSP: {}", cmd), true);
                        }
                        Err(e) => self.push_output(format!("LSP failed: {}", e), false),
                    }
                }

                self.push_output(msg, ok);
                self.palette.input_buffer.clear();
            }
            KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.palette.history_prev();
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.palette.history_next();
            }
            KeyCode::End => {
                self.palette.reset_history_nav();
                if let Some(last) = self.palette.history.last().cloned() {
                    self.palette.input_buffer = last;
                }
            }
            KeyCode::PageUp => {
                self.terminal_scroll = self.terminal_scroll.saturating_add(10);
            }
            KeyCode::PageDown => {
                self.terminal_scroll = self.terminal_scroll.saturating_sub(10);
            }
            KeyCode::Char(c) => {
                self.palette.reset_history_nav();
                self.palette.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                self.palette.reset_history_nav();
                self.palette.input_buffer.pop();
            }
            _ => {}
        }
    }

    fn handle_editor_input(&mut self, key: crossterm::event::KeyEvent) {
        let mut changed = false;
        match key.code {
            KeyCode::Char(c) if self.editor.filename.is_some() => {
                self.editor.insert_char(c);
                changed = true;
            }
            KeyCode::Tab if self.editor.filename.is_some() => {
                self.editor.insert_tab();
                changed = true;
            }
            KeyCode::Enter if self.editor.filename.is_some() => {
                self.editor.insert_newline();
                changed = true;
            }
            KeyCode::Backspace if self.editor.filename.is_some() => {
                self.editor.backspace();
                changed = true;
            }
            KeyCode::Delete if self.editor.filename.is_some() => {
                self.editor.delete_char();
                changed = true;
            }
            KeyCode::Left => self.editor.move_cursor(0, -1),
            KeyCode::Right => self.editor.move_cursor(0, 1),
            KeyCode::Up => self.editor.move_cursor(-1, 0),
            KeyCode::Down => self.editor.move_cursor(1, 0),
            _ => {}
        }
        if changed {
            self.sync_editor_after_change();
        }
    }
}

// ==========================================
// RENDER
// ==========================================

fn render<W: Write>(out: &mut W, state: &mut AppState, size: (u16, u16)) -> Result<()> {
    let p = palette_for(state.current_theme);

    let (w, h) = size;
    let banner_h = 1u16;
    let status_h = 1u16;
    let prompt_h = 1u16;

    let term_h: u16 = if state.palette.is_active {
        let preferred = std::cmp::min(20, h / 2).max(6);
        preferred.min(h.saturating_sub(4))
    } else {
        0
    };

    let main_y = banner_h;
    let main_h = h.saturating_sub(banner_h + status_h + prompt_h + term_h);
    let term_y = main_y + main_h;
    let status_y = term_y + term_h;
    let prompt_y = status_y + status_h;

    screen::begin_frame(out)?;

    // ── Banner ────────────────────────────────────────────────
    let (icon_l, icon_r) = match state.current_theme {
        Theme::Hakugyokurou => ("🌸", "🌸"),
        Theme::Stillness => ("◦", "◦"),
    };
    let banner = format!(
        " {} ELIDE v3.1.0-special — {} {} ",
        icon_l,
        state.current_theme.name(),
        icon_r
    );
    screen::put(
        out,
        0,
        0,
        &banner,
        &screen::Style::new(p.hint, p.bg_main).bold(),
    )?;

    // ── Layout ────────────────────────────────────────────────
    let tree_w = if state.file_tree.is_visible { w * 22 / 100 } else { 0 };
    let lsp_w = if state.show_lsp_pane { w * 25 / 100 } else { 0 };
    let editor_x = tree_w;
    let editor_w = w.saturating_sub(tree_w).saturating_sub(lsp_w);

    // ── File tree ─────────────────────────────────────────────
    if state.file_tree.is_visible && tree_w > 0 {
        let focused = !state.palette.is_active;
        let border = if focused { p.focus_border } else { p.border };
        screen::draw_box(out, 0, main_y, tree_w, main_h, border, p.bg_panel)?;

        let root_str = state.file_tree.root.display().to_string();
        let max_header = tree_w.saturating_sub(6) as usize;
        let root_display = if root_str.chars().count() > max_header {
            let last = state
                .file_tree
                .root
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?");
            format!("…/{}", last)
        } else {
            root_str
        };
        screen::put(
            out,
            1,
            main_y,
            &format!(" 📁 {} ", root_display),
            &screen::Style::new(p.accent, p.bg_panel).bold(),
        )?;

        let inner_h = main_h.saturating_sub(2);
        let inner_w = tree_w.saturating_sub(2) as usize;
        for (i, node) in state
            .file_tree
            .nodes
            .iter()
            .enumerate()
            .take(inner_h as usize)
        {
            let y = main_y + 1 + i as u16;
            let indent = "  ".repeat(node.depth);
            let prefix = if node.is_parent {
                "⬆ "
            } else if node.is_dir {
                if state.file_tree.expanded_dirs.contains(&node.path) {
                    "📂 "
                } else {
                    "📁 "
                }
            } else {
                "📄 "
            };
            let label = format!("{}{}{}", indent, prefix, node.name);
            let trunc: String = label.chars().take(inner_w).collect();

            let selected = i == state.file_tree.selected_idx;
            let style = if selected {
                screen::Style::new(p.text, p.selected_file).bold()
            } else if node.is_parent {
                screen::Style::new(p.accent, p.bg_panel).bold()
            } else {
                let fg = file_icon_color(&node.name, node.is_dir, p);
                screen::Style::new(fg, p.bg_panel)
            };
            screen::put(out, 1, y, &trunc, &style)?;
        }
    }

    // ── Editor ────────────────────────────────────────────────
    if editor_w > 0 {
        let focused = !state.palette.is_active && !state.file_tree.is_visible;
        let border = if focused { p.focus_border } else { p.border };
        screen::draw_box(out, editor_x, main_y, editor_w, main_h, border, p.bg_panel)?;
        screen::put(
            out,
            editor_x + 1,
            main_y,
            " Editor ",
            &screen::Style::new(p.accent, p.bg_panel).bold(),
        )?;

        let inner_w = editor_w.saturating_sub(10) as usize;
        let inner_h = main_h.saturating_sub(2) as usize;
        let visible = state.editor.render_visible_lines(inner_w, inner_h);

        for (i, vl) in visible.iter().enumerate() {
            let y = main_y + 1 + i as u16;
            let is_cursor_line = vl.row_num == state.editor.cursor.row + 1;

            let num = format!("{:3} │ ", vl.row_num);
            let num_color = if is_cursor_line { p.accent } else { p.comment };
            screen::put(
                out,
                editor_x + 1,
                y,
                &num,
                &screen::Style::new(num_color, p.bg_panel),
            )?;

            let spans = highlight_line(&vl.text, p);
            let mut x = editor_x + 6;
            let max_x = editor_x + editor_w.saturating_sub(1);
            for (text, color) in spans {
                if x >= max_x {
                    break;
                }
                screen::put(out, x, y, &text, &screen::Style::new(color, p.bg_panel))?;
                x += UnicodeWidthStr::width(text.as_str()) as u16;
            }
        }
    }

    // ── LSP pane ──────────────────────────────────────────────
    if state.show_lsp_pane && lsp_w > 0 {
        let lsp_x = w - lsp_w;
        screen::draw_box(out, lsp_x, main_y, lsp_w, main_h, p.border, p.bg_panel)?;
        screen::put(
            out,
            lsp_x + 1,
            main_y,
            " LSP ",
            &screen::Style::new(p.accent, p.bg_panel).bold(),
        )?;

        let inner_h = main_h.saturating_sub(2);
        let inner_w = lsp_w.saturating_sub(2) as usize;
        let mut row = 0u16;

        if state.current_diagnostics.is_empty() {
            screen::put(
                out,
                lsp_x + 1,
                main_y + 1,
                "Nominal (No Diagnostics)",
                &screen::Style::new(p.success, p.bg_panel),
            )?;
        } else {
            for (uri, diags) in state.current_diagnostics.iter() {
                let fname = uri.rsplit('/').next().unwrap_or(uri);
                for d in diags {
                    if row >= inner_h {
                        break;
                    }
                    let color = match d.severity {
                        Some(1) => p.error,
                        Some(2) => p.warning,
                        Some(3) => p.info,
                        Some(4) => p.hint,
                        _ => p.hint,
                    };
                    let line = format!("{}:L{}: {}", fname, d.line, d.message);
                    let trunc: String = line.chars().take(inner_w).collect();
                    screen::put(
                        out,
                        lsp_x + 1,
                        main_y + 1 + row,
                        &trunc,
                        &screen::Style::new(color, p.bg_panel),
                    )?;
                    row += 1;
                }
            }
        }
    }

    // ── Terminal pane (scrollable) ────────────────────────────
    if term_h > 0 {
        let max_lines = term_h as usize;
        let max_width = w.saturating_sub(2) as usize;

        let all_lines: Vec<(String, bool)> = state
            .command_history
            .iter()
            .flat_map(|(msg, ok)| {
                let ok = *ok;
                msg.lines().map(move |l| (l.to_string(), ok))
            })
            .collect();

        let total = all_lines.len();
        let max_scroll = total.saturating_sub(max_lines);
        let scroll = state.terminal_scroll.min(max_scroll);

        if state.terminal_scroll != scroll {
            state.terminal_scroll = scroll;
        }

        let window_end = total.saturating_sub(scroll);
        let window_start = window_end.saturating_sub(max_lines);

        for (i, (raw, ok)) in all_lines[window_start..window_end].iter().enumerate() {
            let y = term_y + i as u16;
            let clean = raw.replace('\r', "").replace('\t', "    ");
            let trunc: String = clean.chars().take(max_width).collect();
            let color = if *ok { p.term_text } else { p.term_error };
            screen::put(out, 1, y, &trunc, &screen::Style::new(color, p.term_bg))?;
        }

        if scroll > 0 {
            let indicator = format!(" ↑{} ", scroll);
            let ind_len = indicator.chars().count() as u16;
            let ind_x = w.saturating_sub(ind_len);
            screen::put(
                out,
                ind_x,
                term_y,
                &indicator,
                &screen::Style::new(p.term_warning, p.term_bg).bold(),
            )?;
        }
    }

    // ── Status bar ────────────────────────────────────────────
    let file = state.editor.filename.as_deref().unwrap_or("[no file]");
    let status_enum = if let Some((_, ok)) = state.command_history.last() {
        if !ok {
            colors::Status::Error
        } else if state.editor.is_dirty {
            colors::Status::Modified
        } else {
            colors::Status::Saved
        }
    } else if state.editor.is_dirty {
        colors::Status::Modified
    } else {
        colors::Status::Saved
    };
    let status_color = colors::color_for_status_in(state.current_theme, status_enum);
    let status_style = if matches!(
        colors::attribute_for_status(status_enum),
        crossterm::style::Attribute::Bold
    ) {
        screen::Style::new(status_color, p.bg_main).bold()
    } else {
        screen::Style::new(status_color, p.bg_main)
    };
    let status = format!(
        " {} [{}] | R:{} C:{} ",
        file,
        match status_enum {
            colors::Status::Saved => "saved",
            colors::Status::Modified => "modified",
            colors::Status::Error => "error",
        },
        state.editor.cursor.row + 1,
        state.editor.cursor.col + 1
    );
    screen::put(out, 0, status_y, &status, &status_style)?;

    // ── Prompt / command input ────────────────────────────────
    if state.palette.is_active {
        let prompt_text = format!(" : {}_", state.palette.input_buffer);
        screen::put(
            out,
            0,
            prompt_y,
            &prompt_text,
            &screen::Style::new(p.term_command, p.input_bg),
        )?;
    } else {
        let prompt = " : (Alt+T term, Alt+E tree, Ctrl+P files, Ctrl+S save) ";
        screen::put(
            out,
            0,
            prompt_y,
            prompt,
            &screen::Style::new(p.placeholder, p.bg_main),
        )?;
    }

    // ── Cursor ────────────────────────────────────────────────
    if !state.palette.is_active
        && !state.file_tree.is_visible
        && !state.show_file_finder
        && !state.show_help
        && editor_w > 0
    {
        let cursor_row = main_y
            + 1
            + state
                .editor
                .cursor
                .row
                .saturating_sub(state.editor.row_offset) as u16;
        let visual = state
            .editor
            .visual_cursor_col()
            .saturating_sub(state.editor.col_offset);
        let cursor_col = editor_x + 6 + visual as u16;
        if cursor_row < main_y + main_h - 1 {
            screen::show_cursor(out, cursor_col.min(w.saturating_sub(1)), cursor_row)?;
        }
    }

    // ── File finder modal ─────────────────────────────────────
    if state.show_file_finder {
        let area_w = std::cmp::min(w * 70 / 100, 80).max(40);
        let area_h = std::cmp::min(h * 60 / 100, 20).max(8);
        let area_x = (w.saturating_sub(area_w)) / 2;
        let area_y = (h.saturating_sub(area_h)) / 2;

        screen::fill(out, area_x, area_y, area_w, area_h, p.bg_panel)?;
        screen::draw_box(
            out,
            area_x,
            area_y,
            area_w,
            area_h,
            p.focus_border,
            p.bg_panel,
        )?;

        let filtered = state.get_filtered_files();
        let total_count = state.file_finder_candidates.len();

        let title = format!(
            " 🔍 File Finder ({}/{}) ",
            filtered.len(),
            total_count
        );
        screen::put(
            out,
            area_x + 1,
            area_y,
            &title,
            &screen::Style::new(p.accent, p.bg_panel).bold(),
        )?;

        let query_text = format!(" > {}_", state.file_finder_query);
        screen::put(
            out,
            area_x + 2,
            area_y + 1,
            &query_text,
            &screen::Style::new(p.text, p.bg_panel),
        )?;

        let list_start_y = area_y + 2;
        let list_h = area_h.saturating_sub(3) as usize;
        let inner_w = area_w.saturating_sub(4) as usize;

        if filtered.is_empty() {
            screen::put(
                out,
                area_x + 2,
                list_start_y,
                "(no matches)",
                &screen::Style::new(p.comment, p.bg_panel),
            )?;
        } else {
            let scroll_offset = if state.file_finder_selected >= list_h {
                state.file_finder_selected - list_h + 1
            } else {
                0
            };

            for (i, path) in filtered.iter().skip(scroll_offset).take(list_h).enumerate() {
                let actual_idx = scroll_offset + i;
                let y = list_start_y + i as u16;
                let display = path
                    .strip_prefix(&state.file_tree.root)
                    .ok()
                    .map(|rel| rel.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string());
                let trunc: String = display.chars().take(inner_w).collect();
                let style = if actual_idx == state.file_finder_selected {
                    screen::Style::new(p.text, p.selected_file).bold()
                } else {
                    screen::Style::new(p.text_secondary, p.bg_panel)
                };
                screen::put(out, area_x + 2, y, &trunc, &style)?;
            }
        }
    }

    // ── Help modal ────────────────────────────────────────────
    if state.show_help {
        let area_w = std::cmp::min(w * 80 / 100, 72).max(54);
        let area_h = std::cmp::min(h * 85 / 100, 30).max(14);
        let area_x = (w.saturating_sub(area_w)) / 2;
        let area_y = (h.saturating_sub(area_h)) / 2;

        screen::fill(out, area_x, area_y, area_w, area_h, p.bg_panel)?;
        screen::draw_box(out, area_x, area_y, area_w, area_h, p.focus_border, p.bg_panel)?;

        let (title, lines) = if let Some(ref name) = state.help_command {
            (format!(" ❓ help {} ", name), palette::command_help_lines(name))
        } else {
            (" ❓ Help (Esc to close) ".to_string(), palette::help_list_lines())
        };
        screen::put(
            out,
            area_x + 1,
            area_y,
            &title,
            &screen::Style::new(p.accent, p.bg_panel).bold(),
        )?;

        let inner_w = area_w.saturating_sub(4) as usize;
        let inner_h_full = area_h.saturating_sub(2) as usize;
        let needs_scroll = lines.len() > inner_h_full;
        let inner_h = if needs_scroll {
            area_h.saturating_sub(3) as usize
        } else {
            inner_h_full
        };
        let max_scroll = lines.len().saturating_sub(inner_h);
        let scroll = state.help_scroll.min(max_scroll);
        if state.help_scroll != scroll {
            state.help_scroll = scroll;
        }

        for (i, raw) in lines.iter().skip(scroll).take(inner_h).enumerate() {
            let y = area_y + 1 + i as u16;
            let line: String = raw.chars().take(inner_w).collect();
            let t = raw.trim();
            let is_header = matches!(
                t,
                "COMMANDS" | "KEYBINDS" | "WHAT IT DOES" | "HOW TO USE IT" | "EXAMPLE"
            );
            let style = if is_header {
                screen::Style::new(p.accent, p.bg_panel).bold()
            } else {
                screen::Style::new(p.text, p.bg_panel)
            };
            screen::put(out, area_x + 2, y, &line, &style)?;
        }

        if needs_scroll {
            let visible_end = scroll + inner_h;
            let ind = if scroll == 0 {
                format!(" 1-{} of {}  ↓ PageDown ", visible_end, lines.len())
            } else if visible_end >= lines.len() {
                format!(" {}-{} of {}  ↑ PageUp ", scroll + 1, lines.len(), lines.len())
            } else {
                format!(
                    " {}-{} of {}  ↑↓ PageUp/PageDown ",
                    scroll + 1,
                    visible_end,
                    lines.len()
                )
            };
            screen::put(
                out,
                area_x + 2,
                area_y + area_h - 2,
                &ind,
                &screen::Style::new(p.term_warning, p.bg_panel).bold(),
            )?;
        }
    }

    screen::end_frame(out)?;
    Ok(())
}

// ==========================================
// MAIN
// ==========================================

#[tokio::main]
async fn main() -> Result<()> {
    let _guard = TerminalGuard::init()?;
    let tracer = KernelTracer::init();
    tracer.log_event("ELIDE session start");

    let mut state = AppState::new();
    let (diag_tx, mut diag_rx) = mpsc::unbounded_channel::<(String, Vec<Diagnostic>)>();

    let mut out = stdout();
    let mut size = terminal::size()?;

    loop {
        while let Ok((uri, diags)) = diag_rx.try_recv() {
            if uri == "__lsp_error__" {
                if let Some(d) = diags.first() {
                    state
                        .command_history
                        .push((format!("LSP: {}", d.message), false));
                }
                continue;
            }
            if diags.is_empty() {
                state.current_diagnostics.remove(&uri);
            } else {
                state.current_diagnostics.insert(uri, diags);
            }
        }

        render(&mut out, &mut state, size)?;

        match process::poll_event(Duration::from_millis(16)) {
            Ok(InputEvent::Key(k)) => {
                if !state.handle_key_input(k, &diag_tx).await {
                    tracer.log_event("exit via key");
                    break;
                }
            }
            Ok(InputEvent::Paste(text)) => {
                state.handle_paste_input(&text);
            }
            Ok(InputEvent::ScrollUp) => {
                if state.palette.is_active {
                    state.terminal_scroll = state.terminal_scroll.saturating_add(3);
                } else {
                    state.editor.move_cursor(-3, 0);
                }
            }
            Ok(InputEvent::ScrollDown) => {
                if state.palette.is_active {
                    state.terminal_scroll = state.terminal_scroll.saturating_sub(3);
                } else {
                    state.editor.move_cursor(3, 0);
                }
            }
            Ok(InputEvent::Resize) | Ok(InputEvent::Tick) => {
                if let Ok(s) = terminal::size() {
                    size = s;
                }
            }
            Err(e) => {
                tracer.log_event(&format!("poll: {}", e));
                continue;
            }
        }
        if state.should_exit {
            tracer.log_event("exit via flag");
            break;
        }
    }

    Ok(())
}