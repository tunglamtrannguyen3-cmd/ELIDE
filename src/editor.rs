// src/editor.rs
use anyhow::{Context, Result};
use arboard::Clipboard;
use base64::{engine::general_purpose, Engine as _};
use std::fs;
use std::io::{self, Write};
use unicode_width::UnicodeWidthStr;
use crate::colors::Theme;

pub struct SystemClipboard {
    ctx: Option<Clipboard>,
    fallback_buffer: String,
}

impl SystemClipboard {
    pub fn new() -> Self {
        let ctx = Clipboard::new().ok();
        Self {
            ctx,
            fallback_buffer: String::new(),
        }
    }

    pub fn set_text(&mut self, text: &str) -> io::Result<()> {
        self.fallback_buffer = text.to_string();

        if let Some(ref mut clipboard) = self.ctx {
            if let Err(e) = clipboard.set_text(text) {
                let _ = writeln!(io::stderr(), "[Warning] arboard clipboard write failed: {}", e);
            }
        }

        let b64 = general_purpose::STANDARD.encode(text.as_bytes());
        let sequence = format!("\x1b]52;c;{}\x07", b64);
        let mut stdout = io::stdout();
        stdout.write_all(sequence.as_bytes())?;
        stdout.flush()?;

        Ok(())
    }

    pub fn get_text(&mut self) -> String {
        if let Some(ref mut clipboard) = self.ctx {
            match clipboard.get_text() {
                Ok(text) if !text.is_empty() => return text,
                _ => {}
            }
        }
        self.fallback_buffer.clone()
    }
}

#[derive(Default, Debug, Clone)]
pub struct Cursor {
    pub row: usize,
    pub col: usize, // Character index in current line
}

/// A single line prepared for rendering. The caller is responsible for
/// formatting the gutter (`"{:3} │ "`) and applying colors.
#[derive(Debug, Clone)]
pub struct VisibleLine {
    pub row_num: usize,
    pub text: String,
}

pub struct Editor {
    pub filename: Option<String>,
    pub lines: Vec<String>,
    pub cursor: Cursor,
    pub is_dirty: bool,
    pub row_offset: usize,
    pub col_offset: usize, // Measured in visual terminal columns
    pub current_theme: Theme,
    /// Line ending style detected when the file was opened. Preserved on save.
    pub line_ending: String,
    /// Whether the original file ended with a newline. Preserved on save.
    pub trailing_newline: bool,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            filename: None,
            lines: vec![String::new()],
            cursor: Cursor { row: 0, col: 0 },
            is_dirty: false,
            row_offset: 0,
            col_offset: 0,
            current_theme: Theme::default(),
            line_ending: "\n".to_string(),
            trailing_newline: true,
        }
    }

    pub fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or_else(|| s.len())
    }

    /// Calculates the visual terminal column width up to the cursor,
    /// correctly accounting for 2-column CJK ideographs and emojis.
    pub fn visual_cursor_col(&self) -> usize {
        if let Some(line) = self.lines.get(self.cursor.row) {
            line.chars()
                .take(self.cursor.col)
                .map(|c| {
                    let mut buf = [0; 4];
                    let str_slice = c.encode_utf8(&mut buf);
                    UnicodeWidthStr::width(str_slice)
                })
                .sum()
        } else {
            0
        }
    }

    pub fn scroll_into_view(&mut self, visible_width: usize, visible_height: usize) {
        if visible_height == 0 || visible_width == 0 {
            return;
        }

        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.cursor.row = self.cursor.row.min(self.lines.len() - 1);

        if self.cursor.row < self.row_offset {
            self.row_offset = self.cursor.row;
        } else if self.cursor.row >= self.row_offset + visible_height {
            self.row_offset = self.cursor.row.saturating_sub(visible_height) + 1;
        }

        let visual_col = self.visual_cursor_col();
        if visual_col < self.col_offset {
            self.col_offset = visual_col;
        } else if visual_col >= self.col_offset + visible_width {
            self.col_offset = visual_col.saturating_sub(visible_width) + 1;
        }
    }

    /// Returns the lines that are currently visible in the viewport, with
    /// horizontal scrolling applied. Styling is left to the caller.
    pub fn render_visible_lines(&mut self, width: usize, height: usize) -> Vec<VisibleLine> {
        self.scroll_into_view(width, height);

        self.lines
            .iter()
            .enumerate()
            .skip(self.row_offset)
            .take(height)
            .map(|(i, l)| {
                let mut current_width = 0;
                let mut display_str = String::new();

                for c in l.chars() {
                    let mut buf = [0; 4];
                    let char_width = UnicodeWidthStr::width(c.encode_utf8(&mut buf));

                    if current_width >= self.col_offset + width {
                        break;
                    }
                    if current_width >= self.col_offset {
                        display_str.push(c);
                    }
                    current_width += char_width;
                }

                VisibleLine {
                    row_num: i + 1,
                    text: display_str,
                }
            })
            .collect()
    }

    pub fn open(&mut self, path: &str) -> Result<()> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read file: {}", path))?;

        // Preserve original line ending style & trailing newline so save()
        // does not silently rewrite files the user never touched.
        self.line_ending = if content.contains("\r\n") {
            "\r\n".to_string()
        } else {
            "\n".to_string()
        };
        self.trailing_newline = content.ends_with('\n');

        self.lines = if content.is_empty() {
            vec![String::new()]
        } else {
            content.replace("\r\n", "\n").lines().map(|s| s.to_string()).collect()
        };

        self.filename = Some(path.to_string());
        self.cursor = Cursor { row: 0, col: 0 };
        self.row_offset = 0;
        self.col_offset = 0;
        self.is_dirty = false;
        Ok(())
    }

    pub fn save(&mut self) -> Result<String> {
        if let Some(ref path) = self.filename {
            let mut content = self.lines.join(&self.line_ending);
            if self.trailing_newline {
                content.push_str(&self.line_ending);
            }

            fs::write(path, content)
                .with_context(|| format!("Failed to save file: {}", path))?;
            self.is_dirty = false;
            Ok(format!("Saved to {}", path))
        } else {
            Ok("No file name provided. Use 'new <filename>' or 'save <filename>'".to_string())
        }
    }

    pub fn insert_char(&mut self, c: char) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.cursor.row = self.cursor.row.min(self.lines.len() - 1);
        let line = &mut self.lines[self.cursor.row];
        let max_col = line.chars().count();
        self.cursor.col = self.cursor.col.min(max_col);

        let byte_idx = Self::char_to_byte_idx(line, self.cursor.col);
        line.insert(byte_idx, c);
        self.cursor.col += 1;
        self.is_dirty = true;
    }

    pub fn insert_tab(&mut self) {
        for _ in 0..4 {
            self.insert_char(' ');
        }
    }

    pub fn insert_newline(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
            self.cursor.row = 0;
            self.cursor.col = 0;
            return;
        }
        self.cursor.row = self.cursor.row.min(self.lines.len() - 1);
        let current_line = &mut self.lines[self.cursor.row];
        let max_col = current_line.chars().count();
        self.cursor.col = self.cursor.col.min(max_col);

        let byte_idx = Self::char_to_byte_idx(current_line, self.cursor.col);
        let remainder = current_line.split_off(byte_idx);
        self.lines.insert(self.cursor.row + 1, remainder);
        self.cursor.row += 1;
        self.cursor.col = 0;
        self.is_dirty = true;
    }

    pub fn backspace(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        self.cursor.row = self.cursor.row.min(self.lines.len() - 1);

        if self.cursor.col > 0 {
            let line = &mut self.lines[self.cursor.row];
            let target_char_idx = self.cursor.col - 1;

            if let Some((byte_idx, _)) = line.char_indices().nth(target_char_idx) {
                line.remove(byte_idx);
                self.cursor.col -= 1;
                self.is_dirty = true;
            }
        } else if self.cursor.row > 0 {
            let current_line = self.lines.remove(self.cursor.row);
            self.cursor.row -= 1;
            self.cursor.col = self.lines[self.cursor.row].chars().count();
            self.lines[self.cursor.row].push_str(&current_line);
            self.is_dirty = true;
        }
    }

    pub fn delete_char(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        self.cursor.row = self.cursor.row.min(self.lines.len() - 1);
        let line_char_count = self.lines[self.cursor.row].chars().count();

        if self.cursor.col < line_char_count {
            let line = &mut self.lines[self.cursor.row];
            if let Some((byte_idx, _)) = line.char_indices().nth(self.cursor.col) {
                line.remove(byte_idx);
                self.is_dirty = true;
            }
        } else if self.cursor.row + 1 < self.lines.len() {
            let next_line = self.lines.remove(self.cursor.row + 1);
            self.lines[self.cursor.row].push_str(&next_line);
            self.is_dirty = true;
        }
    }

    pub fn move_cursor(&mut self, row_delta: isize, col_delta: isize) {
        if self.lines.is_empty() {
            return;
        }

        if row_delta != 0 {
            let new_row = (self.cursor.row as isize + row_delta).clamp(0, self.lines.len() as isize - 1);
            self.cursor.row = new_row as usize;
            let max_col = self.lines[self.cursor.row].chars().count();
            self.cursor.col = self.cursor.col.min(max_col);
        }

        if col_delta < 0 {
            for _ in 0..col_delta.unsigned_abs() {
                if self.cursor.col > 0 {
                    self.cursor.col -= 1;
                } else if self.cursor.row > 0 {
                    self.cursor.row -= 1;
                    self.cursor.col = self.lines[self.cursor.row].chars().count();
                }
            }
        } else if col_delta > 0 {
            for _ in 0..col_delta {
                let max_col = self.lines[self.cursor.row].chars().count();
                if self.cursor.col < max_col {
                    self.cursor.col += 1;
                } else if self.cursor.row + 1 < self.lines.len() {
                    self.cursor.row += 1;
                    self.cursor.col = 0;
                }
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
    fn test_char_to_byte_idx() {
        let s = "hello世界";
        assert_eq!(Editor::char_to_byte_idx(s, 0), 0);
        assert_eq!(Editor::char_to_byte_idx(s, 5), 5); // 'o'
        assert_eq!(Editor::char_to_byte_idx(s, 6), 8); // '界' starts at byte 8
        assert_eq!(Editor::char_to_byte_idx(s, 100), s.len());
    }

    #[test]
    fn test_editor_new() {
        let editor = Editor::new();
        assert_eq!(editor.lines.len(), 1);
        assert_eq!(editor.lines[0], "");
        assert_eq!(editor.cursor.row, 0);
        assert_eq!(editor.cursor.col, 0);
        assert!(!editor.is_dirty);
        assert_eq!(editor.line_ending, "\n");
        assert!(editor.trailing_newline);
    }

    #[test]
    fn test_insert_and_backspace() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_char('b');
        assert_eq!(editor.lines[0], "ab");
        assert_eq!(editor.cursor.col, 2);
        assert!(editor.is_dirty);

        editor.backspace();
        assert_eq!(editor.lines[0], "a");
        assert_eq!(editor.cursor.col, 1);
    }

    #[test]
    fn test_insert_newline() {
        let mut editor = Editor::new();
        editor.insert_char('h');
        editor.insert_char('i');
        editor.insert_newline();
        editor.insert_char('t');

        assert_eq!(editor.lines.len(), 2);
        assert_eq!(editor.lines[0], "hi");
        assert_eq!(editor.lines[1], "t");
        assert_eq!(editor.cursor.row, 1);
        assert_eq!(editor.cursor.col, 1);
    }

    #[test]
    fn test_insert_tab() {
        let mut editor = Editor::new();
        editor.insert_tab();
        assert_eq!(editor.lines[0], "    ");
        assert_eq!(editor.cursor.col, 4);
    }

    #[test]
    fn test_delete_char() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_char('b');
        editor.move_cursor(0, -2);
        editor.delete_char();
        assert_eq!(editor.lines[0], "b");
    }

    #[test]
    fn test_move_cursor() {
        let mut editor = Editor::new();
        editor.lines = vec!["line1".to_string(), "line2".to_string()];
        editor.cursor = Cursor { row: 0, col: 0 };

        editor.move_cursor(1, 0);
        assert_eq!(editor.cursor.row, 1);
        assert_eq!(editor.cursor.col, 0);

        editor.move_cursor(-1, 0);
        assert_eq!(editor.cursor.row, 0);
    }

    #[test]
    fn test_visual_cursor_col() {
        let mut editor = Editor::new();
        editor.lines = vec!["rust🦀中文".to_string()];
        editor.cursor = Cursor { row: 0, col: 6 }; // after r-u-s-t-🦀-中
        // r(1)u(1)s(1)t(1) + 🦀(2) + 中(2) = 8 visual columns
        assert_eq!(editor.visual_cursor_col(), 8);
    }

    #[test]
    fn test_render_visible_lines_shape() {
        let mut editor = Editor::new();
        editor.lines = vec!["hello".to_string(), "world".to_string()];
        let visible = editor.render_visible_lines(80, 10);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].row_num, 1);
        assert_eq!(visible[0].text, "hello");
        assert_eq!(visible[1].row_num, 2);
        assert_eq!(visible[1].text, "world");
    }

    #[test]
    fn test_system_clipboard_fallback() {
        let mut clip = SystemClipboard::new();
        clip.fallback_buffer = "test_clipboard".to_string();
        assert_eq!(clip.get_text(), "test_clipboard");
    }

    #[test]
    fn test_line_ending_preservation() {
        use std::fs;
        let dir = std::env::temp_dir();
        let crlf_path = dir.join("elide_crlf_test.txt");
        let lf_no_trailing_path = dir.join("elide_lf_notrailing_test.txt");

        fs::write(&crlf_path, "a\r\nb\r\n").unwrap();
        fs::write(&lf_no_trailing_path, "a\nb").unwrap();

        let mut editor = Editor::new();
        editor.open(crlf_path.to_str().unwrap()).unwrap();
        assert_eq!(editor.line_ending, "\r\n");
        assert!(editor.trailing_newline);

        let mut editor2 = Editor::new();
        editor2.open(lf_no_trailing_path.to_str().unwrap()).unwrap();
        assert_eq!(editor2.line_ending, "\n");
        assert!(!editor2.trailing_newline);

        let _ = fs::remove_file(&crlf_path);
        let _ = fs::remove_file(&lf_no_trailing_path);
    }
}