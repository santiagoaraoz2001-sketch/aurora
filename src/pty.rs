//! Thin wrapper around `portable-pty` for spawning a child in a PTY.
//!
//! Aurora does NOT emulate a terminal — it just opens a pseudoterminal pair so
//! the child believes it's talking to a real TTY (preserves color, layout, line
//! discipline, signal generation), and forwards bytes between the parent's
//! stdin/stdout and the master end of the pty.

use anyhow::{Context, Result};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};

/// A spawned child running inside a PTY. Hand back the master reader, writer,
/// the master pty itself (for resize), and the child handle (for wait).
pub struct PtySession {
    pub master: Box<dyn MasterPty + Send>,
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub child: Box<dyn portable_pty::Child + Send + Sync>,
}

/// Spawn `argv[0]` with `argv[1..]` in a fresh PTY of the given size.
///
/// Inherits the parent's environment. Returns the session handle.
pub fn spawn(argv: &[String], cols: u16, rows: u16) -> Result<PtySession> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .context("openpty failed")?;

    let mut cmd = CommandBuilder::new(&argv[0]);
    if argv.len() > 1 {
        cmd.args(&argv[1..]);
    }
    if let Some(cwd) = std::env::current_dir().ok() {
        cmd.cwd(cwd);
    }

    let child = pair
        .slave
        .spawn_command(cmd)
        .context("spawn_command failed")?;

    // Drop the slave so EOF propagates correctly to the master when the child
    // closes its fds. The master is what we read from.
    drop(pair.slave);

    let reader = pair
        .master
        .try_clone_reader()
        .context("try_clone_reader failed")?;
    let writer = pair.master.take_writer().context("take_writer failed")?;

    Ok(PtySession {
        master: pair.master,
        reader,
        writer,
        child,
    })
}

/// Query the parent terminal's current size. Falls back to 80x24 if not a TTY.
pub fn parent_size() -> (u16, u16) {
    crossterm::terminal::size().unwrap_or((80, 24))
}
