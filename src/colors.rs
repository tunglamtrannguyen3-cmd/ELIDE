// src/colors.rs
use crossterm::style::{Attribute, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Hakugyokurou,
    Stillness,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}

// ============================================================
// NAMED HAKUGYOKUROU COLOR FAMILY
// ============================================================

pub const PHANTOM_SILVER: Color  = rgb(197, 194, 214); // #C5C2D6
pub const GHOST_LAVENDER: Color  = rgb(185, 165, 213); // #B9A5D5
pub const CHERRY_BLOSSOM: Color  = rgb(217, 175, 201); // #D9AFC9
pub const MOONLIT_BLUE: Color    = rgb(169, 196, 216); // #A9C4D8
pub const PALE_JADE: Color       = rgb(184, 214, 190); // #B8D6BE
pub const ANTIQUE_GOLD: Color    = rgb(217, 197, 159); // #D9C59F
pub const PHANTOM_SHADOW: Color  = rgb(37, 38, 49);    // #252631
pub const NIGHT_GARDEN: Color    = rgb(23, 24, 32);    // #171820

// ============================================================
// FULL PALETTE STRUCT
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    // 1. Core interface colors
    pub bg_main: Color,
    pub bg_secondary: Color,
    pub bg_panel: Color,
    pub surface_elevated: Color,
    pub selection: Color,
    pub hover: Color,
    pub border: Color,
    pub divider: Color,
    pub focus_border: Color,

    // 2. Text colors
    pub text: Color,
    pub text_secondary: Color,
    pub comment: Color,
    pub text_disabled: Color,
    pub placeholder: Color,
    pub link: Color,

    // 3. Syntax highlighting
    pub keyword: Color,
    pub function: Color,
    pub variable: Color,
    pub type_color: Color,
    pub string: Color,
    pub number: Color,
    pub constant: Color,
    pub macro_color: Color,
    pub operator: Color,
    pub attribute: Color,
    pub punctuation: Color,
    pub error: Color,

    // 4. File explorer
    pub folder_icon: Color,
    pub rust_file: Color,
    pub config_file: Color,
    pub executable: Color,
    pub selected_file: Color,
    pub modified_file: Color,
    pub git_status: Color,

    // 5. Terminal
    pub term_bg: Color,
    pub term_text: Color,
    pub term_command: Color,
    pub term_path: Color,
    pub term_success: Color,
    pub term_warning: Color,
    pub term_error: Color,
    pub term_prompt: Color,

    // 6. UI components
    pub button_primary: Color,
    pub button_primary_text: Color,
    pub button_secondary: Color,
    pub button_secondary_text: Color,
    pub input_bg: Color,
    pub input_border: Color,
    pub checkbox_checked: Color,
    pub cursor: Color,
    pub scrollbar: Color,
    pub scrollbar_hover: Color,
    pub tooltip_bg: Color,

    // 7. Status & semantic highlights
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub info: Color,
    pub debug: Color,
    pub hint: Color,
}

// ============================================================
// HAKUGYOKUROU — Cherry blossom / eternal spring
// ============================================================

pub const HAKUGYOKUROU: ThemePalette = ThemePalette {
    // 1. Core
    bg_main:          NIGHT_GARDEN,
    bg_secondary:     rgb(29, 30, 40),
    bg_panel:         PHANTOM_SHADOW,
    surface_elevated: rgb(45, 45, 58),
    selection:        rgb(69, 64, 82),
    hover:            rgb(52, 51, 66),
    border:           rgb(57, 53, 65),
    divider:          rgb(48, 47, 58),
    focus_border:     rgb(197, 168, 217),

    // 2. Text
    text:             rgb(227, 224, 236),
    text_secondary:   rgb(184, 179, 201),
    comment:          rgb(133, 130, 150),
    text_disabled:    rgb(98, 95, 112),
    placeholder:      rgb(119, 116, 135),
    link:             GHOST_LAVENDER,

    // 3. Syntax
    keyword:          rgb(201, 166, 217),
    function:         ANTIQUE_GOLD,
    variable:         rgb(216, 213, 229),
    type_color:       MOONLIT_BLUE,
    string:           PALE_JADE,
    number:           CHERRY_BLOSSOM,
    constant:         rgb(227, 198, 168),
    macro_color:      rgb(217, 179, 201),
    operator:         PHANTOM_SILVER,
    attribute:        GHOST_LAVENDER,
    punctuation:      rgb(170, 166, 184),
    error:            rgb(229, 140, 155),

    // 4. File explorer
    folder_icon:      ANTIQUE_GOLD,
    rust_file:        CHERRY_BLOSSOM,
    config_file:      MOONLIT_BLUE,
    executable:       PALE_JADE,
    selected_file:    rgb(69, 64, 82),
    modified_file:    CHERRY_BLOSSOM,
    git_status:       PALE_JADE,

    // 5. Terminal
    term_bg:          rgb(20, 21, 29),
    term_text:        rgb(216, 213, 229),
    term_command:     rgb(197, 168, 217),
    term_path:        MOONLIT_BLUE,
    term_success:     PALE_JADE,
    term_warning:     ANTIQUE_GOLD,
    term_error:       rgb(229, 140, 155),
    term_prompt:      CHERRY_BLOSSOM,

    // 6. UI components
    button_primary:       rgb(169, 139, 197),
    button_primary_text:  NIGHT_GARDEN,
    button_secondary:     rgb(52, 51, 66),
    button_secondary_text:rgb(227, 224, 236),
    input_bg:             rgb(32, 33, 43),
    input_border:         rgb(69, 64, 82),
    checkbox_checked:     GHOST_LAVENDER,
    cursor:               rgb(230, 201, 220),
    scrollbar:            rgb(85, 80, 100),
    scrollbar_hover:      rgb(129, 117, 143),
    tooltip_bg:           rgb(48, 46, 59),

    // 7. Status & semantic
    accent:           GHOST_LAVENDER,
    success:          rgb(156, 203, 176),
    warning:          rgb(226, 197, 141),
    info:             MOONLIT_BLUE,
    debug:            GHOST_LAVENDER,
    hint:             CHERRY_BLOSSOM,
};

// ============================================================
// STILLNESS — Minimalist dark (muted sage / warm sand)
// ============================================================

pub const STILLNESS: ThemePalette = ThemePalette {
    // 1. Core interface
    bg_main:          rgb(32, 33, 36),
    bg_secondary:     rgb(37, 38, 41),
    bg_panel:         rgb(41, 43, 47),
    surface_elevated: rgb(49, 51, 55),
    selection:        rgb(62, 65, 69),
    hover:            rgb(51, 54, 58),
    border:           rgb(61, 64, 68),
    divider:          rgb(48, 50, 53),
    focus_border:     rgb(168, 183, 165),

    // 2. Text
    text:             rgb(212, 214, 210),
    text_secondary:   rgb(176, 179, 173),
    comment:          rgb(146, 151, 144),
    text_disabled:    rgb(112, 117, 111),
    placeholder:      rgb(133, 138, 131),
    link:             rgb(168, 183, 165),

    // 3. Syntax
    keyword:          rgb(168, 183, 165),
    function:         rgb(208, 193, 168),
    variable:         rgb(212, 214, 210),
    type_color:       rgb(168, 181, 189),
    string:           rgb(183, 195, 174),
    number:           rgb(194, 176, 160),
    constant:         rgb(201, 183, 164),
    macro_color:      rgb(183, 173, 160),
    operator:         rgb(191, 194, 189),
    attribute:        rgb(169, 176, 167),
    punctuation:      rgb(163, 166, 159),
    error:            rgb(209, 143, 143),

    // 4. File explorer
    folder_icon:      rgb(190, 181, 157),
    rust_file:        rgb(194, 176, 160),
    config_file:      rgb(168, 181, 189),
    executable:       rgb(183, 195, 174),
    selected_file:    rgb(62, 65, 69),
    modified_file:    rgb(201, 183, 164),
    git_status:       rgb(168, 183, 165),

    // 5. Terminal
    term_bg:          rgb(27, 29, 31),
    term_text:        rgb(212, 214, 210),
    term_command:     rgb(183, 195, 174),
    term_path:        rgb(168, 181, 189),
    term_success:     rgb(168, 183, 165),
    term_warning:     rgb(201, 183, 164),
    term_error:       rgb(209, 143, 143),
    term_prompt:      rgb(176, 179, 173),

    // 6. UI components
    button_primary:       rgb(168, 183, 165),
    button_primary_text:  rgb(32, 33, 36),
    button_secondary:     rgb(51, 54, 58),
    button_secondary_text:rgb(212, 214, 210),
    input_bg:             rgb(37, 38, 41),
    input_border:         rgb(61, 64, 68),
    checkbox_checked:     rgb(168, 183, 165),
    cursor:               rgb(212, 214, 210),
    scrollbar:            rgb(83, 86, 82),
    scrollbar_hover:      rgb(112, 117, 111),
    tooltip_bg:           rgb(49, 51, 55),

    // 7. Status & semantic
    accent:           rgb(168, 183, 165),
    success:          rgb(168, 183, 165),
    warning:          rgb(201, 183, 164),
    info:             rgb(168, 181, 189),
    debug:            rgb(169, 176, 167),
    hint:             rgb(183, 195, 174),
};

// ============================================================
// LOOKUP
// ============================================================

impl Theme {
    pub fn from_input(input: &str) -> Option<Self> {
        match input.trim().to_lowercase().as_str() {
            "stillness" | "still" | "minimal" | "mono" => Some(Theme::Stillness),
            "hakugyokurou" | "touhou" | "default" | "" => Some(Theme::Hakugyokurou),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Theme::Hakugyokurou => "Hakugyokurou",
            Theme::Stillness => "Stillness",
        }
    }

    pub const fn all_names() -> &'static [&'static str] {
        &["hakugyokurou", "stillness"]
    }

    pub const fn palette(self) -> &'static ThemePalette {
        match self {
            Theme::Hakugyokurou => &HAKUGYOKUROU,
            Theme::Stillness => &STILLNESS,
        }
    }
}

pub fn palette_for(theme: Theme) -> &'static ThemePalette {
    theme.palette()
}

// ============================================================
// STATUS SYSTEM
// ============================================================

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

// ============================================================
// TESTS
// ============================================================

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

    #[test]
    fn test_stillness_palette() {
        assert_eq!(palette_for(Theme::Stillness).bg_main, rgb(32, 33, 36));
        assert_eq!(palette_for(Theme::Stillness).bg_panel, rgb(41, 43, 47));
        assert_eq!(palette_for(Theme::Stillness).accent, rgb(168, 183, 165));
        assert_eq!(palette_for(Theme::Stillness).hint, rgb(183, 195, 174));
    }

    #[test]
    fn test_themes_are_distinct() {
        // Sanity check — accidental copy/paste would produce identical palettes
        assert_ne!(
            palette_for(Theme::Hakugyokurou).bg_main,
            palette_for(Theme::Stillness).bg_main
        );
        assert_ne!(
            palette_for(Theme::Hakugyokurou).accent,
            palette_for(Theme::Stillness).accent
        );
    }

    #[test]
    fn test_theme_from_input() {
        // Known stillness aliases → Some(Stillness)
        assert_eq!(Theme::from_input("stillness"), Some(Theme::Stillness));
        assert_eq!(Theme::from_input("STILLNESS"), Some(Theme::Stillness));
        assert_eq!(Theme::from_input("  still  "), Some(Theme::Stillness));
        assert_eq!(Theme::from_input("minimal"), Some(Theme::Stillness));
        assert_eq!(Theme::from_input("mono"), Some(Theme::Stillness));

        // Known hakugyokurou aliases → Some(Hakugyokurou)
        assert_eq!(Theme::from_input("hakugyokurou"), Some(Theme::Hakugyokurou));
        assert_eq!(Theme::from_input("touhou"), Some(Theme::Hakugyokurou));
        assert_eq!(Theme::from_input(""), Some(Theme::Hakugyokurou));

        // Unknown → None. This is what makes `colorscheme stillnes` (typo)
        // show an error instead of silently falling back to Hakugyokurou.
        assert_eq!(Theme::from_input("unknown"), None);
        assert_eq!(Theme::from_input("typo"), None);
    }

    #[test]
    fn test_status_works_for_both_themes() {
        for theme in [Theme::Hakugyokurou, Theme::Stillness] {
            let saved = color_for_status_in(theme, Status::Saved);
            let modified = color_for_status_in(theme, Status::Modified);
            let error = color_for_status_in(theme, Status::Error);
            let p = palette_for(theme);
            assert_eq!(saved, p.success);
            assert_eq!(modified, p.warning);
            assert_eq!(error, p.error);
        }
    }
}