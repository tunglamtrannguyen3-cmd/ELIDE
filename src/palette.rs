// src/palette.rs
use crate::colors::Theme;
use crate::editor::{Editor, SystemClipboard};
use crate::process;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum PaletteAction {
    Save(Option<String>),
    SaveAll,
    Quit,
    Info,
    Help,
    Bro,
    Funcs,
    Joke(String),
    RunBash(String),
    UnknownCommand(String),
    Empty,
    New(String),
    Code(String),
    Switch(String),
    SetLsp(String),
    Acel(String),
    Copy(Option<String>),
    Cut(String),
    Delete(String),
    CopyTerm,
    CopyLsp,
    Paste,
    PasteReplace {
        start_line: usize,
        end_line: usize,
        replacement: Option<String>,
    },
    Search(String),
    Theme(String),
    Tree,
    Goto(usize),
}

pub struct Palette {
    pub input_buffer: String,
    pub is_active: bool,
    pub history: Vec<String>,
    pub history_idx: Option<usize>,
}

impl Default for Palette {
    fn default() -> Self {
        Self::new()
    }
}

impl Palette {
    pub fn new() -> Self {
        Self {
            input_buffer: String::new(),
            is_active: false,
            history: Vec::new(),
            history_idx: None,
        }
    }

    /// Record a command in history. Skips consecutive duplicates.
    pub fn push_history(&mut self, cmd: String) {
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        if self.history.last().map(|s| s == &cmd).unwrap_or(false) {
            return;
        }
        self.history.push(cmd);
        if self.history.len() > 200 {
            self.history.remove(0);
        }
        self.history_idx = None;
    }

    pub fn history_prev(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        let new_idx = match self.history_idx {
            None => self.history.len() - 1,
            Some(0) => return false,
            Some(i) => i - 1,
        };
        self.history_idx = Some(new_idx);
        self.input_buffer = self.history[new_idx].clone();
        true
    }

    pub fn history_next(&mut self) -> bool {
        match self.history_idx {
            None => false,
            Some(i) => {
                if i + 1 >= self.history.len() {
                    self.history_idx = None;
                    self.input_buffer.clear();
                    return true;
                }
                self.history_idx = Some(i + 1);
                self.input_buffer = self.history[i + 1].clone();
                true
            }
        }
    }

    pub fn reset_history_nav(&mut self) {
        self.history_idx = None;
    }

    fn extract_arg(cmd: &str, prefix: &str) -> String {
        cmd[prefix.len()..]
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string()
    }

    fn try_parse_range(token: &str) -> Option<(usize, usize)> {
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        if let Some((a, b)) = token.split_once('-') {
            if let (Ok(s), Ok(e)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                if s > 0 && e > 0 && s <= e {
                    return Some((s, e));
                }
            }
        } else if let Ok(n) = token.parse::<usize>() {
            if n > 0 {
                return Some((n, n));
            }
        }
        None
    }

    pub fn parse_command(&self, _current_file: Option<&str>) -> PaletteAction {
        let trimmed = self.input_buffer.trim();
        if trimmed.is_empty() {
            return PaletteAction::Empty;
        }

        // :42 → goto line 42
        if let Some(n_str) = trimmed.strip_prefix(':') {
            if let Ok(n) = n_str.trim().parse::<usize>() {
                if n > 0 {
                    return PaletteAction::Goto(n);
                }
            }
        }
        // goto 42 / g 42
        if let Some(arg) = trimmed
            .strip_prefix("goto ")
            .or_else(|| trimmed.strip_prefix("g "))
        {
            if let Ok(n) = arg.trim().parse::<usize>() {
                if n > 0 {
                    return PaletteAction::Goto(n);
                }
            }
        }

        if let Some(rest) = trimmed.strip_prefix("paste ") {
            let rest = rest.trim_start();
            let (range_token, code_part) = match rest.find(char::is_whitespace) {
                Some(idx) => (&rest[..idx], rest[idx..].trim_start()),
                None => (rest, ""),
            };
            if let Some((s, e)) = Self::try_parse_range(range_token) {
                let code_part = if code_part.len() >= 2
                    && code_part.starts_with('<')
                    && code_part.ends_with('>')
                {
                    &code_part[1..code_part.len() - 1]
                } else {
                    code_part
                };
                return PaletteAction::PasteReplace {
                    start_line: s,
                    end_line: e,
                    replacement: if code_part.is_empty() {
                        None
                    } else {
                        Some(code_part.to_string())
                    },
                };
            }
        }

        match trimmed {
            "-s" | "--save" | "save" | ":w" => return PaletteAction::Save(None),
            "-sa" | "--save-all" | "wa" | ":wa" => return PaletteAction::SaveAll,
            "-l" | ":q!" | "q!" | "quit!" => return PaletteAction::Quit,
            "-i" | "--info" | "info" => return PaletteAction::Info,
            "-h" | "-?" | "--help" | "help" | "?" => return PaletteAction::Help,
            "-bro!" | "bro" | "-bro" => return PaletteAction::Bro,
            ":funcs" => return PaletteAction::Funcs,
            "copy" | "\"+y" => return PaletteAction::Copy(None),
            "copy term" | "copy log" => return PaletteAction::CopyTerm,
            "copy lsp" => return PaletteAction::CopyLsp,
            "paste" | "\"+p" => return PaletteAction::Paste,
            "cut" | ":cut" => return PaletteAction::Cut(String::new()),
            "del" | ":del" => return PaletteAction::Delete(String::new()),
            "tree" | "workspace" | ":tree" | ":files" => return PaletteAction::Tree,
            // Bare colorscheme / theme → list available
            "colorscheme" | ":colorscheme" | "theme" | ":theme" => {
                return PaletteAction::Theme(String::new())
            }
            _ => {}
        }

        if let Some(arg) = trimmed
            .strip_prefix(":w ")
            .or_else(|| trimmed.strip_prefix("-s "))
            .or_else(|| trimmed.strip_prefix("save "))
        {
            PaletteAction::Save(Some(arg.trim().trim_matches('"').trim_matches('\'').to_string()))
        } else if let Some(arg) = trimmed
            .strip_prefix("search ")
            .or_else(|| trimmed.strip_prefix("/ "))
        {
            PaletteAction::Search(arg.trim().trim_matches('"').trim_matches('\'').to_string())
        } else if let Some(arg) = trimmed
            .strip_prefix("colorscheme:")
            .or_else(|| trimmed.strip_prefix(":colorscheme:"))
            .or_else(|| trimmed.strip_prefix(":colorscheme "))
            .or_else(|| trimmed.strip_prefix("colorscheme "))
            .or_else(|| trimmed.strip_prefix("theme:"))
            .or_else(|| trimmed.strip_prefix(":theme:"))
            .or_else(|| trimmed.strip_prefix(":theme "))
            .or_else(|| trimmed.strip_prefix("theme "))
        {
            PaletteAction::Theme(arg.trim().trim_matches('"').trim_matches('\'').to_string())
        } else if let Some(stripped) = trimmed
            .strip_prefix("sh ")
            .or_else(|| trimmed.strip_prefix("!# "))
        {
            PaletteAction::RunBash(stripped.trim().to_string())
        } else if let Some(stripped) = trimmed
            .strip_prefix("acel ")
            .or_else(|| trimmed.strip_prefix("/! "))
        {
            PaletteAction::Acel(stripped.trim().trim_matches('"').trim_matches('\'').to_string())
        } else if let Some(arg) = trimmed
            .strip_prefix("copy ")
            .or_else(|| trimmed.strip_prefix("\"+y "))
        {
            PaletteAction::Copy(Some(arg.trim().trim_matches('"').trim_matches('\'').to_string()))
        } else if let Some(arg) = trimmed
            .strip_prefix("cut ")
            .or_else(|| trimmed.strip_prefix(":cut "))
        {
            PaletteAction::Cut(arg.trim().trim_matches('"').trim_matches('\'').to_string())
        } else if let Some(arg) = trimmed
            .strip_prefix("del ")
            .or_else(|| trimmed.strip_prefix(":del "))
        {
            PaletteAction::Delete(arg.trim().trim_matches('"').trim_matches('\'').to_string())
        } else if trimmed.starts_with("--im-") {
            PaletteAction::Joke(trimmed.to_string())
        } else if trimmed.starts_with("new ") {
            PaletteAction::New(Self::extract_arg(trimmed, "new "))
        } else if trimmed.starts_with("code ") {
            PaletteAction::Code(Self::extract_arg(trimmed, "code "))
        } else if trimmed.starts_with("switch ") {
            PaletteAction::Switch(Self::extract_arg(trimmed, "switch "))
        } else if trimmed.starts_with("lsp ") {
            PaletteAction::SetLsp(Self::extract_arg(trimmed, "lsp "))
        } else {
            PaletteAction::UnknownCommand(trimmed.to_string())
        }
    }

    fn parse_line_range(range_str: &str, max_lines: usize) -> Result<(usize, usize), String> {
        let range_str = range_str.trim();
        if range_str.is_empty() || max_lines == 0 {
            return Err("Editor buffer is empty.".to_string());
        }

        let parts: Vec<&str> = range_str.split('-').map(|s| s.trim()).collect();
        let (start, end) = match parts.len() {
            1 => {
                let n = parts[0]
                    .parse::<usize>()
                    .map_err(|_| "Error: Invalid line number.")?;
                (n, n)
            }
            2 => {
                let s = parts[0]
                    .parse::<usize>()
                    .map_err(|_| "Error: Invalid line numbers.")?;
                let e = parts[1]
                    .parse::<usize>()
                    .map_err(|_| "Error: Invalid line numbers.")?;
                (s, e)
            }
            _ => {
                return Err(
                    "Error: Invalid range format. Use format a-b or single line (e.g. copy 5)"
                        .to_string(),
                )
            }
        };

        if start == 0 || end == 0 {
            return Err("Error: Line numbers start at 1 (no line 0).".to_string());
        }
        if start > max_lines || end > max_lines {
            return Err(format!(
                "Error: Line range out of bounds (file has only {} lines).",
                max_lines
            ));
        }
        if start > end {
            return Err("Error: Start line cannot be greater than end line.".to_string());
        }

        Ok((start - 1, end - 1))
    }

    fn delete_range(editor: &mut Editor, start_line: usize, end_line: usize) -> Result<usize, String> {
        let max_lines = editor.lines.len();
        if start_line == 0
            || end_line == 0
            || start_line > max_lines
            || end_line > max_lines
            || start_line > end_line
        {
            return Err(format!(
                "Error: Invalid line range {}-{} for {}-line buffer.",
                start_line, end_line, max_lines
            ));
        }

        let start_idx = start_line - 1;
        let end_idx = end_line - 1;
        let removed = end_idx - start_idx + 1;

        editor.lines.drain(start_idx..=end_idx);
        if editor.lines.is_empty() {
            editor.lines.push(String::new());
        }

        if editor.cursor.row > end_idx {
            editor.cursor.row -= removed;
        } else if editor.cursor.row >= start_idx {
            editor.cursor.row = start_idx;
        }
        editor.cursor.row = editor.cursor.row.min(editor.lines.len() - 1);
        editor.cursor.col = editor
            .cursor
            .col
            .min(editor.lines[editor.cursor.row].chars().count());
        editor.is_dirty = true;

        Ok(removed)
    }

    pub async fn execute_action(
        &mut self,
        action: PaletteAction,
        editor: &mut Editor,
        clipboard: &mut String,
        system_clipboard: &mut SystemClipboard,
    ) -> (String, bool) {
        self.input_buffer.clear();

        match action {
            PaletteAction::Goto(line) => {
                if line == 0 {
                    return ("Error: Line numbers start at 1.".to_string(), false);
                }
                if line > editor.lines.len() {
                    return (
                        format!(
                            "Error: Line {} does not exist (buffer has {} lines).",
                            line,
                            editor.lines.len()
                        ),
                        false,
                    );
                }
                editor.cursor.row = line - 1;
                editor.cursor.col = 0;
                let preview: String = editor.lines[line - 1].chars().take(40).collect();
                (
                    format!(
                        "Line {}: {}",
                        line,
                        if preview.is_empty() { "(empty)" } else { &preview }
                    ),
                    true,
                )
            }
            PaletteAction::Save(path_opt) => {
                if let Some(path) = path_opt {
                    if !path.is_empty() {
                        editor.filename = Some(path);
                    }
                }
                match editor.save() {
                    Ok(msg) => (msg, true),
                    Err(e) => (format!("Save Error: {}", e), false),
                }
            }
            PaletteAction::Search(query) => {
                if query.is_empty() {
                    (
                        "Error: Specify a search term (e.g. search keyword or / keyword)."
                            .to_string(),
                        false,
                    )
                } else {
                    let mut found_row = None;
                    let start_row = editor.cursor.row;
                    let total_lines = editor.lines.len();

                    for i in 0..total_lines {
                        let check_row = (start_row + i) % total_lines;
                        if editor.lines[check_row].contains(&query) {
                            found_row = Some(check_row);
                            break;
                        }
                    }

                    match found_row {
                        Some(row) => {
                            editor.cursor.row = row;
                            editor.cursor.col = 0;
                            (format!("Found '{}' at line {}", query, row + 1), true)
                        }
                        None => (format!("String '{}' not found in buffer.", query), false),
                    }
                }
            }
            PaletteAction::Theme(theme_name) => {
                if theme_name.is_empty() {
                    (
                        format!(
                            "Available colorschemes: {}",
                            Theme::all_names().join(", ")
                        ),
                        true,
                    )
                } else {
                    match Theme::from_input(&theme_name) {
                        Some(t) => {
                            editor.current_theme = t;
                            (format!("🎨 Colorscheme → {}", t.name()), true)
                        }
                        None => (
                            format!(
                                "Unknown colorscheme '{}'. Available: {}",
                                theme_name,
                                Theme::all_names().join(", ")
                            ),
                            false,
                        ),
                    }
                }
            }
            PaletteAction::Copy(range_opt) => {
                let text_to_copy = match range_opt {
                    None => editor.lines.join("\n"),
                    Some(range_str) => match Self::parse_line_range(&range_str, editor.lines.len())
                    {
                        Ok((start_idx, end_idx)) => editor.lines[start_idx..=end_idx].join("\n"),
                        Err(err_msg) => return (err_msg, false),
                    },
                };

                *clipboard = text_to_copy.clone();

                match system_clipboard.set_text(&text_to_copy) {
                    Ok(_) => ("Copied to clipboard & internal buffer.".to_string(), true),
                    Err(e) => (
                        format!("Copied internally (clipboard warning: {})", e),
                        false,
                    ),
                }
            }
            PaletteAction::Cut(range_str) => {
                if range_str.is_empty() {
                    return (
                        "Error: Specify a range (cut a-b) or 'cut all'.".to_string(),
                        false,
                    );
                }

                if range_str == "all" {
                    let grabbed = editor.lines.join("\n");
                    *clipboard = grabbed.clone();
                    let _ = system_clipboard.set_text(&grabbed);
                    let removed = editor.lines.len();
                    editor.lines.clear();
                    editor.lines.push(String::new());
                    editor.cursor.row = 0;
                    editor.cursor.col = 0;
                    editor.is_dirty = true;
                    return (format!("Cut all {} line(s) to clipboard.", removed), true);
                }

                let (start_idx, end_idx) =
                    match Self::parse_line_range(&range_str, editor.lines.len()) {
                        Ok((s, e)) => (s, e),
                        Err(err_msg) => return (err_msg, false),
                    };

                let grabbed = editor.lines[start_idx..=end_idx].join("\n");
                *clipboard = grabbed.clone();
                let _ = system_clipboard.set_text(&grabbed);

                match Self::delete_range(editor, start_idx + 1, end_idx + 1) {
                    Ok(removed) => (
                        format!(
                            "Cut {} line(s) (lines {}-{}) to clipboard.",
                            removed,
                            start_idx + 1,
                            end_idx + 1
                        ),
                        true,
                    ),
                    Err(err_msg) => (err_msg, false),
                }
            }
            PaletteAction::Delete(range_str) => {
                if range_str.is_empty() {
                    return (
                        "Error: Specify a range (del a-b) or 'del all'.".to_string(),
                        false,
                    );
                }

                if range_str == "all" {
                    let removed = editor.lines.len();
                    editor.lines.clear();
                    editor.lines.push(String::new());
                    editor.cursor.row = 0;
                    editor.cursor.col = 0;
                    editor.is_dirty = true;
                    return (format!("Deleted all {} line(s).", removed), true);
                }

                let (start_idx, end_idx) =
                    match Self::parse_line_range(&range_str, editor.lines.len()) {
                        Ok((s, e)) => (s, e),
                        Err(err_msg) => return (err_msg, false),
                    };

                match Self::delete_range(editor, start_idx + 1, end_idx + 1) {
                    Ok(removed) => (
                        format!(
                            "Deleted {} line(s) (lines {}-{}).",
                            removed,
                            start_idx + 1,
                            end_idx + 1
                        ),
                        true,
                    ),
                    Err(err_msg) => (err_msg, false),
                }
            }
            PaletteAction::Paste => {
                let clip_text = match system_clipboard.get_text() {
                    text if !text.is_empty() => text,
                    _ => clipboard.clone(),
                };
                let clip_text = clip_text.replace("\r\n", "\n");

                if clip_text.is_empty() {
                    return ("Clipboard is empty.".to_string(), false);
                }

                let clip_lines: Vec<String> = clip_text.split('\n').map(|s| s.to_string()).collect();
                let row = editor.cursor.row.min(editor.lines.len());
                if row < editor.lines.len() {
                    let current_line = &mut editor.lines[row];
                    let byte_idx = Editor::char_to_byte_idx(current_line, editor.cursor.col);
                    let remainder = current_line.split_off(byte_idx);

                    if clip_lines.len() == 1 {
                        current_line.push_str(&clip_lines[0]);
                        current_line.push_str(&remainder);
                        editor.cursor.col += clip_lines[0].chars().count();
                    } else {
                        let first_pasted = clip_lines[0].clone();
                        let last_pasted = clip_lines.last().unwrap().clone();

                        current_line.push_str(&first_pasted);

                        let mut new_lines = vec![current_line.clone()];
                        for middle_line in &clip_lines[1..clip_lines.len() - 1] {
                            new_lines.push(middle_line.clone());
                        }

                        let mut final_line = last_pasted.clone();
                        let last_pasted_len = last_pasted.chars().count();
                        final_line.push_str(&remainder);
                        new_lines.push(final_line);

                        editor.lines.splice(row..=row, new_lines);
                        editor.cursor.row += clip_lines.len() - 1;
                        editor.cursor.col = last_pasted_len;
                    }
                } else {
                    editor.lines.extend(clip_lines);
                }
                editor.is_dirty = true;
                ("Pasted at cursor position.".to_string(), true)
            }
            PaletteAction::PasteReplace {
                start_line,
                end_line,
                replacement,
            } => {
                if editor.lines.is_empty() {
                    return ("Editor buffer is empty.".to_string(), false);
                }
                let max_lines = editor.lines.len();
                if start_line == 0
                    || end_line == 0
                    || start_line > max_lines
                    || end_line > max_lines
                    || start_line > end_line
                {
                    return (
                        format!(
                            "Error: Invalid line range {}-{} for {}-line buffer.",
                            start_line, end_line, max_lines
                        ),
                        false,
                    );
                }

                let content = match replacement {
                    Some(code) => code,
                    None => {
                        let clip = system_clipboard.get_text();
                        if clip.is_empty() {
                            clipboard.clone()
                        } else {
                            clip
                        }
                    }
                };

                if content.is_empty() {
                    return ("Nothing to paste (clipboard is empty).".to_string(), false);
                }

                let content = content.replace("\r\n", "\n");
                let new_lines: Vec<String> = content.split('\n').map(str::to_string).collect();
                let added = new_lines.len();
                let removed = end_line - start_line + 1;
                let start_idx = start_line - 1;
                let end_idx = end_line - 1;

                editor.lines.splice(start_idx..=end_idx, new_lines);

                if editor.cursor.row > end_idx {
                    let net = added as isize - removed as isize;
                    editor.cursor.row = (editor.cursor.row as isize + net).max(0) as usize;
                } else if editor.cursor.row >= start_idx {
                    editor.cursor.row = start_idx;
                }
                editor.cursor.row = editor.cursor.row.min(editor.lines.len() - 1);
                editor.cursor.col = editor
                    .cursor
                    .col
                    .min(editor.lines[editor.cursor.row].chars().count());
                editor.is_dirty = true;

                (
                    format!(
                        "Pasted {} line(s) into lines {}-{} (replaced {}).",
                        added, start_line, end_line, removed
                    ),
                    true,
                )
            }
            PaletteAction::Info => {
                let info = format!(
                    "ELIDE Minimal Core\n\
                     Target File   : {}\n\
                     Total Lines   : {}\n\
                     Cursor Pos    : Row {}, Col {}\n\
                     Target OS/Arch: {} / {}",
                    editor.filename.as_deref().unwrap_or("[Untitled]"),
                    editor.lines.len(),
                    editor.cursor.row + 1,
                    editor.cursor.col + 1,
                    std::env::consts::OS,
                    std::env::consts::ARCH
                );
                (info, true)
            }
            PaletteAction::Help => (
                "ELIDE COMMANDS:\n\
                 - Alt+T                        : Toggle command/terminal palette\n\
                 - Alt+E                        : Toggle file tree\n\
                 - Alt+L                        : Toggle LSP diagnostics pane\n\
                 - Ctrl+S                       : Save current buffer\n\
                 - Ctrl+P                       : Quick file switcher (fuzzy)\n\
                 - Ctrl+Z / Ctrl+Y              : Undo / redo\n\
                 - Up / Down (in palette)       : Browse command history\n\
                 - :42 / goto 42 / g 42         : Jump to line\n\
                 - new <file> / code <file>     : Create or open a file\n\
                 - :w / save / -s [file]        : Save current buffer\n\
                 - wa / :wa / -sa               : Save all dirty buffers\n\
                 - :q! / q! / -l                : Quit without saving\n\
                 - tree / :tree / workspace     : Toggle file tree\n\
                 - colorscheme <name>           : Switch colorscheme (alias: theme <name>)\n\
                 - colorscheme                  : List available colorschemes\n\
                 - search <term> / / <term>     : Search in buffer\n\
                 - :funcs                       : List functions in buffer\n\
                 - copy [a-b]                   : Copy buffer or range to clipboard\n\
                 - cut a-b / cut all            : Cut lines a-b (or all) to clipboard\n\
                 - del a-b / del all            : Delete lines a-b (or all)\n\
                 - paste                        : Paste clipboard at cursor\n\
                 - paste a-b                    : Replace lines a-b with clipboard\n\
                 - paste a-b <code>             : Replace lines a-b with <code>\n\
                 - copy term / copy lsp         : Copy terminal history or LSP diagnostics\n\
                 - lsp <cmd>                    : Start LSP server\n\
                 - sh <cmd> / !# <cmd>          : Run shell command\n\
                 - acel <cmd> / /! <cmd>        : Run interactive command\n\
                 - -bro! / --im-*               : Recovery & easter egg commands"
                    .to_string(),
                true,
            ),
            PaletteAction::Funcs => {
                fn is_func_line(lang: &str, trimmed: &str) -> bool {
                    if trimmed.is_empty()
                        || trimmed.starts_with("//")
                        || trimmed.starts_with("--")
                        || trimmed.starts_with("/*")
                        || trimmed.starts_with('*')
                        || trimmed.starts_with('#')
                    {
                        return false;
                    }
                    match lang {
                        "rust" => {
                            trimmed.starts_with("fn ")
                                || trimmed.starts_with("pub fn ")
                                || trimmed.starts_with("async fn ")
                                || trimmed.starts_with("unsafe fn ")
                                || trimmed.starts_with("const fn ")
                                || trimmed.starts_with("default fn ")
                                || (trimmed.starts_with("extern ") && trimmed.contains(" fn "))
                        }
                        "ada" => {
                            let mut t = trimmed;
                            loop {
                                if let Some(rest) = t.strip_prefix("overriding ") {
                                    t = rest.trim_start();
                                } else if let Some(rest) = t.strip_prefix("not overriding ") {
                                    t = rest.trim_start();
                                } else {
                                    break;
                                }
                            }
                            t.starts_with("procedure ")
                                || t.starts_with("function ")
                                || t.starts_with("with procedure ")
                                || t.starts_with("with function ")
                        }
                        "python" => {
                            trimmed.starts_with("def ") || trimmed.starts_with("async def ")
                        }
                        "go" => trimmed.starts_with("func "),
                        "lua" => {
                            trimmed.starts_with("function ")
                                || trimmed.starts_with("local function ")
                        }
                        "ruby" => trimmed.starts_with("def "),
                        "kotlin" | "scala" => {
                            trimmed.starts_with("fun ") || trimmed.starts_with("def ")
                        }
                        "bash" => {
                            trimmed.starts_with("function ") || trimmed.ends_with("() {")
                        }
                        "c" | "cpp" | "csharp" | "java" | "javascript" | "typescript"
                        | "swift" | "zig" => {
                            let has_paren = trimmed.contains('(');
                            let ends_brace = trimmed.ends_with('{');
                            let is_control = trimmed.starts_with("if ")
                                || trimmed.starts_with("if(")
                                || trimmed.starts_with("for ")
                                || trimmed.starts_with("for(")
                                || trimmed.starts_with("while ")
                                || trimmed.starts_with("while(")
                                || trimmed.starts_with("switch ")
                                || trimmed.starts_with("switch(")
                                || trimmed.starts_with("catch ");
                            has_paren && ends_brace && !is_control
                        }
                        _ => trimmed.contains("fn ") || trimmed.contains("function "),
                    }
                }

                let lang = editor
                    .filename
                    .as_deref()
                    .map(crate::lsp::get_language_id)
                    .unwrap_or("plaintext");

                let funcs: Vec<String> = editor
                    .lines
                    .iter()
                    .enumerate()
                    .filter_map(|(i, l)| {
                        let t = l.trim();
                        if !is_func_line(lang, t) {
                            return None;
                        }
                        let display = t
                            .trim_end_matches('{')
                            .trim_end_matches(';')
                            .trim_end_matches(" is")
                            .trim();
                        Some(format!("L{}: {}", i + 1, display))
                    })
                    .collect();

                if funcs.is_empty() {
                    ("No functions found in current buffer.".to_string(), true)
                } else {
                    (format!("Functions:\n{}", funcs.join("\n")), true)
                }
            }
            PaletteAction::Joke(joke) => {
                let responses = match joke.as_str() {
                    "--im-stuck" => vec![
                        "Explain the problem to a rubber duck. It might actually work!",
                        "Start with the error message. The compiler is trying to tell you something!",
                        "Reduce the problem to a minimal reproducible example. Less code, fewer mysteries.",
                        "Check your assumptions, inspect the logs, and trace the data flow.",
                        "Try taking a short break. Your brain might find the answer after a restart.",
                        "Don't rewrite the entire project just because one function misbehaves!",
                    ],
                    "--im-bored" => vec![
                        "Bored? Build something ridiculous. A calculator for ducks, perhaps?",
                        "Try a programming language you've never used. Ada? Rust? Something unusual?",
                        "Find that messy file you've been avoiding. I know you know which one.",
                        "Type -bro! for a game recommendation.",
                        "Challenge yourself to implement a small utility without external dependencies.",
                    ],
                    "--im-hungry" => vec![
                        "FF Soup (4 servings): Broth from rotisserie chicken bones, leftover chicken, 1/3 can Spam, dried veggies, seasonings, and 4 beaten eggs stirred into ribbons.",
                        "La Económica: Ketchup on tortillas, 2/3 can Spam, and cheese, crisped up in a pan with a little margarine.",
                        "Use 1/3 can Spam for FF Soup and 2/3 can for La Económica. One can, two meals.",
                    ],
                    "--im-tired" => vec![
                        "Save your work, commit your changes, and call it a day.",
                        "Your brain isn't a server with infinite uptime. Schedule some maintenance.",
                        "The bug will still be there tomorrow. Unfortunately.",
                        "Close the editor when you need to. Your project isn't going anywhere.",
                    ],
                    "--im-stressed" => vec![
                        "Pause for a moment. Take a few slow breaths.",
                        "One problem at a time. You don't have to defeat the entire codebase today.",
                        "Save your progress and step away from the screen for a little while.",
                        "You are allowed to take a break.",
                    ],
                    "--im-burntout" => vec![
                        "You've been working hard. Give yourself permission to stop for today.",
                        "No commits, no deadlines, no optimization. Just take a proper break.",
                        "Step away from the project and do something you enjoy.",
                    ],
                    "--im-confused" => vec![
                        "Identify the inputs, follow the data, and inspect the outputs.",
                        "Draw the logic on paper. A diagram can save hours of guessing.",
                        "Break the problem into smaller pieces. You don't need to understand everything at once.",
                        "Confusion is not failure. It's a sign there's something new to understand.",
                    ],
                    "--im-angry" => vec![
                        "Keyboard down. Take a breath. We're debugging software, not fighting a final boss.",
                        "Save your work before doing anything else.",
                        "Step away for a moment. Debugging while frustrated rarely helps.",
                    ],
                    "--im-lonely" => vec![
                        "Message a friend or talk to someone you trust.",
                        "Take a break from coding and spend some time with people you enjoy being around.",
                        "Share something you've built with someone.",
                    ],
                    _ => vec![
                        "Every developer has rough days. Keep going at your own pace!",
                        "Save your work. Drink some water. And please stop fighting the compiler.",
                        "Remember to take care of yourself alongside your projects.",
                        "Touch some grass motherfucker",
                    ],
                };

                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as usize;

                (responses[now % responses.len()].to_string(), true)
            }
            PaletteAction::Bro => {
                let recommendations = [
                    "Game Rec: Minecraft (Sandbox / Build & Relax)",
                    "Game Rec: Touhou Project (Bullet Hell / STG)",
                    "Game Rec: Terraria (Sandbox / Adventure / Exploration)",
                    "Game Rec: Stardew Valley (Farming / Relaxation)",
                    "Game Rec: Celeste (Platformer / Precision)",
                    "Game Rec: Portal 2 (Puzzle / Problem Solving)",
                    "Game Rec: Slay the Spire (Deckbuilding / Strategy)",
                    "Game Rec: Chess (Strategy / Mind Workout)",
                    "Mind Rec: Solve a small puzzle or riddle.",
                    "Creative Rec: Draw something without worrying about perfection.",
                    "Sleep (The Ultimate Recovery Meta)",
                ];

                let quests = [
                    "Side Quest: Drink a glass of water.",
                    "Side Quest: Stretch your back, neck, and wrists gently.",
                    "Side Quest: Rest your eyes by looking away from the screen.",
                    "Side Quest: Look at the sky for at least 3 minutes.",
                    "Side Quest: Clear some space on your desk.",
                    "Side Quest: Close unnecessary browser tabs.",
                    "Side Quest: Write one TODO for your next coding session.",
                ];

                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as usize;

                let chosen_game = recommendations[now % recommendations.len()];
                let chosen_quest = quests[(now / 7) % quests.len()];

                (
                    format!(
                        "[ELIDE BRO! RECOVERY STATION]\n\n- {}\n- {}\n\nPick something fun and take a breather.",
                        chosen_game, chosen_quest
                    ),
                    true,
                )
            }
            PaletteAction::RunBash(cmd) => match process::run_bash_cmd(&cmd).await {
                Ok(res) => (res.output, res.success),
                Err(e) => (format!("Bash Error: {}", e), false),
            },
            PaletteAction::SaveAll
            | PaletteAction::Quit
            | PaletteAction::CopyTerm
            | PaletteAction::CopyLsp
            | PaletteAction::New(_)
            | PaletteAction::Code(_)
            | PaletteAction::Switch(_)
            | PaletteAction::Tree => ("Handled".to_string(), true),
            PaletteAction::SetLsp(cmd) => {
                if cmd.is_empty() {
                    (
                        "Specify an LSP command (e.g. lsp rust-analyzer).".to_string(),
                        false,
                    )
                } else {
                    (format!("Starting LSP: {}", cmd), true)
                }
            }
            PaletteAction::Acel(cmd) => {
                if cmd.is_empty() {
                    (
                        "Error: Specify a command to run (e.g. acel cargo check or /! cargo check)."
                            .to_string(),
                        false,
                    )
                } else {
                    match process::run_interactive_cmd(&cmd).await {
                        Ok(_) => (format!("Returned from acel: {}", cmd), true),
                        Err(e) => (format!("Failed to launch acel app: {}", e), false),
                    }
                }
            }
            PaletteAction::UnknownCommand(cmd) => (format!("tf is {}", cmd), false),
            PaletteAction::Empty => ("Type something.".to_string(), true),
        }
    }
}