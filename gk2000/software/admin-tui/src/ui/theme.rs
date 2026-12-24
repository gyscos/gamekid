//! The colours and the themes.
//!
//! The colours carry meaning: [`OK`] (free, online, saved), [`WARN`] (waiting, the wait for a
//! cartridge, a clock that is off), [`ALERT`] (done for the day, a missing cartridge, a revoked
//! token, an error), [`LIVE`] (playing now, the live tail) and [`UNLIMITED`]. Each of them has a
//! contrast of at least 4.5:1 against [`VIEW`], [`DIALOG`] and [`HIGHLIGHT`].

use cursive::style::{
    BorderStyle, Color, ColorStyle, Effect, Effects, Palette, PaletteColor, PaletteStyle, Style,
};
use cursive::theme::Theme;

/// Behind every layer.
const BACKGROUND: Color = Color::Rgb(0x0f, 0x12, 0x17);
/// The main screen and its panels.
pub const VIEW: Color = Color::Rgb(0x16, 0x1a, 0x22);
/// Dialogs, a little lighter than the screen under them.
pub const DIALOG: Color = Color::Rgb(0x1f, 0x24, 0x30);
const SHADOW: Color = Color::Rgb(0x07, 0x09, 0x0c);
pub const TEXT: Color = Color::Rgb(0xd8, 0xde, 0xe9);
/// Labels, column headers, hints and times.
pub const MUTED: Color = Color::Rgb(0x97, 0xa1, 0xb3);
/// Panel frames (decoration only).
const BORDER: Color = Color::Rgb(0x4a, 0x53, 0x66);
/// Titles, the current tab and the keys in the footer.
pub const ACCENT: Color = Color::Rgb(0x82, 0xaa, 0xff);
/// The background of the selected row or button.
pub const HIGHLIGHT: Color = Color::Rgb(0x23, 0x30, 0x48);
/// The background of the selected row of a list without the focus.
const HIGHLIGHT_INACTIVE: Color = Color::Rgb(0x1d, 0x23, 0x30);
/// The background of a text field.
pub const FIELD: Color = Color::Rgb(0x26, 0x2d, 0x3b);
/// The empty part of a meter.
pub const TRACK: Color = Color::Rgb(0x2a, 0x31, 0x40);

pub const OK: Color = Color::Rgb(0x8f, 0xd1, 0x8a);
pub const WARN: Color = Color::Rgb(0xe8, 0xc0, 0x6a);
pub const ALERT: Color = Color::Rgb(0xff, 0x8f, 0x95);
pub const LIVE: Color = Color::Rgb(0x6c, 0xc7, 0xe6);
pub const UNLIMITED: Color = Color::Rgb(0xc3, 0xa6, 0xf0);

/// The theme of the application.
pub fn main() -> Theme {
    let mut palette = Palette::retro();
    palette[PaletteColor::Background] = BACKGROUND;
    palette[PaletteColor::View] = VIEW;
    palette[PaletteColor::Shadow] = SHADOW;
    palette[PaletteColor::Primary] = TEXT;
    palette[PaletteColor::Secondary] = MUTED;
    palette[PaletteColor::Tertiary] = BORDER;
    palette[PaletteColor::TitlePrimary] = ACCENT;
    palette[PaletteColor::TitleSecondary] = MUTED;
    palette[PaletteColor::Highlight] = HIGHLIGHT;
    palette[PaletteColor::HighlightInactive] = HIGHLIGHT_INACTIVE;
    palette[PaletteColor::HighlightText] = TEXT;
    // No reverse video: the spans of a selected row keep their own colours (the player's swatch,
    // the standing) on the highlight background.
    palette[PaletteStyle::Highlight] = Style {
        color: ColorStyle::new(TEXT, HIGHLIGHT),
        effects: Effects::only(Effect::Bold),
    };
    palette[PaletteStyle::HighlightInactive] = ColorStyle::new(TEXT, HIGHLIGHT_INACTIVE).into();
    palette[PaletteStyle::EditableText] = ColorStyle::new(TEXT, FIELD).into();
    palette[PaletteStyle::EditableTextInactive] = ColorStyle::new(MUTED, FIELD).into();
    palette[PaletteStyle::EditableTextCursor] = Style {
        color: ColorStyle::new(TEXT, FIELD),
        effects: Effects::only(Effect::Reverse),
    };
    Theme {
        shadow: true,
        borders: BorderStyle::Simple,
        palette,
    }
}

/// The theme of a dialog's content: [`main`] on the lighter [`DIALOG`] background.
pub fn dialog() -> Theme {
    let mut theme = main();
    theme.palette[PaletteColor::View] = DIALOG;
    theme
}

/// The theme of a panel's frame: cursive draws frames in the text colour, so this one has
/// [`BORDER`] as its text colour. The panel's content goes back to `content`.
pub fn panel_frame() -> Theme {
    let mut theme = main();
    theme.palette[PaletteColor::Primary] = BORDER;
    theme
}

/// The theme of a dialog's frame and buttons: [`dialog`] with [`MUTED`] frames and unfocused
/// buttons.
pub fn dialog_frame() -> Theme {
    let mut theme = dialog();
    theme.palette[PaletteColor::Primary] = MUTED;
    theme
}
