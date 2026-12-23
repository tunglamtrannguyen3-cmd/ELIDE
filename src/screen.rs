// src/screen.rs
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate},
};
use std::io::{self, Write};

pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub reversed: bool,
}

impl Style {
    pub fn new(fg: Color, bg: Color) -> Self {
        Self { fg, bg, bold: false, reversed: false }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

pub fn begin_frame<W: Write>(out: &mut W) -> io::Result<()> {
    queue!(out, BeginSynchronizedUpdate)?;
    queue!(out, Clear(ClearType::All))?;
    queue!(out, Hide)?;
    Ok(())
}

pub fn end_frame<W: Write>(out: &mut W) -> io::Result<()> {
    queue!(out, EndSynchronizedUpdate)?;
    out.flush()
}

pub fn put<W: Write>(out: &mut W, x: u16, y: u16, text: &str, style: &Style) -> io::Result<()> {
    queue!(out, MoveTo(x, y))?;
    queue!(out, SetForegroundColor(style.fg))?;
    queue!(out, SetBackgroundColor(style.bg))?;
    if style.bold {
        queue!(out, SetAttribute(Attribute::Bold))?;
    }
    if style.reversed {
        queue!(out, SetAttribute(Attribute::Reverse))?;
    }
    queue!(out, Print(text))?;
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    Ok(())
}

pub fn show_cursor<W: Write>(out: &mut W, x: u16, y: u16) -> io::Result<()> {
    queue!(out, MoveTo(x, y), Show)
}

pub fn draw_box<W: Write>(
    out: &mut W,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    fg: Color,
    bg: Color,
) -> io::Result<()> {
    if w < 2 || h < 2 {
        return Ok(());
    }
    let inner = (w - 2) as usize;
    let horiz: String = "─".repeat(inner);
    let style = Style::new(fg, bg);
    put(out, x, y, &format!("┌{}┐", horiz), &style)?;
    put(out, x, y + h - 1, &format!("└{}┘", horiz), &style)?;
    for i in 1..h - 1 {
        put(out, x, y + i, "│", &style)?;
        put(out, x + w - 1, y + i, "│", &style)?;
    }
    Ok(())
}
pub fn fill<W: Write>(
    out: &mut W,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    bg: Color,
) -> io::Result<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    let spaces = " ".repeat(w as usize);
    for row in 0..h {
        queue!(
            out,
            MoveTo(x, y + row),
            SetBackgroundColor(bg),
            Print(&spaces),
            ResetColor
        )?;
    }
    Ok(())
}