// src/palette.rs
use crate::colors::Theme;
use crate::editor::{Editor, SystemClipboard};
use crate::process;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum PaletteAction {
    Save(Option<String>),
    SaveAll,
    Quit,
    SaveAndQuit,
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
    CopyTerm,
    CopyLsp,
    Paste,
    PasteReplace {
        start_line: usize,
        end_line: usize,
        replacement: String,
    },
    Search(String),
    Theme(String),
}

pub struct Palette {
    pub input_buffer: String,
    pub is_active: bool,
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
        }
    }

    fn extract_arg(cmd: &str, prefix: &str) -> String {
        cmd[prefix.len()..]
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string()
    }

    pub fn parse_command(&self, _current_file: Option<&str>) -> PaletteAction {
        let trimmed = self.input_buffer.trim();
        if trimmed.is_empty() {
            return PaletteAction::Empty;
        }

        if let Some(rest) = trimmed.strip_prefix("paste ") {
            if let Some((range_part, code_part)) = rest.split_once(" to ") {
                let parts: Vec<&str> = range_part.trim().split('-').map(str::trim).collect();
                if parts.len() == 2 {
                    if let (Ok(s), Ok(e)) = (parts[0].parse::<usize>(), parts[1].parse::<usize>()) {
                        return PaletteAction::PasteReplace {
                            start_line: s,
                            end_line: e,
                            replacement: code_part.to_string(),
                        };
                    }
                }
                return PaletteAction::UnknownCommand(trimmed.to_string());
            }
        }

        match trimmed {
            "-s" | "--save" | "save" | ":w" => return PaletteAction::Save(None),
            "-sa" | "--save-all" | "wa" | ":wa" => return PaletteAction::SaveAll,
            "-l" | ":q!" | "q!" | "quit!" => return PaletteAction::Quit,
            "-sl" | ":wq" | "wq" => return PaletteAction::SaveAndQuit,
            "-i" | "--info" | "info" => return PaletteAction::Info,
            "-h" | "-?" | "--help" | "help" | "?" => return PaletteAction::Help,
            "-bro!" | "bro" | "-bro" => return PaletteAction::Bro,
            ":funcs" => return PaletteAction::Funcs,
            "copy" | "\"+y" => return PaletteAction::Copy(None),
            "copy term" | "copy log" => return PaletteAction::CopyTerm,
            "copy lsp" => return PaletteAction::CopyLsp,
            "paste" | "\"+p" => return PaletteAction::Paste,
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
            .strip_prefix("theme:")
            .or_else(|| trimmed.strip_prefix("colorscheme:"))
            .or_else(|| trimmed.strip_prefix("theme "))
            .or_else(|| trimmed.strip_prefix("colorscheme "))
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
        } else if trimmed.starts_with("copy ") {
            PaletteAction::Copy(Some(Self::extract_arg(trimmed, "copy ")))
        } else if trimmed.starts_with("\"+y ") {
            PaletteAction::Copy(Some(Self::extract_arg(trimmed, "\"+y ")))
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

    pub async fn execute_action(
        &mut self,
        action: PaletteAction,
        editor: &mut Editor,
        clipboard: &mut String,
    ) -> (String, bool) {
        self.input_buffer.clear();

        match action {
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
                        "Error: Specify a theme name (e.g. theme catppuccin or theme nord)."
                            .to_string(),
                        false,
                    )
                } else {
                    let new_theme = Theme::from_input(&theme_name);
                    editor.current_theme = new_theme;
                    (format!("Theme updated to '{:?}'!", new_theme), true)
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

                let mut clip_mgr = SystemClipboard::new();
                match clip_mgr.set_text(&text_to_copy) {
                    Ok(_) => ("Copied to clipboard & internal buffer.".to_string(), true),
                    Err(e) => (
                        format!("Copied internally (clipboard warning: {})", e),
                        false,
                    ),
                }
            }
            PaletteAction::Paste => {
                let mut clip_mgr = SystemClipboard::new();
                let clip_text = match clip_mgr.get_text() {
                    text if !text.is_empty() => text,
                    _ => clipboard.clone(),
                };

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

                let grabbed = editor.lines[(start_line - 1)..=(end_line - 1)].join("\n");
                *clipboard = grabbed.clone();
                let mut clip_mgr = SystemClipboard::new();
                let _ = clip_mgr.set_text(&grabbed);

                let target_row = editor.cursor.row.min(max_lines - 1);
                let new_lines: Vec<String> = replacement.split('\n').map(str::to_string).collect();
                let added_len = new_lines.len();
                editor.lines.splice(target_row..=target_row, new_lines);
                editor.cursor.row = target_row + added_len.saturating_sub(1);
                editor.cursor.col = 0;
                editor.is_dirty = true;

                (
                    format!(
                        "Replaced line {} with new code (copied lines {}-{}).",
                        target_row + 1,
                        start_line,
                        end_line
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
                 - Alt+L                        : Toggle LSP diagnostics pane\n\
                 - new <file> / code <file>     : Create or open a file\n\
                 - :w / save / -s [file]        : Save current buffer\n\
                 - wa / :wa / -sa               : Save all cached buffers\n\
                 - :wq / wq / -sl               : Save all and quit\n\
                 - :q! / q! / -l                : Quit without saving\n\
                 - theme <name>                 : Switch theme\n\
                 - search <term> / / <term>     : Search in buffer\n\
                 - :funcs                       : List functions in buffer\n\
                 - copy [a-b] / paste           : Copy buffer or range / paste\n\
                 - paste a-b to <code>          : Copy lines a-b & replace current line\n\
                 - copy term / copy lsp         : Copy terminal history or LSP diagnostics\n\
                 - lsp <cmd>                    : Start LSP server\n\
                 - sh <cmd> / !# <cmd>          : Run shell command\n\
                 - acel <cmd> / /! <cmd>        : Run interactive command\n\
                 - -bro! / --im-*               : Recovery & easter egg commands"
                    .to_string(),
                true,
            ),
            PaletteAction::Funcs => {
                let funcs: Vec<String> = editor
                    .lines
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| {
                        let t = l.trim();
                        t.starts_with("fn ")
                            || t.starts_with("pub fn ")
                            || t.starts_with("async fn ")
                    })
                    .map(|(i, l)| {
                        format!(
                            "L{}: {}",
                            i + 1,
                            l.trim().trim_end_matches('{').trim()
                        )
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
            | PaletteAction::SaveAndQuit
            | PaletteAction::CopyTerm
            | PaletteAction::CopyLsp
            | PaletteAction::New(_)
            | PaletteAction::Code(_)
            | PaletteAction::Switch(_) => ("Handled".to_string(), true),
            PaletteAction::SetLsp(cmd) => {
                if cmd.is_empty() {
                    ("Specify an LSP command (e.g. lsp rust-analyzer).".to_string(), false)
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
            PaletteAction::UnknownCommand(cmd) => (format!("Unknown command: {}", cmd), false),
            PaletteAction::Empty => ("Empty command.".to_string(), true),
        }
    }
}