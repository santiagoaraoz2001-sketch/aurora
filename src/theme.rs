//! Color theme: semantic roles → ANSI color codes.
//!
//! Aurora uses the terminal's own 16-color palette (ANSI slots 0–15) rather
//! than hardcoded RGB. This means aurora's output automatically matches
//! whatever theme the user has configured in their terminal — Tokyo Night,
//! Catppuccin, Dracula, Solarized, Gruvbox, the default, anything. No
//! detection, no config, no palette files. When the user changes their
//! Ghostty / iTerm / kitty / wezterm theme, aurora's output updates with it.
//!
//! The built-in "auto" theme uses bright variants + bold on critical roles
//! (error, URL, path) to ensure high contrast on any palette, including the
//! plain default terminal palette where nothing has been customized.
//!
//! A `Theme` maps each `Role` to a `Style`. Styles are written to a
//! pre-allocated `Vec<u8>` to avoid per-line allocations on the hot path.

use std::io::Write;

/// Semantic role assigned to a matched span. The theme maps each role to a
/// concrete style. New roles must be added to `Theme::style_for` as well.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum Role {
    Error,
    Warning,
    Success,
    Path,
    Url,
    Number,
    Hash,
    Frame,
    Info,
    Dim,
    Accent,
    Ip,
    Json,
}

/// Standard ANSI color palette (16 slots + default). The terminal's active
/// theme determines what RGB value each slot renders as — aurora never
/// commits to a specific hue, so its output matches whatever palette the
/// user has configured in their terminal emulator.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AnsiColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    /// Inherit the terminal's default foreground.
    Default,
}

impl AnsiColor {
    /// The SGR foreground code for this color. Returns `None` for `Default`
    /// (no color code is emitted, letting the terminal use its foreground).
    pub fn sgr_fg(self) -> Option<u8> {
        match self {
            AnsiColor::Default => None,
            AnsiColor::Black => Some(30),
            AnsiColor::Red => Some(31),
            AnsiColor::Green => Some(32),
            AnsiColor::Yellow => Some(33),
            AnsiColor::Blue => Some(34),
            AnsiColor::Magenta => Some(35),
            AnsiColor::Cyan => Some(36),
            AnsiColor::White => Some(37),
            AnsiColor::BrightBlack => Some(90),
            AnsiColor::BrightRed => Some(91),
            AnsiColor::BrightGreen => Some(92),
            AnsiColor::BrightYellow => Some(93),
            AnsiColor::BrightBlue => Some(94),
            AnsiColor::BrightMagenta => Some(95),
            AnsiColor::BrightCyan => Some(96),
            AnsiColor::BrightWhite => Some(97),
        }
    }
}

/// Concrete style: an ANSI color slot plus optional attributes. The actual
/// RGB hue of `color` is determined by the terminal's active theme — aurora
/// never hardcodes colors.
#[derive(Copy, Clone, Debug)]
pub struct Style {
    pub color: AnsiColor,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Style {
    pub const fn new(color: AnsiColor) -> Self {
        Self {
            color,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
        }
    }
    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub const fn dim(mut self) -> Self {
        self.dim = true;
        self
    }
    pub const fn underline(mut self) -> Self {
        self.underline = true;
        self
    }
    pub const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// Write the SGR opening sequence for this style into `out`. No allocation.
    /// Emits `ESC [ <attrs> ; <color> m` using standard ANSI color codes so
    /// the terminal's palette determines the rendered hue.
    pub fn open(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"\x1b[");
        let mut first = true;

        // Helper: push a ';' separator if we've already written something,
        // then write a single-byte SGR parameter.
        let mut put = |byte: u8, buf: &mut Vec<u8>, first: &mut bool| {
            if !*first {
                buf.push(b';');
            }
            buf.push(byte);
            *first = false;
        };

        if self.bold {
            put(b'1', out, &mut first);
        }
        if self.dim {
            put(b'2', out, &mut first);
        }
        if self.italic {
            put(b'3', out, &mut first);
        }
        if self.underline {
            put(b'4', out, &mut first);
        }

        // Color (if any). 2-digit SGR codes so we use `write!` not `put`.
        if let Some(sgr) = self.color.sgr_fg() {
            if !first {
                out.push(b';');
            }
            let _ = write!(out, "{}", sgr);
            first = false;
        }

        if first {
            // No attributes and no color → emit ESC [ 0 m (reset, effectively
            // a no-op wrapper). Defensive: `auto()` always sets at least a
            // color on non-JSON roles, but we handle it for correctness.
            out.push(b'0');
        }
        out.push(b'm');
    }
}

/// SGR reset (closes any opened style).
pub const SGR_RESET: &[u8] = b"\x1b[0m";

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub error: Style,
    pub warning: Style,
    pub success: Style,
    pub path: Style,
    pub url: Style,
    pub number: Style,
    pub hash: Style,
    pub frame: Style,
    pub info: Style,
    pub dim: Style,
    pub accent: Style,
    pub ip: Style,
    pub json: Style,
}

impl Theme {
    pub fn style_for(&self, role: Role) -> &Style {
        match role {
            Role::Error => &self.error,
            Role::Warning => &self.warning,
            Role::Success => &self.success,
            Role::Path => &self.path,
            Role::Url => &self.url,
            Role::Number => &self.number,
            Role::Hash => &self.hash,
            Role::Frame => &self.frame,
            Role::Info => &self.info,
            Role::Dim => &self.dim,
            Role::Accent => &self.accent,
            Role::Ip => &self.ip,
            Role::Json => &self.json,
        }
    }

    /// Resolve a built-in theme by name. Currently there is only one built-in
    /// theme — `auto` — which uses ANSI color slots and therefore adapts
    /// automatically to the terminal's active palette. Legacy names
    /// (`tokyo-night`, `catppuccin-mocha`, `dracula`) are accepted as aliases
    /// but all resolve to `auto`: aurora no longer ships hardcoded RGB
    /// palettes because they would clash with the user's own terminal theme.
    pub fn by_name(_name: &str) -> Self {
        auto()
    }
}

/// The default (and only) built-in theme. Uses ANSI color slots 0–15 so the
/// terminal's active palette determines the actual hues.
///
/// Design: bright variants + bold on critical roles (error, URL, path) for
/// high contrast on any palette including the plain default. Subtle dim grey
/// for long incidental spans (hashes, stack frames) so they don't dominate.
pub fn auto() -> Theme {
    use AnsiColor::*;
    Theme {
        name: "auto",
        error: Style::new(BrightRed).bold(),
        warning: Style::new(BrightYellow),
        success: Style::new(BrightGreen),
        path: Style::new(BrightBlue).underline(),
        url: Style::new(BrightCyan).underline(),
        number: Style::new(Yellow),
        hash: Style::new(Magenta).dim(),
        frame: Style::new(BrightBlack).dim(),
        info: Style::new(Cyan),
        dim: Style::new(BrightBlack),
        accent: Style::new(BrightMagenta),
        ip: Style::new(Green),
        json: Style::new(Default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_open_emits_ansi_sgr() {
        let mut out = Vec::new();
        Style::new(AnsiColor::BrightRed).bold().open(&mut out);
        assert_eq!(&out[..], b"\x1b[1;91m");
    }

    #[test]
    fn style_open_normal_color() {
        let mut out = Vec::new();
        Style::new(AnsiColor::Yellow).open(&mut out);
        assert_eq!(&out[..], b"\x1b[33m");
    }

    #[test]
    fn style_open_underlined_blue() {
        let mut out = Vec::new();
        Style::new(AnsiColor::BrightBlue).underline().open(&mut out);
        assert_eq!(&out[..], b"\x1b[4;94m");
    }

    #[test]
    fn style_open_default_color_no_attrs_is_reset() {
        let mut out = Vec::new();
        Style::new(AnsiColor::Default).open(&mut out);
        // No attributes and no color → `ESC [ 0 m` (reset sentinel).
        assert_eq!(&out[..], b"\x1b[0m");
    }

    #[test]
    fn auto_theme_name_is_auto() {
        assert_eq!(auto().name, "auto");
    }

    #[test]
    fn by_name_always_returns_auto() {
        assert_eq!(Theme::by_name("tokyo-night").name, "auto");
        assert_eq!(Theme::by_name("dracula").name, "auto");
        assert_eq!(Theme::by_name("catppuccin-mocha").name, "auto");
        assert_eq!(Theme::by_name("literally-anything").name, "auto");
    }
}
