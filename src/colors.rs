// src/colors.rs
use crossterm::style::{Attribute, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Hakugyokurou,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}

// ============================================================
// NAMED HAKUGYOKUROU COLOR FAMILY
// ============================================================

pub const PHANTOM_SILVER: Color = rgb(197, 194, 214); // #C5C2D6
pub const GHOST_LAVENDER: Color = rgb(185, 165, 213); // #B9A5D5
pub const CHERRY_BLOSSOM: Color = rgb(217, 175, 201); // #D9AFC9
pub const MOONLIT_BLUE: Color = rgb(169, 196, 216);   // #A9C4D8
pub const PALE_JADE: Color = rgb(184, 214, 190);      // #B8D6BE
pub const ANTIQUE_GOLD: Color = rgb(217, 197, 159);   // #D9C59F
pub const PHANTOM_SHADOW: Color = rgb(37, 38, 49);    // #252631
pub const NIGHT_GARDEN: Color = rgb(23, 24, 32);      // #171820

// ============================================================
// FULL HAKUGYOKUROU PALETTE STRUCT
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    // 1. Core interface colors
    pub bg_main: Color,        // #171820
    pub bg_secondary: Color,   // #1D1E28
    pub bg_panel: Color,       // #252631
    pub surface_elevated: Color,// #2D2D3A
    pub selection: Color,      // #454052
    pub hover: Color,          // #343342
    pub border: Color,         // #393541
    pub divider: Color,        // #302F3A
    pub focus_border: Color,   // #C5A8D9

    // 2. Text colors
    pub text: Color,           // #E3E0EC (Primary text)
    pub text_secondary: Color, // #B8B3C9
    pub comment: Color,        // #858296 (Muted text)
    pub text_disabled: Color,  // #625F70
    pub placeholder: Color,    // #777487
    pub link: Color,           // #B9A5D5

    // 3. Syntax highlighting
    pub keyword: Color,        // #C9A6D9
    pub function: Color,       // #D9C59F
    pub variable: Color,       // #D8D5E5
    pub type_color: Color,     // #A9C4D8
    pub string: Color,         // #B8D6BE
    pub number: Color,         // #D9AFC9
    pub constant: Color,       // #E3C6A8
    pub macro_color: Color,    // #D9B3C9
    pub operator: Color,       // #C5C2D6
    pub attribute: Color,      // #B9A5D5
    pub punctuation: Color,    // #AAA6B8
    pub error: Color,          // #E58C9B

    // 4. File explorer
    pub folder_icon: Color,    // #D9C59F
    pub rust_file: Color,      // #D9AFC9
    pub config_file: Color,    // #A9C4D8
    pub executable: Color,     // #B8D6BE
    pub selected_file: Color,  // #454052
    pub modified_file: Color,  // #D9AFC9
    pub git_status: Color,     // #B8D6BE

    // 5. Terminal
    pub term_bg: Color,        // #14151D
    pub term_text: Color,      // #D8D5E5
    pub term_command: Color,   // #C5A8D9
    pub term_path: Color,      // #A9C4D8
    pub term_success: Color,   // #B8D6BE
    pub term_warning: Color,   // #D9C59F
    pub term_error: Color,     // #E58C9B
    pub term_prompt: Color,    // #D9AFC9

    // 6. UI components
    pub button_primary: Color,      // #A98BC5
    pub button_primary_text: Color, // #171820
    pub button_secondary: Color,    // #343342
    pub button_secondary_text: Color,// #E3E0EC
    pub input_bg: Color,            // #20212B
    pub input_border: Color,        // #454052
    pub checkbox_checked: Color,    // #B9A5D5
    pub cursor: Color,              // #E6C9DC
    pub scrollbar: Color,           // #555064
    pub scrollbar_hover: Color,     // #81758F
    pub tooltip_bg: Color,          // #302E3B

    // 7. Status & semantic highlights
    pub accent: Color,         // #B9A5D5 (Ghost Lavender)
    pub success: Color,        // #9CCBB0
    pub warning: Color,        // #E2C58D
    pub info: Color,           // #A9C4D8
    pub debug: Color,          // #B9A5D5
    pub hint: Color,           // #D9AFC9 (Cherry Blossom)
}

pub const HAKUGYOKUROU: ThemePalette = ThemePalette {
    // 1. Core interface colors
    bg_main: rgb(23, 24, 32),           // #171820
    bg_secondary: rgb(29, 30, 40),      // #1D1E28
    bg_panel: rgb(37, 38, 49),         // #252631
    surface_elevated: rgb(45, 45, 58), // #2D2D3A
    selection: rgb(69, 64, 82),        // #454052
    hover: rgb(52, 51, 66),            // #343342
    border: rgb(57, 53, 65),           // #393541
    divider: rgb(48, 47, 58),          // #302F3A
    focus_border: rgb(197, 168, 217),  // #C5A8D9

    // 2. Text colors
    text: rgb(227, 224, 236),          // #E3E0EC
    text_secondary: rgb(184, 179, 201),// #B8B3C9
    comment: rgb(133, 130, 150),       // #858296
    text_disabled: rgb(98, 95, 112),   // #625F70
    placeholder: rgb(119, 116, 135),   // #777487
    link: rgb(185, 165, 213),          // #B9A5D5

    // 3. Syntax highlighting
    keyword: rgb(201, 166, 217),       // #C9A6D9
    function: rgb(217, 197, 159),      // #D9C59F
    variable: rgb(216, 213, 229),      // #D8D5E5
    type_color: rgb(169, 196, 216),    // #A9C4D8
    string: rgb(184, 214, 190),        // #B8D6BE
    number: rgb(217, 175, 201),        // #D9AFC9
    constant: rgb(227, 198, 168),      // #E3C6A8
    macro_color: rgb(217, 179, 201),   // #D9B3C9
    operator: rgb(197, 194, 214),      // #C5C2D6
    attribute: rgb(185, 165, 213),     // #B9A5D5
    punctuation: rgb(170, 166, 184),   // #AAA6B8
    error: rgb(229, 140, 155),         // #E58C9B

    // 4. File explorer
    folder_icon: rgb(217, 197, 159),   // #D9C59F
    rust_file: rgb(217, 175, 201),     // #D9AFC9
    config_file: rgb(169, 196, 216),   // #A9C4D8
    executable: rgb(184, 214, 190),    // #B8D6BE
    selected_file: rgb(69, 64, 82),    // #454052
    modified_file: rgb(217, 175, 201), // #D9AFC9
    git_status: rgb(184, 214, 190),    // #B8D6BE

    // 5. Terminal
    term_bg: rgb(20, 21, 29),          // #14151D
    term_text: rgb(216, 213, 229),     // #D8D5E5
    term_command: rgb(197, 168, 217),  // #C5A8D9
    term_path: rgb(169, 196, 216),     // #A9C4D8
    term_success: rgb(184, 214, 190),  // #B8D6BE
    term_warning: rgb(217, 197, 159),  // #D9C59F
    term_error: rgb(229, 140, 155),    // #E58C9B
    term_prompt: rgb(217, 175, 201),   // #D9AFC9

    // 6. UI components
    button_primary: rgb(169, 139, 197),      // #A98BC5
    button_primary_text: rgb(23, 24, 32),    // #171820
    button_secondary: rgb(52, 51, 66),       // #343342
    button_secondary_text: rgb(227, 224, 236),// #E3E0EC
    input_bg: rgb(32, 33, 43),               // #20212B
    input_border: rgb(69, 64, 82),           // #454052
    checkbox_checked: rgb(185, 165, 213),    // #B9A5D5
    cursor: rgb(230, 201, 220),              // #E6C9DC
    scrollbar: rgb(85, 80, 100),             // #555064
    scrollbar_hover: rgb(129, 117, 143),     // #81758F
    tooltip_bg: rgb(48, 46, 59),             // #302E3B

    // 7. Status & semantic highlights
    accent: GHOST_LAVENDER,                // #B9A5D5
    success: rgb(156, 203, 176),             // #9CCBB0
    warning: rgb(226, 197, 141),             // #E2C58D
    info: MOONLIT_BLUE,                      // #A9C4D8
    debug: GHOST_LAVENDER,                   // #B9A5D5
    hint: CHERRY_BLOSSOM,                    // #D9AFC9
};

impl Theme {
    pub fn from_input(_input: &str) -> Self {
        Theme::Hakugyokurou
    }

    pub const fn palette(self) -> &'static ThemePalette {
        &HAKUGYOKUROU
    }
}

pub fn palette_for(theme: Theme) -> &'static ThemePalette {
    theme.palette()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Modified,
    Saved,
    Error,
}

pub fn color_for_status_in(theme: Theme, status: Status) -> Color {
    let palette = theme.palette();
    match status {
        Status::Saved => palette.success,
        Status::Modified => palette.warning,
        Status::Error => palette.error,
    }
}

pub fn attribute_for_status(status: Status) -> Attribute {
    match status {
        Status::Modified | Status::Error => Attribute::Bold,
        Status::Saved => Attribute::Reset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hakugyokurou_full_palette() {
        assert_eq!(Theme::default(), Theme::Hakugyokurou);
        assert_eq!(palette_for(Theme::Hakugyokurou).bg_main, NIGHT_GARDEN);
        assert_eq!(palette_for(Theme::Hakugyokurou).bg_panel, PHANTOM_SHADOW);
        assert_eq!(palette_for(Theme::Hakugyokurou).accent, GHOST_LAVENDER);
        assert_eq!(palette_for(Theme::Hakugyokurou).hint, CHERRY_BLOSSOM);
        assert_eq!(palette_for(Theme::Hakugyokurou).operator, PHANTOM_SILVER);
        assert_eq!(color_for_status_in(Theme::Hakugyokurou, Status::Saved), rgb(156, 203, 176));
        assert_eq!(color_for_status_in(Theme::Hakugyokurou, Status::Modified), rgb(226, 197, 141));
        assert_eq!(color_for_status_in(Theme::Hakugyokurou, Status::Error), rgb(229, 140, 155));
        assert_eq!(attribute_for_status(Status::Modified), Attribute::Bold);
    }
}