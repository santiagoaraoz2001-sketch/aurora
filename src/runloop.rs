//! Main I/O orchestration: spawns the child in a PTY, runs the parser, forwards
//! stdin, and propagates the exit code.
//!
//! Three threads:
//!   - child reader: pulls bytes from the PTY master and pushes to a channel
//!   - stdin forwarder: pulls bytes from parent stdin and writes to PTY master
//!   - main: drains the channels through the vte parser, manages flush timing
//!
//! No async runtime. `mpsc::Receiver::recv_timeout` provides the 16ms idle
//! timer for free.

use anyhow::Result;
use portable_pty::PtySize;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::anim::Spinner;
use crate::env;
use crate::parser::Performer;
use crate::pty;
use crate::rules::RuleSet;
use crate::theme::Theme;

const IDLE_FLUSH_MS: u64 = 16;

/// Run the wrapped command, colorizing its output until it exits. Returns the
/// child's exit code (0 on success, non-zero on failure, 128+signum if killed).
pub fn run(argv: Vec<String>, theme: Theme) -> Result<i32> {
    // Determine the command basename for per-command rule scoping.
    let cmd_base = std::path::Path::new(&argv[0])
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let rules = Arc::new(RuleSet::for_command(&cmd_base));
    let theme = Arc::new(theme);

    // Open PTY at the current parent terminal size.
    let (cols, rows) = pty::parent_size();
    let mut session = pty::spawn(&argv, cols, rows)?;

    // SIGWINCH handling: install a flag-based signal hook that we poll on the
    // 16ms idle tick. signal-hook's `SigId::register` is async-signal-safe and
    // just sets the atomic. Resizing the master must happen on a normal
    // thread (not in the signal handler), so we poll the flag in the loop.
    let winch_pending = Arc::new(AtomicBool::new(false));
    let _winch_sig =
        signal_hook::flag::register(signal_hook::consts::SIGWINCH, Arc::clone(&winch_pending)).ok(); // None on platforms that don't support SIGWINCH; that's fine.

    // Channels: child bytes → main, stdin bytes → pty master.
    let (child_tx, child_rx): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = mpsc::channel();
    let (stdin_tx, stdin_rx): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = mpsc::channel();

    // Child reader thread.
    let mut reader = std::mem::replace(&mut session.reader, Box::new(std::io::empty()));
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if child_tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        // Sender dropped on thread exit signals EOF to the main loop.
    });

    // Stdin forwarder thread.
    thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();
        let mut buf = [0u8; 1024];
        loop {
            match handle.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if stdin_tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Stdout writer for the performer. We open a separate handle so the parser
    // can flush independently of the main thread's println usage.
    let stdout: Box<dyn Write + Send> = Box::new(std::io::stdout());

    let anim_enabled = env::animations_enabled();
    let theme_for_anim = (*theme).clone();
    let mut performer = Performer::new(stdout, rules, Arc::clone(&theme), anim_enabled);
    let mut parser = vte::Parser::new();

    // Spinner: only enable if animations are on AND we have a real row count.
    // The spinner draws to its own stdout handle so it doesn't interfere with
    // the performer's buffered writes.
    // NOTE: spinner is OPT-IN for v0.1 — even with animations enabled, the
    // spinner is disabled unless the user sets AURORA_SPINNER=1. The error
    // flash is on by default; the spinner is the riskier feature pending
    // wider testing across terminals/multiplexers.
    let spinner_enabled = anim_enabled && std::env::var_os("AURORA_SPINNER").is_some();
    let mut spinner = Spinner::new(spinner_enabled, rows);
    let mut spinner_out = std::io::stdout();

    // We can't write to the PTY from the main loop because the writer is owned
    // by the session. Move the writer into a dedicated thread that drains
    // stdin_rx → pty master.
    let mut writer = std::mem::replace(&mut session.writer, Box::new(std::io::sink()));
    thread::spawn(move || {
        while let Ok(bytes) = stdin_rx.recv() {
            if writer.write_all(&bytes).is_err() {
                break;
            }
            let _ = writer.flush();
        }
    });

    // Main loop: drain child bytes through the parser with a periodic flush.
    let timeout = Duration::from_millis(IDLE_FLUSH_MS);
    loop {
        // Handle SIGWINCH first so a resize that arrives mid-burst doesn't get
        // delayed indefinitely behind output.
        if winch_pending.swap(false, Ordering::SeqCst) {
            let (cols, rows) = pty::parent_size();
            let _ = session.master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
            spinner.on_resize(cols, rows);
        }
        match child_rx.recv_timeout(timeout) {
            Ok(bytes) => {
                parser.advance(&mut performer, &bytes);
                // If the parser entered passthrough mid-burst, tear the
                // spinner down immediately so we don't draw on top of a TUI.
                if performer.is_passthrough() {
                    spinner.teardown(&mut spinner_out);
                } else {
                    spinner.on_output(&mut spinner_out, &theme_for_anim);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                // Idle: flush any pending line so prompts without newlines
                // (Password:, Continue? [y/N]) appear on time.
                if performer.has_pending() {
                    performer.flush_line();
                }
                // Tick the spinner. Only does work when animations enabled.
                if !performer.is_passthrough() {
                    spinner.on_tick(&mut spinner_out, &theme_for_anim);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                // Child reader thread exited → child closed stdout/stderr.
                break;
            }
        }
    }
    // Final flush.
    performer.flush_line();
    spinner.teardown(&mut spinner_out);

    // Wait for the child and propagate its exit code.
    let status = session.child.wait()?;
    let code = status.exit_code() as i32;
    Ok(code)
}
