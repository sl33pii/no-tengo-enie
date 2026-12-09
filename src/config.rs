//! Everything configurable: variants, timing, colours, fonts and popup sizes.
//! Changes need a rebuild.

/// Base letter (lowercase) → variants, in the order they appear in the popup.
/// Uppercase is derived automatically (N → Ñ).
pub const ACCENTS: &[(char, &[&str])] = &[
    ('a', &["á", "à", "â", "ä", "ã", "å", "æ", "ª"]),
    ('e', &["é", "è", "ê", "ë", "€"]),
    ('i', &["í", "ì", "î", "ï"]),
    ('o', &["ó", "ò", "ô", "ö", "õ", "ø", "œ", "º"]),
    ('u', &["ú", "ü", "ù", "û"]),
    ('n', &["ñ"]),
    ('c', &["ç"]),
    ('s', &["ß", "§"]),
    ('y', &["ý", "ÿ"]),
    ('?', &["¿"]),
    ('!', &["¡"]),
];

/// Default delay (ms) before the popup is shown. Changed with `--delay N`.
pub const DEFAULT_DELAY_MS: u64 = 400;

/// Popup colours as 0xRRGGBB (gruvbox).
pub mod colors {
    pub const BACKGROUND: u32 = 0x282828;
    pub const BORDER: u32 = 0x504945;
    pub const TEXT: u32 = 0xebdbb2;
    pub const HINT: u32 = 0xa89984;
    pub const SELECTED_BACKGROUND: u32 = 0xd79921;
    pub const SELECTED_TEXT: u32 = 0x1d2021;
}

/// Fonts (Pango syntax).
pub mod fonts {
    /// The variant itself (ñ, á…).
    pub const CANDIDATE: &str = "Sans 15";
    /// The small number under each variant.
    pub const HINT: &str = "Sans Bold 7";
}

/// Popup measurements in logical pixels (multiplied by the output scale).
pub mod layout {
    pub const CELL_WIDTH: i32 = 34;
    pub const CELL_HEIGHT: i32 = 44;
    /// Space between the popup border and the cells.
    pub const PADDING: i32 = 5;
    /// Space between cells.
    pub const GAP: i32 = 3;
    pub const CORNER_RADIUS: f64 = 8.0;
    pub const CELL_CORNER_RADIUS: f64 = 5.0;
}
