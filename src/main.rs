// src/main.rs
#![warn(clippy::all, clippy::perf)]

mod colors;
mod editor;
mod lsp;
mod palette;
mod process;
use colors::{
    palette_for, ANTIQUE_GOLD, CHERRY_BLOSSOM, GHOST_LAVENDER, MOONLIT_BLUE, NIGHT_GARDEN,
    PALE_JADE, PHANTOM_SHADOW, PHANTOM_SILVER,
};
use anyhow::Result;
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{KeyCode, KeyModifiers},
    queue,
    style::{Attribute, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{size as term_size, Clear, ClearType},
};
use editor::{Cursor, Editor, SystemClipboard};
use lsp::{Diagnostic, LspClient};
use palette::{Palette, PaletteAction};
use process::{poll_event, InputEvent, KernelTracer, RecoveryCache, TerminalGuard};
use std::{
    collections::HashMap,
    io::{stdout, Write},
    path::Path,
    time::Duration,
};
use tokio::sync::mpsc;

struct AppState {
    editor: Editor,
    palette: Palette,
    lsp_client: LspClient,
    current_diagnostics: HashMap<String, Vec<Diagnostic>>,
    command_history: Vec<(String, bool)>,
    clipboard: String,
    doc_version: u32,
    buffer_cache: HashMap<String, (Vec<String>, bool)>,
    recovery_cache: RecoveryCache,
    pub should_exit: bool,
    pub show_lsp_pane: bool,
    pub term_scroll: usize,
    pub last_editor_height: usize,
}

impl AppState {
    fn new() -> Self {
        Self {
            editor: Editor::new(),
            palette: Palette::new(),
            lsp_client: LspClient::new(),
            current_diagnostics: HashMap::new(),
            command_history: Vec::new(),
            clipboard: String::new(),
            doc_version: 1,
            buffer_cache: HashMap::new(),
            recovery_cache: RecoveryCache::new(),
            should_exit: false,
            show_lsp_pane: false,
            term_scroll: 0,
            last_editor_height: 20,
        }
    }

    fn normalize_path(path_str: &str) -> String {
        std::fs::canonicalize(path_str)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path_str.to_string())
    }

    fn push_history(&mut self, msg: String, success: bool) {
        self.command_history.push((msg, success));
        self.term_scroll = 0;
    }

    fn scroll(&mut self, delta: isize) {
        if self.palette.is_active {
            self.term_scroll = if delta < 0 {
                self.term_scroll.saturating_add(delta.unsigned_abs())
            } else {
                self.term_scroll.saturating_sub(delta as usize)
            };
        } else {
            self.editor.move_cursor(delta, 0);
        }
    }

    fn cache_current_buffer(&mut self) {
        if let Some(ref filename) = self.editor.filename {
            let key = Self::normalize_path(filename);
            self.buffer_cache
                .insert(key, (self.editor.lines.clone(), self.editor.is_dirty));
            if self.editor.is_dirty {
                let _ = self
                    .recovery_cache
                    .write_recovery_cache(filename, &self.editor.lines);
            }
        }
    }

    fn sync_buffer_to_lsp(&mut self) {
        if let Some(ref filename) = self.editor.filename {
            self.doc_version += 1;
            let full_text = self.editor.lines.join("\n");
            let _ = self
                .lsp_client
                .notify_change(filename, self.doc_version, &full_text);
        }
    }

    fn set_active_buffer(&mut self, path: String, lines: Vec<String>, dirty: bool) {
        self.editor.filename = Some(path.clone());
        self.editor.lines = lines.clone();
        self.editor.cursor = Cursor { row: 0, col: 0 };
        self.editor.row_offset = 0;
        self.editor.col_offset = 0;
        self.editor.is_dirty = dirty;
        self.buffer_cache.insert(path, (lines, dirty));
    }

    fn open_buffered_file(&mut self, path_str: &str) -> Result<()> {
        self.cache_current_buffer();
        let path = Self::normalize_path(path_str);
        let full_text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = self.lsp_client.open_file(&path, &full_text);

        if let Some((lines, dirty)) = self
            .buffer_cache
            .get(&path)
            .map(|(l, d)| (l.clone(), *d))
        {
            self.set_active_buffer(path, lines, dirty);
        } else if let Some(lines) = self.recovery_cache.load_recovery_cache(&path) {
            self.set_active_buffer(path.clone(), lines, true);
            self.push_history(format!("Recovered unsaved cache for {}", path), true);
        } else {
            self.editor.open(&path)?;
            let lines = self.editor.lines.clone();
            let dirty = self.editor.is_dirty;
            self.set_active_buffer(path, lines, dirty);
        }

        self.sync_buffer_to_lsp();
        Ok(())
    }

    fn new_buffered_file(&mut self, path_str: &str) -> Result<()> {
        self.cache_current_buffer();
        let path = Self::normalize_path(path_str);
        if Path::new(&path).exists() {
            return self.open_buffered_file(&path);
        }
        self.set_active_buffer(path.clone(), vec![String::new()], true);
        self.doc_version += 1;
        let _ = self.lsp_client.open_file(&path, "");
        Ok(())
    }

    fn save_all_buffers(&mut self) -> Result<String, String> {
        self.cache_current_buffer();
        if self.buffer_cache.is_empty() {
            let res = self.editor.save().map_err(|e| e.to_string());
            if res.is_ok() {
                if let Some(ref fname) = self.editor.filename {
                    self.recovery_cache.clear_recovery_cache(fname);
                }
            }
            return res;
        }

        let mut saved_count = 0;
        for (path_str, (lines, _)) in &self.buffer_cache {
            let mut content = lines.join("\n");
            content.push('\n');
            std::fs::write(path_str, content)
                .map_err(|e| format!("Failed to save {}: {}", path_str, e))?;
            self.recovery_cache.clear_recovery_cache(path_str);
            saved_count += 1;
        }
        for (_, dirty) in self.buffer_cache.values_mut() {
            *dirty = false;
        }
        self.editor.is_dirty = false;
        Ok(format!("Successfully saved {} buffer(s) to disk.", saved_count))
    }

    fn copy_to_clipboard(&mut self, text: String, ok_msg: &str) {
        self.clipboard = text.clone();
        let mut clip = SystemClipboard::new();
        let (msg, ok) = match clip.set_text(&text) {
            Ok(_) => (ok_msg.to_string(), true),
            Err(e) => (format!("Copied internally (warn: {})", e), false),
        };
        self.push_history(msg, ok);
    }

    async fn handle_key_input(
        &mut self,
        key: crossterm::event::KeyEvent,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) -> bool {
        if process::is_esc(&key) {
            if self.palette.is_active {
                self.palette.is_active = false;
                self.term_scroll = 0;
            }
        } else if process::is_alt_t(&key) {
            self.palette.is_active = !self.palette.is_active;
            if !self.palette.is_active {
                self.term_scroll = 0;
            }
        } else if process::is_alt_l(&key) {
            self.show_lsp_pane = !self.show_lsp_pane;
        } else if self.palette.is_active {
            self.handle_terminal_input(key, diag_tx).await;
        } else {
            self.handle_editor_input(key);
        }
        true
    }

    fn handle_paste_input(&mut self, pasted_text: &str) {
        if self.palette.is_active {
            self.palette.input_buffer.push_str(pasted_text);
        } else if self.editor.filename.is_some() {
            for c in pasted_text.chars() {
                if c == '\n' {
                    self.editor.insert_newline();
                } else {
                    self.editor.insert_char(c);
                }
            }
            self.sync_buffer_to_lsp();
        }
    }

    async fn handle_terminal_input(
        &mut self,
        key: crossterm::event::KeyEvent,
        diag_tx: &mpsc::UnboundedSender<(String, Vec<Diagnostic>)>,
    ) {
        let step = self.last_editor_height.max(1);
        match key.code {
            KeyCode::PageUp => self.scroll(-(step as isize)),
            KeyCode::PageDown => self.scroll(step as isize),
            KeyCode::Enter => {
                let action = self.palette.parse_command(self.editor.filename.as_deref());
                match action {
                    PaletteAction::Quit => self.should_exit = true,
                    PaletteAction::SaveAndQuit => match self.save_all_buffers() {
                        Ok(m) => {
                            self.push_history(m, true);
                            self.should_exit = true;
                        }
                        Err(e) => self.push_history(format!("Save Error (Abort Exit): {}", e), false),
                    },
                    PaletteAction::SaveAll => match self.save_all_buffers() {
                        Ok(m) => self.push_history(m, true),
                        Err(e) => self.push_history(format!("Save All Error: {}", e), false),
                    },
                    PaletteAction::CopyTerm => {
                        let text = self.command_history.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>().join("\n");
                        self.copy_to_clipboard(text, "Copied full terminal history to clipboard.");
                    }
                    PaletteAction::CopyLsp => {
                        let text = self.current_diagnostics.iter().flat_map(|(uri, diags)| {
                            let name = uri.rsplit('/').next().unwrap_or(uri);
                            diags.iter().map(move |d| format!("{}:L{}: {}", name, d.line, d.message))
                        }).collect::<Vec<_>>().join("\n");
                        self.copy_to_clipboard(text, "Copied active LSP diagnostics to clipboard.");
                    }
                    PaletteAction::New(ref f) if !f.is_empty() => match self.new_buffered_file(f) {
                        Ok(_) => self.push_history(format!("Created/Opened file: {}", f), true),
                        Err(e) => self.push_history(format!("Error creating file: {}", e), false),
                    },
                    PaletteAction::Code(ref f) | PaletteAction::Switch(ref f) if !f.is_empty() => {
                        match self.open_buffered_file(f) {
                            Ok(_) => self.push_history(format!("Opened file: {}", f), true),
                            Err(e) => self.push_history(format!("Error opening file: {}", e), false),
                        }
                    }
                    _ => {
                        let lsp_cmd = match &action {
                            PaletteAction::SetLsp(cmd) if !cmd.is_empty() => Some(cmd.clone()),
                            _ => None,
                        };
                        let mutates = matches!(&action, PaletteAction::Paste | PaletteAction::PasteReplace { .. });
                        let (msg, ok) = self.palette.execute_action(action, &mut self.editor, &mut self.clipboard).await;
                        if mutates && ok {
                            self.sync_buffer_to_lsp();
                        }
                        if let Some(cmd) = lsp_cmd {
                            let dir = std::env::current_dir().unwrap_or_default().to_string_lossy().to_string();
                            let lang = self.editor.filename.as_deref().map(lsp::get_language_id)
                                .unwrap_or_else(|| lsp::detect_workspace_language(&dir).unwrap_or("plaintext"));
                            match self.lsp_client.init_workspace(&cmd, lang, &dir, diag_tx.clone()).await {
                                Ok(_) => {
                                    self.show_lsp_pane = true;
                                    self.push_history(format!("LSP server '{}' initialized.", cmd), true);
                                }
                                Err(e) => self.push_history(format!("Failed to start LSP server '{}': {}", cmd, e), false),
                            }
                        }
                        self.push_history(msg, ok);
                    }
                }
                self.palette.input_buffer.clear();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT) => {
                self.palette.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                self.palette.input_buffer.pop();
            }
            _ => {}
        }
    }

    fn handle_editor_input(&mut self, key: crossterm::event::KeyEvent) {
        let step = self.last_editor_height.max(1) as isize;
        let has_file = self.editor.filename.is_some();
        let plain_key = !key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT);
        let mut changed = false;

        match key.code {
            KeyCode::Char(c) if has_file && plain_key => { self.editor.insert_char(c); changed = true; }
            KeyCode::Tab if has_file => { self.editor.insert_tab(); changed = true; }
            KeyCode::Enter if has_file => { self.editor.insert_newline(); changed = true; }
            KeyCode::Backspace if has_file => { self.editor.backspace(); changed = true; }
            KeyCode::Delete if has_file => { self.editor.delete_char(); changed = true; }
            KeyCode::PageUp => self.editor.move_cursor(-step, 0),
            KeyCode::PageDown => self.editor.move_cursor(step, 0),
            KeyCode::Left => self.editor.move_cursor(0, -1),
            KeyCode::Right => self.editor.move_cursor(0, 1),
            KeyCode::Up => self.editor.move_cursor(-1, 0),
            KeyCode::Down => self.editor.move_cursor(1, 0),
            _ => {}
        }
        if changed {
            self.sync_buffer_to_lsp();
        }
    }
}

fn clip(s: &str, w: usize) -> String {
    s.chars().take(w).collect()
}

fn draw_frame(out: &mut std::io::Stdout, state: &mut AppState) -> Result<()> {
    let (cols, rows) = term_size()?;
    let (cols, rows) = (cols as usize, rows as usize);
    let p = palette_for(state.editor.current_theme);

    let term_h = if state.palette.is_active {
        rows.saturating_sub(3).clamp(1, 12)
    } else {
        1
    };
    let body_top = 1usize;
    let body_h = rows.saturating_sub(2 + term_h).max(1);
    let pane_top = body_top + body_h;
    let cmd_row = rows.saturating_sub(1);

    queue!(out, Hide, SetBackgroundColor(NIGHT_GARDEN), Clear(ClearType::All))?;

    // Top banner: Ghost Lavender title on Phantom Shadow bar
    let banner = format!(" ELIDE — Theme: {:?}", state.editor.current_theme);
    queue!(
        out,
        MoveTo(0, 0),
        SetBackgroundColor(PHANTOM_SHADOW),
        Print(" ".repeat(cols)),
        MoveTo(0, 0),
        SetForegroundColor(GHOST_LAVENDER),
        Print(clip(&banner, cols)),
        ResetColor
    )?;

    let lsp_w = if state.show_lsp_pane && cols >= 20 {
        cols / 4
    } else {
        0
    };
    let ed_w = cols.saturating_sub(lsp_w);
    let inner_ed_h = body_h.saturating_sub(2).max(1);
    let inner_ed_w = ed_w.saturating_sub(10).max(1);
    state.last_editor_height = inner_ed_h;

    let visible_lines = state.editor.render_visible_lines(inner_ed_w, inner_ed_h);
    let ed_border = if !state.palette.is_active {
        p.focus_border
    } else {
        p.border
    };

    for r in 0..body_h {
        let y = (body_top + r) as u16;
        queue!(
            out,
            MoveTo(0, y),
            SetBackgroundColor(p.bg_panel),
            Print(" ".repeat(ed_w))
        )?;
        if r == 0 {
            queue!(
                out,
                MoveTo(0, y),
                SetForegroundColor(ed_border),
                Print(clip("┌─ Editor ", ed_w))
            )?;
        } else if r + 1 == body_h {
            queue!(
                out,
                MoveTo(0, y),
                SetForegroundColor(ed_border),
                Print(clip(&"─".repeat(ed_w), ed_w))
            )?;
        } else if let Some((lno, txt)) = visible_lines.get(r - 1) {
            let avail = ed_w.saturating_sub(2);
            queue!(
                out,
                MoveTo(1, y),
                SetForegroundColor(ANTIQUE_GOLD),
                Print(clip(lno, avail)),
                SetForegroundColor(PHANTOM_SILVER),
                Print(clip(txt, avail.saturating_sub(lno.chars().count())))
            )?;
        }
    }

    if state.show_lsp_pane && lsp_w > 2 {
        let lsp_x = ed_w as u16;
        let mut entries: Vec<(String, crossterm::style::Color)> = Vec::new();
        if state.current_diagnostics.is_empty() {
            entries.push(("Nominal (No Diags)".to_string(), PALE_JADE));
        } else {
            for (uri, diags) in &state.current_diagnostics {
                let name = uri.rsplit('/').next().unwrap_or(uri);
                for d in diags {
                    let col = match d.severity {
                        Some(1) => p.error,
                        Some(2) => p.warning,
                        _ => p.hint,
                    };
                    entries.push((format!("{}:L{}: {}", name, d.line, d.message), col));
                }
            }
        }
        let inner_lsp_w = lsp_w.saturating_sub(2);
        for r in 0..body_h {
            let y = (body_top + r) as u16;
            queue!(
                out,
                MoveTo(lsp_x, y),
                SetBackgroundColor(p.surface_elevated),
                Print(" ".repeat(lsp_w))
            )?;
            if r == 0 {
                queue!(
                    out,
                    MoveTo(lsp_x, y),
                    SetForegroundColor(MOONLIT_BLUE),
                    Print(clip("│ LSP ", lsp_w))
                )?;
            } else if r + 1 == body_h {
                queue!(
                    out,
                    MoveTo(lsp_x, y),
                    SetForegroundColor(p.border),
                    Print(clip(&"─".repeat(lsp_w), lsp_w))
                )?;
            } else if let Some((msg, col)) = entries.get(r - 1) {
                queue!(
                    out,
                    MoveTo(lsp_x + 1, y),
                    SetForegroundColor(*col),
                    Print(clip(msg, inner_lsp_w))
                )?;
            }
        }
    }

    if state.palette.is_active {
        let inner_h = term_h.saturating_sub(2).max(1);
        let all: Vec<String> = state
            .command_history
            .iter()
            .flat_map(|(m, _)| m.lines().map(str::to_string))
            .collect();
        let max_scroll = all.len().saturating_sub(inner_h);
        state.term_scroll = state.term_scroll.min(max_scroll);
        let start = max_scroll.saturating_sub(state.term_scroll);
        let shown: Vec<&String> = all.iter().skip(start).take(inner_h).collect();

        for r in 0..term_h {
            let y = (pane_top + r) as u16;
            queue!(
                out,
                MoveTo(0, y),
                SetBackgroundColor(p.term_bg),
                Print(" ".repeat(cols))
            )?;
            if r == 0 {
                let title = if state.term_scroll > 0 {
                    format!("┌─ Terminal Output (+{} up) ", state.term_scroll)
                } else {
                    "┌─ Terminal Output ".to_string()
                };
                queue!(
                    out,
                    MoveTo(0, y),
                    SetForegroundColor(CHERRY_BLOSSOM),
                    Print(clip(&title, cols))
                )?;
            } else if r + 1 == term_h {
                queue!(
                    out,
                    MoveTo(0, y),
                    SetForegroundColor(p.focus_border),
                    Print(clip(&"─".repeat(cols), cols))
                )?;
            } else if let Some(line) = shown.get(r - 1) {
                queue!(
                    out,
                    MoveTo(1, y),
                    SetForegroundColor(p.term_text),
                    Print(clip(line, cols.saturating_sub(2)))
                )?;
            }
        }
    } else {
        let status = match state.command_history.last() {
            Some((_, false)) => colors::Status::Error,
            _ if state.editor.is_dirty => colors::Status::Modified,
            _ => colors::Status::Saved,
        };
        let line = format!(
            " File: {} [{:?}] | R:{} C:{}",
            state.editor.filename.as_deref().unwrap_or("[No File]"),
            status,
            state.editor.cursor.row + 1,
            state.editor.cursor.col + 1
        );
        queue!(
            out,
            MoveTo(0, pane_top as u16),
            SetBackgroundColor(NIGHT_GARDEN),
            SetForegroundColor(colors::color_for_status_in(state.editor.current_theme, status)),
            SetAttribute(colors::attribute_for_status(status)),
            Print(clip(&line, cols)),
            SetAttribute(Attribute::Reset)
        )?;
    }

    let (prompt, p_bg, p_fg) = if state.palette.is_active {
        (
            format!(" : {}", state.palette.input_buffer),
            p.input_bg,
            CHERRY_BLOSSOM,
        )
    } else {
        (
            format!(
                " : (Alt+T Term, Alt+L LSP) [{:?}]",
                state.editor.current_theme
            ),
            NIGHT_GARDEN,
            p.text_secondary,
        )
    };
    queue!(
        out,
        MoveTo(0, cmd_row as u16),
        SetBackgroundColor(p_bg),
        Print(" ".repeat(cols)),
        MoveTo(0, cmd_row as u16),
        SetForegroundColor(p_fg),
        Print(clip(&prompt, cols)),
        ResetColor
    )?;

    if !state.palette.is_active {
        let cur_r = (body_top
            + 1
            + state
                .editor
                .cursor
                .row
                .saturating_sub(state.editor.row_offset))
        .min(body_top + body_h.saturating_sub(2)) as u16;
        let cur_c = (7 + state
            .editor
            .visual_cursor_col()
            .saturating_sub(state.editor.col_offset))
        .min(ed_w.saturating_sub(2)) as u16;
        queue!(out, MoveTo(cur_c, cur_r), SetForegroundColor(p.cursor), Show)?;
    }

    out.flush()?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let _terminal_guard = TerminalGuard::init()?;
    let tracer = KernelTracer::init();
    tracer.log_event("ELIDE session started without ratatui.");

    let mut out = stdout();
    let mut state = AppState::new();
    let (diag_tx, mut diag_rx) = mpsc::unbounded_channel::<(String, Vec<Diagnostic>)>();

    loop {
        draw_frame(&mut out, &mut state)?;
        while let Ok((uri, diags)) = diag_rx.try_recv() {
            if diags.is_empty() {
                state.current_diagnostics.remove(&uri);
            } else {
                state.current_diagnostics.insert(uri, diags);
            }
        }
        match poll_event(Duration::from_millis(16))? {
            InputEvent::Key(key) => {
                if !state.handle_key_input(key, &diag_tx).await {
                    tracer.log_event("Exit requested via key handler.");
                    break;
                }
            }
            InputEvent::Paste(text) => state.handle_paste_input(&text),
            InputEvent::ScrollUp => state.scroll(-3),
            InputEvent::ScrollDown => state.scroll(3),
            InputEvent::Resize | InputEvent::Tick => {}
        }
        if state.should_exit {
            tracer.log_event("Exit requested via state flag.");
            break;
        }
    }

    let _ = queue!(out, Show, ResetColor);
    let _ = out.flush();
    Ok(())
}