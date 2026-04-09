//! Command-line interface — clap derive.
//!
//! Subcommands:
//!   `aurora wrap -- <cmd> [args...]`        run a command, colorize its output
//!   `aurora init <bash|zsh>`                print the shell hook to eval
//!   `aurora allowlist add|remove|list <cmd>` manage the auto-wrap allowlist
//!   `aurora demo`                           print sample colorized output
//!
//! The `wrap` subcommand uses `--` as the separator between aurora's own flags
//! and the wrapped command's flags. This is the only sane way to forward
//! arbitrary argv to a child without flag collisions.

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "aurora",
    version,
    about = "Color-code and animate terminal command output",
    long_about = "Aurora wraps shell commands in a PTY and applies pattern-based ANSI colorization \
                  to errors, warnings, paths, URLs, numbers, and stack frames — while transparently \
                  passing through TUIs and full-screen applications.",
    arg_required_else_help = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Wrap a command and colorize its output.
    Wrap(WrapArgs),

    /// Print the shell integration script for bash or zsh.
    Init {
        /// Which shell to emit the hook for.
        #[arg(value_enum)]
        shell: Shell,
    },

    /// Manage the auto-wrap allowlist (used by the shell hook).
    Allowlist {
        #[command(subcommand)]
        action: AllowlistAction,
    },

    /// Show a curated demo of aurora's colorization.
    Demo,
}

#[derive(clap::Args, Debug)]
pub struct WrapArgs {
    /// Disable all colorization for this run (passthrough only).
    #[arg(long)]
    pub no_color: bool,

    /// Disable animations for this run (still colorizes).
    #[arg(long)]
    pub no_anim: bool,

    /// Theme name. Only `auto` is built in — aurora uses the terminal's own
    /// ANSI palette so colors match your terminal theme automatically.
    /// Legacy theme names are accepted as aliases but all resolve to `auto`.
    #[arg(long, default_value = "auto")]
    pub theme: String,

    /// The command and its arguments. Use `--` to separate.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
    pub argv: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum AllowlistAction {
    /// Add a command to the allowlist.
    Add { cmd: String },
    /// Remove a command from the allowlist.
    Remove { cmd: String },
    /// Print the current allowlist.
    List,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
}
