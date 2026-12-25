// src/palette.rs
use crate::colors::Theme;
use crate::editor::{Editor, SystemClipboard};
use crate::process;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum PaletteAction {
    Save(Option<String>),
    SaveAll,
    Quit,
    Discard,                 // ← quit + clear recovery (explicit)
    Info,
    Help(Option<String>),    // ← None = list, Some(name) = per-command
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
        // help <name> → per-command help modal
        if let Some(arg) = trimmed.strip_prefix("help ") {
            let arg = arg.trim().trim_matches('"').trim_matches('\'');
            if !arg.is_empty() {
                return PaletteAction::Help(Some(arg.to_string()));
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
            // Quit — preserves recovery so unsaved work comes back next open.
            "-l" | ":q!" | "q!" | "quit!" | ":q" | "q" => return PaletteAction::Quit,
            // Discard — explicit "I mean it": clears recovery, then quit.
            ":discard" | "discard" | "q!!" | ":q!!" => return PaletteAction::Discard,
            "-i" | "--info" | "info" => return PaletteAction::Info,
            "-h" | "-?" | "--help" | "help" | "?" | ":help" | ":h" => {
                return PaletteAction::Help(None)
            }
            "-bro!" | "bro" | "-bro" => return PaletteAction::Bro,
            ":funcs" => return PaletteAction::Funcs,
            "copy" | "\"+y" => return PaletteAction::Copy(None),
            "copy term" | "copy log" => return PaletteAction::CopyTerm,
            "copy lsp" => return PaletteAction::CopyLsp,
            "paste" | "\"+p" => return PaletteAction::Paste,
            "cut" | ":cut" => return PaletteAction::Cut(String::new()),
            "del" | ":del" => return PaletteAction::Delete(String::new()),
            "tree" | "workspace" | ":tree" | ":files" => return PaletteAction::Tree,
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
            // Help is intercepted by main.rs and opens the modal window.
            // This arm only runs if execute_action is called directly
            // (tests, future code).
            PaletteAction::Help(_) => ("See the help modal.".to_string(), true),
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
                    // --im-hungry shows food ideas from every cuisine.
                    "--im-hungry" => vec![
                        // Vietnamese
                        "Trung Hap Hanh La (4 servings, 8 min): Steamed savory egg custard with 1/3 pack eggs, fish sauce, pepper, and 1/3 bunch scallions.",
                        "Mi Tom Trung (6 min): Instant noodles in sour-spicy broth with 2/3 pack eggs poached soft, 1/3 bunch scallions, chili, and lime.",
                        "Dau Hu Sot Ca Chua (10 min): Cheap fried tofu simmered in crushed tomato, fish sauce, and 1/3 bunch scallions over hot rice.",
                        // English / Western
                        "Scallion Egg Drop Soup (4 servings, 6 min): Simmered broth with 1/3 pack beaten eggs swirled into ribbons and 1/3 bunch scallions.",
                        "Crispy Ramen Omelet (8 min): Drained instant noodles tossed with seasoning, 2/3 pack eggs, and 1/3 bunch scallions, pan-fried golden.",
                        "Charred Scallion Toast (5 min): 1/3 bunch scallions seared in oil with salt and pepper on cheap toasted bread.",
                        // Japanese
                        "Tamago-toji Soup (4 servings, 6 min): Light soy-dashi broth thickened with 1/3 pack softly ribboned eggs and 1/3 bunch negi scallions.",
                        "Tsukimi Ramen (6 min): Instant ramen in hot broth topped with 2/3 pack soft-poached eggs and 2/3 bunch sliced negi scallions.",
                        "Negi Dare Rice (3 min): 1/3 bunch minced negi mixed with shoyu and oil over hot plain rice.",
                        "Natto Gohan (2 min): 1 mini box natto whipped with its tare and karashi packets over hot rice with negi.",
                        // Indian
                        "Anda Bhurji (4 servings, 8 min): Spiced scrambled eggs cooked with 1/3 pack eggs, chili, turmeric, and 1/3 bunch spring onions.",
                        "Egg Masala Maggi (10 min): Masala instant noodles tossed with 2/3 pack scrambled eggs, packet spice, and 1/3 bunch spring onions.",
                        "Spring Onion Besan Chilla (8 min): Thin chickpea-flour crepe mixed with 1/3 bunch spring onions, turmeric, and chili.",
                        "Tip: try '--vi' / '--en' / '--ja' / '--in' for one cuisine at a time.",
                    ],
                    // ── Recipe easter eggs (per cuisine) ──
                    "--vi" => vec![
                        "Trung Hap Hanh La (4 servings, 8 min): Steamed savory egg custard with 1/3 pack eggs, fish sauce, pepper, and 1/3 bunch scallions.",
                        "Mi Tom Trung (6 min): Instant noodles in sour-spicy broth with 2/3 pack eggs poached soft, 1/3 bunch scallions, chili, and lime.",
                        "Dau Hu Sot Ca Chua (10 min): Cheap fried tofu simmered in crushed tomato, fish sauce, and 1/3 bunch scallions over hot rice.",
                        "Use 1/3 eggs for Trung Hap Hanh La and 2/3 for Mi Tom Trung; split scallions 1/3 each across all three dishes.",
                    ],
                    "--en" => vec![
                        "Scallion Egg Drop Soup (4 servings, 6 min): Simmered broth with 1/3 pack beaten eggs swirled into ribbons and 1/3 bunch scallions.",
                        "Crispy Ramen Omelet (8 min): Drained instant noodles tossed with seasoning, 2/3 pack eggs, and 1/3 bunch scallions, pan-fried golden.",
                        "Charred Scallion Toast (5 min): 1/3 bunch scallions seared in oil with salt and pepper on cheap toasted bread.",
                        "Use 1/3 eggs for Scallion Egg Drop Soup and 2/3 for Crispy Ramen Omelet; split scallions 1/3 each across all three dishes.",
                    ],
                    "--ja" => vec![
                        "Tamago-toji Soup (4 servings, 6 min): Light soy-dashi broth thickened with 1/3 pack softly ribboned eggs and 1/3 bunch negi scallions.",
                        "Tsukimi Ramen (6 min): Instant ramen in hot broth topped with 2/3 pack soft-poached eggs and 2/3 bunch sliced negi scallions.",
                        "Negi Dare Rice (3 min): 1/3 bunch minced negi mixed with shoyu and oil over hot plain rice.",
                        "Natto Gohan (2 min): 1 mini box natto whipped with its tare and karashi packets over hot rice with negi.",
                        "Use 1/3 eggs for Tamago-toji Soup and 2/3 for Tsukimi Ramen; split negi 1/3 each across the first three dishes; use 1 of 3 natto boxes per bowl.",
                    ],
                    "--in" => vec![
                        "Anda Bhurji (4 servings, 8 min): Spiced scrambled eggs cooked with 1/3 pack eggs, chili, turmeric, and 1/3 bunch spring onions.",
                        "Egg Masala Maggi (10 min): Masala instant noodles tossed with 2/3 pack scrambled eggs, packet spice, and 1/3 bunch spring onions.",
                        "Spring Onion Besan Chilla (8 min): Thin chickpea-flour crepe mixed with 1/3 bunch spring onions, turmeric, and chili.",
                        "Use 1/3 eggs for Anda Bhurji and 2/3 for Egg Masala Maggi; split spring onions 1/3 each across all three dishes.",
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
            | PaletteAction::Discard             // ← NEW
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

// ==========================================
// FRIENDLY COMMAND HELP (for the help modal)
// ==========================================

struct CmdDoc {
    name: &'static str,
    aliases: &'static [&'static str],
    lines: &'static [&'static str],
}

const CMD_DOCS: &[CmdDoc] = &[
    CmdDoc {
        name: "copy",
        aliases: &["copy", "\"+y"],
        lines: &[
            "Put text on your clipboard.",
            "",
            "WHAT IT DOES",
            "  Copy takes some words from your file and puts them on a",
            "  little invisible shelf called the clipboard. Later you",
            "  can bring them back with 'paste'.",
            "",
            "HOW TO USE IT",
            "  copy         copy the whole file",
            "  copy 5       copy just line 5",
            "  copy 5-10    copy lines 5 through 10",
            "",
            "EXAMPLE",
            "  Want lines 3-7 for later? Type 'copy 3-7'.",
            "  Now they're on the shelf. Use 'paste' to bring them back.",
        ],
    },
    CmdDoc {
        name: "cut",
        aliases: &["cut", ":cut"],
        lines: &[
            "Copy text AND remove it. Like 'move' for words.",
            "",
            "WHAT IT DOES",
            "  Cut is copy + delete together. The text lands on the shelf",
            "  and the original disappears. Use it to move things around.",
            "",
            "HOW TO USE IT",
            "  cut 5-10     cut lines 5 through 10",
            "  cut 5        cut just line 5",
            "  cut all      cut the whole file",
            "",
            "EXAMPLE",
            "  Moving lines 2-4 to the end? 'cut 2-4' removes them,",
            "  then 'paste' puts them wherever you are.",
        ],
    },
    CmdDoc {
        name: "del",
        aliases: &["del", ":del"],
        lines: &[
            "Delete lines from your file. Poof, gone.",
            "",
            "WHAT IT DOES",
            "  Deletes lines without copying them anywhere. Just removes",
            "  them. No take-backs (unless you undo with Ctrl+Z).",
            "",
            "HOW TO USE IT",
            "  del 5        delete just line 5",
            "  del 5-10     delete lines 5 through 10",
            "  del all      delete everything (leaves one empty line)",
            "",
            "EXAMPLE",
            "  Want to start fresh? 'del all' clears the whole file.",
        ],
    },
    CmdDoc {
        name: "paste",
        aliases: &["paste", "\"+p"],
        lines: &[
            "Bring words off the clipboard into your file.",
            "",
            "WHAT IT DOES",
            "  Paste takes whatever is on the clipboard (the shelf) and",
            "  puts it into your file at the cursor.",
            "",
            "HOW TO USE IT",
            "  paste               insert clipboard at cursor",
            "  paste 5-10          replace lines 5-10 with clipboard",
            "  paste 5-10 <code>   replace lines 5-10 with <code>",
            "",
            "EXAMPLE",
            "  Replace lines 1-3 with a single line? 'paste 1-3 <hello>'.",
            "  (The angle brackets mark the text so spaces work.)",
        ],
    },
    CmdDoc {
        name: "save",
        aliases: &["save", ":w", "-s", "--save"],
        lines: &[
            "Save your work to disk so you don't lose it.",
            "",
            "WHAT IT DOES",
            "  Writes your current file back to disk. If you don't save,",
            "  changes stay in memory — auto-saved on file switch, and",
            "  always preserved across quit via the recovery snapshot.",
            "",
            "HOW TO USE IT",
            "  :w              save the current file",
            "  :w newname.rs   save as a different file",
            "  Ctrl+S          same as :w (keybind, faster)",
            "",
            "EXAMPLE",
            "  Just hit Ctrl+S. That's it.",
        ],
    },
    CmdDoc {
        name: "save-all",
        aliases: &["wa", ":wa", "-sa", "--save-all"],
        lines: &[
            "Save every file you've changed, all at once.",
            "",
            "WHAT IT DOES",
            "  Goes through all your open buffers and writes out the ones",
            "  that have unsaved changes. Files you haven't touched are",
            "  skipped.",
            "",
            "HOW TO USE IT",
            "  wa             save all dirty buffers",
            "  :wa            same",
            "",
            "EXAMPLE",
            "  Edited three files? 'wa' saves them all in one go.",
        ],
    },
    CmdDoc {
        name: "quit",
        aliases: &["quit", ":q!", "q!", "-l", "quit!", ":q", "q"],
        lines: &[
            "Quit ELIDE. Unsaved work is preserved in a snapshot.",
            "",
            "WHAT IT DOES",
            "  Quits the editor. If the current file has unsaved changes,",
            "  they're written to a recovery snapshot. Next time you open",
            "  that file, you'll see a '♻ Recovered' message and your",
            "  edits are back — nothing is lost by quitting.",
            "",
            "HOW TO USE IT",
            "  q / :q / :q! / q!  quit (recovery snapshot preserved)",
            "  :discard / q!!     quit and discard (clears recovery)",
            "  :w then q          save to disk, then quit",
            "",
            "EXAMPLE",
            "  Made edits, forgot to save, quit anyway? Reopen the file",
            "  and your work is still there — recovered from the snapshot.",
        ],
    },
    CmdDoc {
        name: "discard",
        aliases: &["discard", ":discard", "q!!", ":q!!"],
        lines: &[
            "Quit AND throw away unsaved changes.",
            "",
            "WHAT IT DOES",
            "  Same as 'q' but also clears the recovery snapshot. Use",
            "  this when you want to abort edits and go back to what's",
            "  on disk.",
            "",
            "HOW TO USE IT",
            "  :discard      quit, discard recovery",
            "  q!!           same",
            "",
            "EXAMPLE",
            "  Made a mess of things and want to start over from disk?",
            "  ':discard' — next open shows the disk version, no recovery.",
        ],
    },
    CmdDoc {
        name: "goto",
        aliases: &["goto", "g"],
        lines: &[
            "Jump straight to a specific line in your file.",
            "",
            "WHAT IT DOES",
            "  Moves the cursor to the line number you give it. Great",
            "  for chasing down compiler errors — they always tell you",
            "  the line.",
            "",
            "HOW TO USE IT",
            "  :42            jump to line 42 (shortcut)",
            "  goto 42        jump to line 42",
            "  g 42           same",
            "",
            "EXAMPLE",
            "  Compiler says 'src/main.rs:145'. Type ':145'. Boom,",
            "  you're there.",
        ],
    },
    CmdDoc {
        name: "new",
        aliases: &["new"],
        lines: &[
            "Make a brand-new empty file.",
            "",
            "WHAT IT DOES",
            "  Creates a new file and opens it. If a file with that name",
            "  already exists, it opens that instead (like 'code').",
            "",
            "HOW TO USE IT",
            "  new hello.rs   create hello.rs and open it",
            "  new notes.txt  create notes.txt",
            "",
            "EXAMPLE",
            "  Starting a new project? 'new main.rs' starts you off.",
        ],
    },
    CmdDoc {
        name: "code",
        aliases: &["code", "switch"],
        lines: &[
            "Open a file (existing or new).",
            "",
            "WHAT IT DOES",
            "  Loads a file into the editor. If it's already open, you",
            "  switch back to it — your cursor position is preserved",
            "  in the buffer cache.",
            "",
            "HOW TO USE IT",
            "  code main.rs         open main.rs",
            "  code src/lib.rs      open src/lib.rs",
            "  switch main.rs       same as code",
            "",
            "EXAMPLE",
            "  Bouncing between 'main.rs' and 'lib.rs'?",
            "  'code main.rs', then 'code lib.rs'. Or Ctrl+P for fuzzy.",
        ],
    },
    CmdDoc {
        name: "search",
        aliases: &["search", "/"],
        lines: &[
            "Find text in your file.",
            "",
            "WHAT IT DOES",
            "  Looks for the exact text you type — case-sensitive — and",
            "  jumps the cursor to the first matching line.",
            "",
            "HOW TO USE IT",
            "  search hello    find 'hello'",
            "  / hello         same",
            "",
            "EXAMPLE",
            "  Looking for a function? 'search parse_file'.",
        ],
    },
    CmdDoc {
        name: "tree",
        aliases: &["tree", "workspace", ":tree", ":files"],
        lines: &[
            "Open or close the file tree on the left side.",
            "",
            "WHAT IT DOES",
            "  Toggles the file tree sidebar. In the tree you can:",
            "    Up/Down   move around",
            "    Enter     open a file, or expand a folder",
            "    Backspace go up to the parent folder",
            "",
            "HOW TO USE IT",
            "  tree           toggle the tree",
            "  Alt+E          same (keybind)",
            "",
            "EXAMPLE",
            "  Can't see your files? 'tree' opens the sidebar.",
        ],
    },
    CmdDoc {
        name: "colorscheme",
        aliases: &["colorscheme", "theme", ":colorscheme", ":theme"],
        lines: &[
            "Change the colors of the whole app.",
            "",
            "WHAT IT DOES",
            "  Switches between built-in palettes. Each palette changes",
            "  the background, text, syntax colors, and everything else.",
            "",
            "HOW TO USE IT",
            "  colorscheme                   list all available",
            "  colorscheme stillness         switch to Stillness",
            "  colorscheme hakugyokurou      switch to Hakugyokurou",
            "",
            "EXAMPLE",
            "  Too bright? 'colorscheme stillness' for a calmer palette.",
        ],
    },
    CmdDoc {
        name: "funcs",
        aliases: &[":funcs"],
        lines: &[
            "List every function in your current file.",
            "",
            "WHAT IT DOES",
            "  Scans the file and shows every function (or procedure,",
            "  for Ada). Language-aware — works for Rust, Python, Go,",
            "  Ada, and a few others.",
            "",
            "HOW TO USE IT",
            "  :funcs         show the list",
            "",
            "EXAMPLE",
            "  Want a map of your code? ':funcs' gives you one.",
        ],
    },
    CmdDoc {
        name: "lsp",
        aliases: &["lsp"],
        lines: &[
            "Start a language server for smart IDE features.",
            "",
            "WHAT IT DOES",
            "  Spawns an LSP server — a helper process that reads your",
            "  code and reports errors, warnings, and hints. ELIDE shows",
            "  them in the LSP pane (Alt+L).",
            "",
            "HOW TO USE IT",
            "  lsp rust-analyzer    Rust",
            "  lsp pylsp            Python",
            "  lsp gopls            Go",
            "",
            "EXAMPLE",
            "  Writing Rust? 'lsp rust-analyzer' and errors show up as",
            "  you type.",
        ],
    },
    CmdDoc {
        name: "sh",
        aliases: &["sh", "!#"],
        lines: &[
            "Run a shell command and show the output.",
            "",
            "WHAT IT DOES",
            "  Runs your command through the system shell, captures",
            "  stdout and stderr, and prints them to the terminal pane.",
            "  Great for build/test commands.",
            "",
            "HOW TO USE IT",
            "  sh cargo check        run cargo check",
            "  sh ls -la             list files",
            "  !# cargo test         same as sh",
            "",
            "EXAMPLE",
            "  Want to test your code? 'sh cargo test'.",
        ],
    },
    CmdDoc {
        name: "acel",
        aliases: &["acel", "/!"],
        lines: &[
            "Run an interactive command inside ELIDE.",
            "",
            "WHAT IT DOES",
            "  Pauses the TUI, runs your command with full terminal",
            "  access (for things like vim, htop, python REPL), then",
            "  restores ELIDE when you press Enter to come back.",
            "",
            "HOW TO USE IT",
            "  acel htop        run htop interactively",
            "  acel vim foo.rs  edit with vim",
            "  acel python      open a Python REPL",
            "",
            "EXAMPLE",
            "  Need htop for a sec? 'acel htop'. Press Enter when done.",
        ],
    },
    CmdDoc {
        name: "copy-term",
        aliases: &["copy term", "copy log"],
        lines: &[
            "Copy the terminal output to your clipboard.",
            "",
            "WHAT IT DOES",
            "  Grabs everything in the terminal pane — all the command",
            "  outputs you've seen — and puts it on the clipboard.",
            "",
            "HOW TO USE IT",
            "  copy term      copy the full terminal history",
            "",
            "EXAMPLE",
            "  Want to share build errors? 'copy term' then paste.",
        ],
    },
    CmdDoc {
        name: "copy-lsp",
        aliases: &["copy lsp"],
        lines: &[
            "Copy the LSP diagnostics to your clipboard.",
            "",
            "WHAT IT DOES",
            "  Grabs all the current errors/warnings from the LSP pane",
            "  and puts them on the clipboard, one per line.",
            "",
            "HOW TO USE IT",
            "  copy lsp       copy all diagnostics",
            "",
            "EXAMPLE",
            "  Ask a friend for help? 'copy lsp' then paste the errors.",
        ],
    },
    CmdDoc {
        name: "info",
        aliases: &["info", "-i", "--info"],
        lines: &[
            "Show information about your current file.",
            "",
            "WHAT IT DOES",
            "  Prints file name, line count, cursor position, and OS.",
            "  Handy when you want a quick overview.",
            "",
            "HOW TO USE IT",
            "  info           show file info",
            "  -i             same",
            "",
            "EXAMPLE",
            "  'How many lines is this file?' — 'info' tells you.",
        ],
    },
    CmdDoc {
        name: "help",
        aliases: &["help", "?", "-h", "-?", "--help", ":help", ":h"],
        lines: &[
            "Show the help modal.",
            "",
            "WHAT IT DOES",
            "  Without arguments, shows a list of every command and",
            "  keybind. With a command name, shows a friendly detailed",
            "  explanation of that specific command.",
            "",
            "HOW TO USE IT",
            "  help             list all commands",
            "  help copy        detailed help for 'copy'",
            "  help paste       detailed help for 'paste'",
            "",
            "EXAMPLE",
            "  Forgot how paste works? 'help paste'.",
        ],
    },
    CmdDoc {
        name: "bro",
        aliases: &["bro", "-bro!", "-bro"],
        lines: &[
            "Recovery station — a game recommendation and a break idea.",
            "",
            "WHAT IT DOES",
            "  Randomly picks a game to relax with and a small self-care",
            "  task (drink water, stretch, look at the sky). For when",
            "  you're stuck and need to step away.",
            "",
            "HOW TO USE IT",
            "  bro            pick a game and a quest",
            "",
            "EXAMPLE",
            "  Nothing's compiling? 'bro'. Take five.",
        ],
    },
    CmdDoc {
        name: "--im-*",
        aliases: &[
            "--im-stuck", "--im-bored", "--im-tired", "--im-stressed",
            "--im-burntout", "--im-confused", "--im-angry", "--im-lonely",
        ],
        lines: &[
            "Gentle advice from ELIDE, tailored to how you're feeling.",
            "",
            "WHAT IT DOES",
            "  Each --im-* command gives you a short supportive message.",
            "  For rough days, tired sessions, or when you just need to",
            "  hear it's okay to take a break.",
            "",
            "HOW TO USE IT",
            "  --im-stuck      advice when stuck on a bug",
            "  --im-tired      reminder to take a break",
            "  --im-stressed   breathing exercises",
            "  --im-burntout   permission to stop for today",
            "  --im-confused   step-by-step debugging tips",
            "  --im-angry      calm down advice",
            "  --im-lonely     talk to someone advice",
            "  --im-bored      'try something new' ideas",
            "  --im-hungry     food ideas (all cuisines — see 'help --vi' etc.)",
            "",
            "EXAMPLE",
            "  Rough day? '--im-tired'.",
        ],
    },
    CmdDoc {
        name: "--im-hungry",
        aliases: &["--im-hungry"],
        lines: &[
            "Food ideas from every cuisine — recipes using basic ingredients.",
            "",
            "WHAT IT DOES",
            "  Shows a random dish from the combined recipe pool: eggs,",
            "  instant noodles, scallions, plus a couple of staples.",
            "  Each recipe says the time and the servings.",
            "",
            "HOW TO USE IT",
            "  --im-hungry       random dish from all cuisines",
            "  --vi              just Vietnamese dishes",
            "  --en              just English/Western dishes",
            "  --ja              just Japanese dishes",
            "  --in              just Indian dishes",
            "",
            "EXAMPLE",
            "  Don't know what to cook? '--im-hungry' picks one.",
        ],
    },
    CmdDoc {
        name: "recipes",
        aliases: &["--vi", "--en", "--ja", "--in"],
        lines: &[
            "Cheap recipe ideas from different cultures.",
            "",
            "WHAT IT DOES",
            "  Each --xx code gives you 3-4 dishes using the same basic",
            "  ingredients (eggs, instant noodles, scallions) so you can",
            "  buy once and cook different meals.",
            "",
            "HOW TO USE IT",
            "  --vi      Vietnamese dishes (Trung Hap Hanh La, Mi Tom Trung, …)",
            "  --en      English / Western (Scallion Egg Drop Soup, …)",
            "  --ja      Japanese (Tamago-toji Soup, Tsukimi Ramen, Natto Gohan)",
            "  --in      Indian (Anda Bhurji, Egg Masala Maggi, Besan Chilla)",
            "  --im-hungry  all of the above, one random pick",
            "",
            "EXAMPLE",
            "  What's for dinner? '--ja' shows Japanese options.",
        ],
    },
];

/// Look up a command's help lines by name or alias. Falls back to an
/// "I don't know" message for unknown names.
pub fn command_help_lines(name: &str) -> Vec<String> {
    let low = name.trim().to_lowercase();
    for doc in CMD_DOCS {
        if doc.aliases.iter().any(|a| a.eq_ignore_ascii_case(&low)) {
            let mut out = Vec::with_capacity(doc.lines.len() + 4);
            out.push(format!("{} — see below for details.", doc.name));
            out.push(String::new());
            out.extend(doc.lines.iter().map(|s| s.to_string()));
            out.push(String::new());
            out.push("Esc to close · Alt+T then 'help' for the full list.".to_string());
            return out;
        }
    }
    vec![
        format!("I don't know '{}'.", name),
        String::new(),
        "Type 'help' to see all commands.".to_string(),
        "Try 'help copy', 'help paste', 'help search' for examples.".to_string(),
    ]
}

/// The full list shown when the user types `help` with no argument.
pub fn help_list_lines() -> Vec<String> {
    vec![
        "COMMANDS".to_string(),
        "  save / :w / -s               Save current file".to_string(),
        "  wa / :wa / -sa               Save all dirty files".to_string(),
        "  q / :q / :q! / q! / -l       Quit (unsaved work preserved)".to_string(),
        "  :discard / q!!               Quit and discard unsaved work".to_string(),
        "  :42 / goto / g <n>           Jump to line n".to_string(),
        "  new <file>                   Create or open file".to_string(),
        "  code / switch <file>         Open file".to_string(),
        "  search / / <term>            Find text".to_string(),
        "  tree / :tree                 Toggle file tree".to_string(),
        "  colorscheme <name>           Switch theme".to_string(),
        "  :funcs                       List functions".to_string(),
        "  copy [a-b]                   Copy to clipboard".to_string(),
        "  cut a-b / all                Cut to clipboard".to_string(),
        "  del a-b / all                Delete lines".to_string(),
        "  paste [a-b]                  Paste or replace".to_string(),
        "  paste a-b <code>             Replace lines with code".to_string(),
        "  copy term / copy lsp         Copy terminal or LSP".to_string(),
        "  lsp <cmd>                    Start LSP server".to_string(),
        "  sh / !# <cmd>                Run shell command".to_string(),
        "  acel / /! <cmd>              Run interactive command".to_string(),
        "  info / -i                    File info".to_string(),
        "  help                         This list".to_string(),
        "  bro                          Recovery advice".to_string(),
        "  --im-*                       Support + recipes (--im-hungry = food)".to_string(),
        "  --vi / --en / --ja / --in    Recipes by cuisine".to_string(),
        String::new(),
        "KEYBINDS".to_string(),
        "  Alt+T                        Toggle palette".to_string(),
        "  Alt+E                        Toggle file tree".to_string(),
        "  Alt+L                        Toggle LSP pane".to_string(),
        "  Ctrl+S                       Save current file".to_string(),
        "  Ctrl+P                       Quick file switcher".to_string(),
        "  Ctrl+Z / Ctrl+Y              Undo / redo".to_string(),
        "  Shift+Up / Shift+Down        Command history".to_string(),
        "  End                          Jump to newest command".to_string(),
        "  PageUp / PageDown            Scroll terminal".to_string(),
        "  Esc                          Close this overlay".to_string(),
        String::new(),
        "Type 'help <command>' for details — e.g. 'help copy', 'help paste', 'help search'.".to_string(),
    ]
}