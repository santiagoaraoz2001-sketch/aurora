//! Color theme: semantic roles → ANSI SGR codes.
//!
//! A `Theme` maps each `Role` to a `Style`. Styles are written to a
//! pre-allocated `Vec<u8>` to avoid per-line allocations on the hot path.
//!
//! All themes use truecolor (24-bit RGB SGR `38;2;r;g;b`). If the user's
//! terminal does not support truecolor, the env gate in `env.rs` returns
//! `Bypass` and we never touch this module.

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

/// Concrete style: truecolor RGB plus optional attributes.
#[derive(Copy, Clone, Debug, Default)]
pub struct Style {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Style {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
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

    /// Write the SGR opening sequence for this style into `out`. No allocation.
    pub fn open(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"\x1b[");
        let mut wrote_attr = false;
        let push = |c: &str, out: &mut Vec<u8>, wrote: &mut bool| {
            if *wrote {
                out.push(b';');
            }
            out.extend_from_slice(c.as_bytes());
            *wrote = true;
        };
        if self.bold {
            push("1", out, &mut wrote_attr);
        }
        if self.dim {
            push("2", out, &mut wrote_attr);
        }
        if self.italic {
            push("3", out, &mut wrote_attr);
        }
        if self.underline {
            push("4", out, &mut wrote_attr);
        }
        if wrote_attr {
            out.push(b';');
        }
        let _ = write!(out, "38;2;{};{};{}m", self.r, self.g, self.b);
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

    /// Resolve a built-in theme by name. Falls back to Tokyo Night.
    pub fn by_name(name: &str) -> Self {
        match name {
            "catppuccin-mocha" | "catppuccin" | "mocha" => catppuccin_mocha(),
            "dracula" => dracula(),
            _ => tokyo_night(),
        }
    }
}

/// Tokyo Night Storm — default theme. Matches the user's Ghostty + Starship.
pub fn tokyo_night() -> Theme {
    Theme {
        name: "tokyo-night",
        error: Style::rgb(0xf7, 0x76, 0x8e).bold(), // red
        warning: Style::rgb(0xe0, 0xaf, 0x68),      // yellow
        success: Style::rgb(0x9e, 0xce, 0x6a),      // green
        path: Style::rgb(0x7a, 0xa2, 0xf7).underline(), // blue
        url: Style::rgb(0x7d, 0xcf, 0xff).underline(), // cyan
        number: Style::rgb(0xff, 0x9e, 0x64),       // orange
        hash: Style::rgb(0xbb, 0x9a, 0xf7).dim(),   // magenta
        frame: Style::rgb(0x56, 0x5f, 0x89).dim(),  // grey
        info: Style::rgb(0x7d, 0xcf, 0xff),         // cyan
        dim: Style::rgb(0x56, 0x5f, 0x89).dim(),
        accent: Style::rgb(0xbb, 0x9a, 0xf7),
        ip: Style::rgb(0x73, 0xda, 0xca), // teal
        json: Style::rgb(0xc0, 0xca, 0xf5),
    }
}

/// Catppuccin Mocha — matches the user's vivid LS_COLORS and FZF theme.
pub fn catppuccin_mocha() -> Theme {
    Theme {
        name: "catppuccin-mocha",
        error: Style::rgb(0xf3, 0x8b, 0xa8).bold(),
        warning: Style::rgb(0xf9, 0xe2, 0xaf),
        success: Style::rgb(0xa6, 0xe3, 0xa1),
        path: Style::rgb(0x89, 0xb4, 0xfa).underline(),
        url: Style::rgb(0x74, 0xc7, 0xec).underline(),
        number: Style::rgb(0xfa, 0xb3, 0x87),
        hash: Style::rgb(0xcb, 0xa6, 0xf7).dim(),
        frame: Style::rgb(0x58, 0x5b, 0x70).dim(),
        info: Style::rgb(0x89, 0xdc, 0xeb),
        dim: Style::rgb(0x6c, 0x70, 0x86).dim(),
        accent: Style::rgb(0xcb, 0xa6, 0xf7),
        ip: Style::rgb(0x94, 0xe2, 0xd5),
        json: Style::rgb(0xcd, 0xd6, 0xf4),
    }
}

/// Dracula — matches the user's delta git diff theme.
pub fn dracula() -> Theme {
    Theme {
        name: "dracula",
        error: Style::rgb(0xff, 0x55, 0x55).bold(),
        warning: Style::rgb(0xf1, 0xfa, 0x8c),
        success: Style::rgb(0x50, 0xfa, 0x7b),
        path: Style::rgb(0x8b, 0xe9, 0xfd).underline(),
        url: Style::rgb(0x8b, 0xe9, 0xfd).underline(),
        number: Style::rgb(0xff, 0xb8, 0x6c),
        hash: Style::rgb(0xbd, 0x93, 0xf9).dim(),
        frame: Style::rgb(0x62, 0x72, 0xa4).dim(),
        info: Style::rgb(0x8b, 0xe9, 0xfd),
        dim: Style::rgb(0x62, 0x72, 0xa4).dim(),
        accent: Style::rgb(0xff, 0x79, 0xc6),
        ip: Style::rgb(0x50, 0xfa, 0x7b),
        json: Style::rgb(0xf8, 0xf8, 0xf2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_open_emits_sgr_truecolor() {
        let mut out = Vec::new();
        Style::rgb(0xff, 0x00, 0x80).bold().open(&mut out);
        assert_eq!(&out[..], b"\x1b[1;38;2;255;0;128m");
    }

    #[test]
    fn style_open_with_no_attrs() {
        let mut out = Vec::new();
        Style::rgb(0x12, 0x34, 0x56).open(&mut out);
        assert_eq!(&out[..], b"\x1b[38;2;18;52;86m");
    }

    #[test]
    fn theme_by_name_falls_back_to_tokyo_night() {
        assert_eq!(Theme::by_name("does-not-exist").name, "tokyo-night");
        assert_eq!(Theme::by_name("dracula").name, "dracula");
        assert_eq!(Theme::by_name("catppuccin-mocha").name, "catppuccin-mocha");
    }
}
