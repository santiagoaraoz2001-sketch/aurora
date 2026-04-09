//! Animation system: idle spinner and first-error flash.
//!
//! ## Spinner
//!
//! When the wrapped command produces no output for >`IDLE_THRESHOLD_MS`, aurora
//! displays a small spinner at the bottom of the terminal indicating that the
//! command is still running. The spinner uses Braille characters and the
//! theme's accent color.
//!
//! Cursor corruption is avoided via the "reserved bottom row" trick: at
//! spinner-enable time we set DECSTBM to `[1, rows-1]`, which restricts the
//! scroll region so normal output never overwrites the bottom row. We draw
//! the spinner at fixed position `(rows, 1)` using DECSC/DECRC to save and
//! restore the cursor. The `ScrollRegion` RAII guard restores the full
//! region on Drop, even on panic.
//!
//! ## First-error flash
//!
//! When the FIRST line containing an error pattern is about to be emitted on
//! a fresh command run, aurora wraps it in DECSET 2026 (synchronized output)
//! and inverse video so the line appears as an atomic flash. Subsequent error
//! lines are colorized normally without the flash.
//!
//! ## Multiplexer fail-open
//!
//! Inside `tmux` or `screen` (`$TMUX` / `$STY` set), the spinner is disabled
//! entirely — multiplexer scroll-region semantics are unreliable. The error
//! flash still works because DECSET 2026 is private-mode and unsupported
//! terminals ignore it.

use crate::theme::Theme;
use std::io::Write;
use std::time::{Duration, Instant};

/// Idle threshold before the spinner appears.
pub const IDLE_THRESHOLD_MS: u64 = 500;

/// Spinner frame interval (12.5 fps).
pub const FRAME_INTERVAL_MS: u64 = 80;

/// Braille spinner frames.
pub const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Debug, Clone, Copy)]
enum SpinnerState {
    Hidden,
    WaitingForIdle { last_output: Instant },
    Spinning { frame: usize, last_tick: Instant },
}

/// Spinner state machine + writer for the bottom row.
pub struct Spinner {
    state: SpinnerState,
    enabled: bool,
    /// Cached terminal rows for the reserved-row position.
    rows: u16,
}

impl Spinner {
    pub fn new(enabled: bool, rows: u16) -> Self {
        Self {
            state: SpinnerState::Hidden,
            enabled,
            rows,
        }
    }

    /// Notify the spinner that the child produced output. Resets the idle
    /// timer or, if the spinner was visible, hides it.
    pub fn on_output(&mut self, out: &mut dyn Write, _theme: &Theme) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        match self.state {
            SpinnerState::Hidden | SpinnerState::WaitingForIdle { .. } => {
                self.state = SpinnerState::WaitingForIdle { last_output: now };
            }
            SpinnerState::Spinning { .. } => {
                // Erase the spinner and release the scroll region.
                self.hide(out);
                self.state = SpinnerState::WaitingForIdle { last_output: now };
            }
        }
    }

    /// 16ms tick from the runloop. Either does nothing, advances the spinner
    /// frame, or transitions Hidden→Visible.
    pub fn on_tick(&mut self, out: &mut dyn Write, theme: &Theme) {
        if !self.enabled {
            return;
        }
        let now = Instant::now();
        match self.state {
            SpinnerState::Hidden => {}
            SpinnerState::WaitingForIdle { last_output } => {
                if now.duration_since(last_output) >= Duration::from_millis(IDLE_THRESHOLD_MS) {
                    self.show(out, theme);
                    self.state = SpinnerState::Spinning {
                        frame: 0,
                        last_tick: now,
                    };
                }
            }
            SpinnerState::Spinning { frame, last_tick } => {
                if now.duration_since(last_tick) >= Duration::from_millis(FRAME_INTERVAL_MS) {
                    let next_frame = (frame + 1) % FRAMES.len();
                    self.draw_frame(out, theme, next_frame);
                    self.state = SpinnerState::Spinning {
                        frame: next_frame,
                        last_tick: now,
                    };
                }
            }
        }
    }

    /// Forcefully hide the spinner — used when passthrough mode begins or the
    /// child exits.
    pub fn teardown(&mut self, out: &mut dyn Write) {
        if !self.enabled {
            return;
        }
        if matches!(self.state, SpinnerState::Spinning { .. }) {
            self.hide(out);
        }
        self.state = SpinnerState::Hidden;
    }

    /// Update the cached rows count when the parent terminal resizes.
    pub fn on_resize(&mut self, _cols: u16, rows: u16) {
        self.rows = rows;
    }

    fn show(&mut self, out: &mut dyn Write, theme: &Theme) {
        // Reserve the bottom row by shrinking the scroll region.
        // ESC [ 1 ; <rows-1> r
        // Then draw the initial frame.
        if self.rows < 2 {
            return; // tiny terminal — skip
        }
        let _ = write!(out, "\x1b[1;{}r", self.rows - 1);
        self.draw_frame(out, theme, 0);
    }

    fn draw_frame(&self, out: &mut dyn Write, theme: &Theme, frame: usize) {
        if self.rows < 2 {
            return;
        }
        // Begin synchronized output, save cursor, jump to bottom row, erase,
        // print frame, restore cursor, end sync.
        let _ = out.write_all(BSU);
        let _ = out.write_all(b"\x1b7"); // DECSC save cursor
        let _ = write!(out, "\x1b[{};1H", self.rows); // jump to row N, col 1
        let _ = out.write_all(b"\x1b[2K"); // erase line
                                           // Color the spinner with the theme's accent.
        let mut buf = Vec::new();
        theme.accent.open(&mut buf);
        let _ = out.write_all(&buf);
        let _ = out.write_all(FRAMES[frame].as_bytes());
        let _ = out.write_all(b" running");
        let _ = out.write_all(crate::theme::SGR_RESET);
        let _ = out.write_all(b"\x1b8"); // DECRC restore cursor
        let _ = out.write_all(ESU);
        let _ = out.flush();
    }

    fn hide(&self, out: &mut dyn Write) {
        // Begin sync, save cursor, jump to bottom row, erase, restore cursor,
        // restore scroll region, end sync.
        let _ = out.write_all(BSU);
        let _ = out.write_all(b"\x1b7");
        let _ = write!(out, "\x1b[{};1H", self.rows);
        let _ = out.write_all(b"\x1b[2K");
        let _ = out.write_all(b"\x1b8");
        let _ = out.write_all(b"\x1b[r"); // restore full scroll region
        let _ = out.write_all(ESU);
        let _ = out.flush();
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        // Best-effort cleanup. If the runloop panics with the spinner visible,
        // the scroll region is restored here so the user's terminal isn't left
        // in a weird state.
        if matches!(self.state, SpinnerState::Spinning { .. }) {
            let mut stderr = std::io::stderr();
            let _ = stderr.write_all(b"\x1b[r"); // restore scroll region
            let _ = write!(stderr, "\x1b[{};1H\x1b[2K", self.rows);
            let _ = stderr.flush();
        }
    }
}

/// Begin Synchronized Update (DECSET 2026).
pub const BSU: &[u8] = b"\x1b[?2026h";

/// End Synchronized Update (DECRST 2026).
pub const ESU: &[u8] = b"\x1b[?2026l";

/// Wrap a colorized line in DECSET 2026 + inverse video so it renders
/// atomically as a "flash". Used for the first error line of a command run.
///
/// `colorized_bytes` should already include any SGR codes from the engine.
pub fn flash_error_line(out: &mut Vec<u8>, colorized_bytes: &[u8]) {
    out.extend_from_slice(BSU);
    out.extend_from_slice(b"\x1b[7m"); // inverse video on
    out.extend_from_slice(colorized_bytes);
    out.extend_from_slice(b"\x1b[27m"); // inverse video off
    out.extend_from_slice(ESU);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_wraps_with_sync_and_inverse() {
        let mut out = Vec::new();
        flash_error_line(&mut out, b"error: boom");
        assert!(out.starts_with(BSU));
        assert!(out.ends_with(ESU));
        assert!(out.windows(4).any(|w| w == b"\x1b[7m"));
        assert!(out.windows(5).any(|w| w == b"\x1b[27m"));
    }

    #[test]
    fn spinner_disabled_is_inert() {
        let mut s = Spinner::new(false, 24);
        let mut out = Vec::new();
        let theme = crate::theme::tokyo_night();
        s.on_tick(&mut out, &theme);
        assert!(out.is_empty());
    }
}
