//! Environment-based decisions: should aurora colorize anything at all?
//!
//! Centralizes every "is colorization appropriate here?" check so the rest of
//! the codebase never duplicates the logic. Cheap, no allocation.

use std::env;
use std::io::IsTerminal;

/// Result of asking "should aurora apply any colorization right now?"
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ColorizeMode {
    /// Apply colorization. Truecolor target.
    Full,
    /// Skip everything. Bypass PTY entirely, exec the child directly.
    Bypass,
}

/// Inspect the environment and decide whether to colorize.
///
/// Bypasses (returns `Bypass`) when ANY of the following hold:
///   - stdout is not a TTY (output is being piped)
///   - `NO_COLOR` is set (https://no-color.org)
///   - `AURORA_DISABLE` is set
///   - `TERM` is "dumb" or unset
///   - `CI` is set (most CI runners are non-interactive even with a TTY)
///
/// Otherwise returns `Full`. We deliberately do NOT downgrade to 256-color or
/// 16-color: every modern terminal supports truecolor and the `bat`/`delta`
/// ecosystem has converged on this policy.
pub fn colorize_mode() -> ColorizeMode {
    if !std::io::stdout().is_terminal() {
        return ColorizeMode::Bypass;
    }
    if env::var_os("NO_COLOR").is_some() {
        return ColorizeMode::Bypass;
    }
    if env::var_os("AURORA_DISABLE").is_some() {
        return ColorizeMode::Bypass;
    }
    if env::var_os("CI").is_some() {
        return ColorizeMode::Bypass;
    }
    match env::var("TERM").as_deref() {
        Ok("dumb") | Ok("") | Err(_) => return ColorizeMode::Bypass,
        _ => {}
    }
    ColorizeMode::Full
}

/// Should animations be active? Always implies `colorize_mode == Full`.
/// Additional gates:
///   - `AURORA_NO_ANIM` env var
///   - inside a multiplexer (`TMUX` or `STY`) — fail open, multiplexer scroll
///     region semantics are unreliable
pub fn animations_enabled() -> bool {
    if matches!(colorize_mode(), ColorizeMode::Bypass) {
        return false;
    }
    if env::var_os("AURORA_NO_ANIM").is_some() {
        return false;
    }
    if env::var_os("TMUX").is_some() || env::var_os("STY").is_some() {
        return false;
    }
    true
}
