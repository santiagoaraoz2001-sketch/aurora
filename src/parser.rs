//! `vte::Perform` implementation: the byte-level state machine that decides
//! whether to colorize a line or pass it through raw.
//!
//! ## Architecture
//!
//! Every byte from the child PTY goes through `vte::Parser::advance()`, which
//! calls our `Performer::print` for printable chars, `Performer::execute` for
//! C0 control bytes, `csi_dispatch` for finished CSI sequences, and so on.
//!
//! We maintain a parallel "byte tape" that captures the EXACT bytes the parser
//! consumes for non-print events (CSI/OSC/DCS/APC sequences). On a flush we
//! either:
//!   - emit the buffered tape verbatim (passthrough mode), OR
//!   - colorize the buffered printable text and write the cooked bytes
//!     interleaved with the original control sequences.
//!
//! This is the only way to preserve EVERY escape sequence the child emits
//! while still applying line-level colorization.
//!
//! ## Passthrough triggers
//!
//! The flag flips to `true` when we see:
//!   - DECSET 1049 / 47 / 1047 (alternate screen buffer)
//!   - DECSET 1000 / 1002 / 1003 / 1006 (mouse tracking)
//!   - DECSET 2004 (bracketed paste)
//!   - DCS / APC strings (sixel, Kitty graphics, OSC 1337) — always raw
//!
//! It flips back to `false` when the matching DECRST is observed.

use crate::anim::flash_error_line;
use crate::engine::{colorize_line, line_has_error};
use crate::rules::RuleSet;
use crate::theme::Theme;
use std::io::Write;
use std::sync::Arc;

/// One unit of buffered output: either printable text (which may be colorized)
/// or a raw escape sequence (which must be passed through verbatim).
enum Chunk {
    Text(String),
    Raw(Vec<u8>),
}

pub struct Performer {
    /// Buffered chunks for the current line. Flushed on `\n`, on idle timeout,
    /// or when the line buffer exceeds a size cap.
    chunks: Vec<Chunk>,
    /// True when raw passthrough is active (TUI / mouse tracking / DCS / etc.).
    passthrough: bool,
    /// Stdout writer for the parent terminal.
    stdout: Box<dyn Write + Send>,
    /// Compiled rule set.
    rules: Arc<RuleSet>,
    /// Active theme.
    theme: Arc<Theme>,
    /// Reusable scratch buffer for colorize output.
    scratch: Vec<u8>,
    /// Reusable scratch buffer for the colorized line bytes (used by error flash).
    colorized_scratch: Vec<u8>,
    /// Tracks how much printable text we have buffered (for the 16KB cap).
    text_bytes: usize,
    /// True after the first error line has been flashed (one-shot per session).
    first_error_seen: bool,
    /// Whether animations are enabled (gates the error flash).
    anim_enabled: bool,
    /// Whether the parser is currently in passthrough mode (used by runloop).
    pub passthrough_state: bool,
}

impl Performer {
    pub fn new(
        stdout: Box<dyn Write + Send>,
        rules: Arc<RuleSet>,
        theme: Arc<Theme>,
        anim_enabled: bool,
    ) -> Self {
        Self {
            chunks: Vec::with_capacity(8),
            passthrough: false,
            stdout,
            rules,
            theme,
            scratch: Vec::with_capacity(4096),
            colorized_scratch: Vec::with_capacity(1024),
            text_bytes: 0,
            first_error_seen: false,
            anim_enabled,
            passthrough_state: false,
        }
    }

    /// True if we are currently passing bytes through unchanged.
    pub fn is_passthrough(&self) -> bool {
        self.passthrough
    }

    /// Maximum buffered text bytes before we force-flush. Anything longer than
    /// this is probably not human-readable, and we don't want a regex to chew
    /// on a megabyte of base64.
    const MAX_LINE_BYTES: usize = 16 * 1024;

    /// Force-flush whatever is in the line buffer. Used by:
    /// - newline arrival
    /// - the runloop's idle timer (for prompts that lack a trailing newline)
    /// - just before raw passthrough begins
    /// - end of stream
    pub fn flush_line(&mut self) {
        if self.chunks.is_empty() {
            return;
        }
        self.scratch.clear();
        // We need to make decisions about the line as a whole (first-error
        // flash), so do a quick pass to find the largest text chunk to test.
        // This isn't perfect — a line could be split across multiple text
        // chunks by inline CSI codes — but it's correct in the common case
        // where a line is a single text chunk.
        let chunks = std::mem::take(&mut self.chunks);
        for chunk in chunks {
            match chunk {
                Chunk::Text(s) => {
                    if self.passthrough {
                        self.scratch.extend_from_slice(s.as_bytes());
                    } else if self.anim_enabled
                        && !self.first_error_seen
                        && line_has_error(&s, &self.rules)
                    {
                        // First-error flash: colorize into a temp buffer, then
                        // wrap with DECSET 2026 + inverse video.
                        self.colorized_scratch.clear();
                        colorize_line(&s, &self.rules, &self.theme, &mut self.colorized_scratch);
                        flash_error_line(&mut self.scratch, &self.colorized_scratch);
                        self.first_error_seen = true;
                    } else {
                        colorize_line(&s, &self.rules, &self.theme, &mut self.scratch);
                    }
                }
                Chunk::Raw(bytes) => {
                    self.scratch.extend_from_slice(&bytes);
                }
            }
        }
        let _ = self.stdout.write_all(&self.scratch);
        let _ = self.stdout.flush();
        self.text_bytes = 0;
        // Sync passthrough_state for the runloop to read.
        self.passthrough_state = self.passthrough;
    }

    /// True if there is buffered text waiting to be flushed.
    pub fn has_pending(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// Append a printable char to the current text chunk (or start a new one).
    fn append_char(&mut self, c: char) {
        let last_is_text = matches!(self.chunks.last(), Some(Chunk::Text(_)));
        if last_is_text {
            if let Some(Chunk::Text(s)) = self.chunks.last_mut() {
                s.push(c);
            }
        } else {
            let mut s = String::new();
            s.push(c);
            self.chunks.push(Chunk::Text(s));
        }
        self.text_bytes += c.len_utf8();
        if self.text_bytes >= Self::MAX_LINE_BYTES {
            self.flush_line();
        }
    }

    /// Append raw bytes (escape sequence) to the current line chunks.
    fn append_raw(&mut self, bytes: &[u8]) {
        // Special-case: if we are already in passthrough mode and there are no
        // pending text chunks, write directly without buffering.
        if self.passthrough && self.chunks.is_empty() {
            let _ = self.stdout.write_all(bytes);
            let _ = self.stdout.flush();
            return;
        }
        self.chunks.push(Chunk::Raw(bytes.to_vec()));
    }

    /// Detect alt-screen / mouse / bracketed-paste DECSET/DECRST.
    /// Returns Some(true) for "set" (enter passthrough), Some(false) for
    /// "reset" (exit passthrough), or None if irrelevant.
    fn classify_csi_mode(params: &vte::Params, intermediates: &[u8], action: char) -> Option<bool> {
        // Private modes use the `?` intermediate.
        if intermediates != b"?" {
            return None;
        }
        // Only `h` (set) and `l` (reset) are mode setters.
        let set = match action {
            'h' => true,
            'l' => false,
            _ => return None,
        };
        // Check if any param is one of our trigger modes.
        const TRIGGERS: &[u16] = &[
            47,   // legacy alt screen
            1047, // alt screen + clear
            1049, // alt screen + cursor save
            1000, // mouse tracking
            1002, // mouse drag
            1003, // mouse all
            1006, // SGR mouse
            2004, // bracketed paste
        ];
        for param in params.iter() {
            for &p in param {
                if TRIGGERS.contains(&p) {
                    return Some(set);
                }
            }
        }
        None
    }

    /// Reconstruct the original CSI bytes from the parser's parsed form.
    /// Format: ESC [ <intermediates> <params> <action>
    /// Params are semicolon-separated; sub-params (rare) are colon-separated.
    fn rebuild_csi(params: &vte::Params, intermediates: &[u8], action: char) -> Vec<u8> {
        let mut buf = Vec::with_capacity(16);
        buf.push(0x1b);
        buf.push(b'[');
        buf.extend_from_slice(intermediates);
        let mut first_param = true;
        for param in params.iter() {
            if !first_param {
                buf.push(b';');
            }
            first_param = false;
            let mut first_sub = true;
            for &p in param {
                if !first_sub {
                    buf.push(b':');
                }
                first_sub = false;
                let _ = write!(&mut buf, "{}", p);
            }
        }
        let mut tmp = [0u8; 4];
        let s = action.encode_utf8(&mut tmp);
        buf.extend_from_slice(s.as_bytes());
        buf
    }
}

impl vte::Perform for Performer {
    fn print(&mut self, c: char) {
        if self.passthrough {
            // In passthrough, we still want bytes through immediately. But to
            // preserve ordering with control sequences, route through chunks
            // when there are pending raw chunks; otherwise direct write.
            if self.chunks.is_empty() {
                let mut buf = [0u8; 4];
                let s = c.encode_utf8(&mut buf);
                let _ = self.stdout.write_all(s.as_bytes());
                return;
            }
        }
        self.append_char(c);
    }

    fn execute(&mut self, byte: u8) {
        // C0 control bytes (newline, tab, CR, BEL, BS, etc.). The byte itself
        // is the original input — we just emit it after flushing the line.
        if self.passthrough {
            // Passthrough: write directly.
            if self.chunks.is_empty() {
                let _ = self.stdout.write_all(&[byte]);
                return;
            }
        }
        // Newline / carriage return: flush the line, then emit the C0 byte.
        if byte == b'\n' || byte == b'\r' {
            self.append_raw(&[byte]);
            self.flush_line();
            return;
        }
        // Other C0 bytes: pass through after the current text chunk.
        self.append_raw(&[byte]);
    }

    fn csi_dispatch(
        &mut self,
        params: &vte::Params,
        intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        // First: re-serialize the original bytes so we can emit them.
        let raw = Self::rebuild_csi(params, intermediates, action);

        // Second: check for passthrough triggers.
        if let Some(set) = Self::classify_csi_mode(params, intermediates, action) {
            if set && !self.passthrough {
                // Entering passthrough: flush any pending colorized text first
                // so the mode-switch byte arrives at the terminal AFTER the
                // last colorized line, then flip the flag.
                self.flush_line();
                self.passthrough = true;
            } else if !set && self.passthrough {
                // Exiting passthrough: emit the reset bytes, then flip.
                self.append_raw(&raw);
                self.flush_line();
                self.passthrough = false;
                return;
            }
        }

        self.append_raw(&raw);
        // CSI sequences are typically inline color/cursor; flush so they apply
        // immediately to the next print. But we DON'T want to flush every CSI
        // because that would defeat line-level colorization. Compromise: flush
        // only on cursor-movement actions (H, A, B, C, D, J, K), not on SGR (m).
        if action != 'm' {
            self.flush_line();
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        // ESC <intermediates> <byte>. Pass through.
        //
        // Special-case: vte 0.15 calls `esc_dispatch(intermediates=[], byte=0x5c)`
        // for the second half of an ST sequence (ESC \) AFTER it has already
        // called `osc_dispatch` (or `unhook` for DCS). We MUST NOT re-emit the
        // ST here or we'll get a duplicated terminator. The osc_dispatch path
        // has already emitted the full `ESC \` for us when bell_terminated is
        // false. Skip the bare-`\` esc_dispatch in that case.
        if intermediates.is_empty() && byte == b'\\' {
            return;
        }
        let mut raw = Vec::with_capacity(2 + intermediates.len() + 1);
        raw.push(0x1b);
        raw.extend_from_slice(intermediates);
        raw.push(byte);
        self.append_raw(&raw);
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], bell_terminated: bool) {
        // OSC sequences: ESC ] <params separated by ;> ST (or BEL).
        // Reconstruct verbatim and force passthrough through this chunk.
        let mut raw = Vec::with_capacity(64);
        raw.push(0x1b);
        raw.push(b']');
        let mut first = true;
        for p in params {
            if !first {
                raw.push(b';');
            }
            first = false;
            raw.extend_from_slice(p);
        }
        if bell_terminated {
            raw.push(0x07);
        } else {
            raw.push(0x1b);
            raw.push(b'\\');
        }
        self.append_raw(&raw);
    }

    fn hook(&mut self, _params: &vte::Params, _intermediates: &[u8], _ignore: bool, _action: char) {
        // DCS sequence start. We can't easily reconstruct the bytes here
        // (vte doesn't pass us the action char in a useful way for hook —
        // hook is called when DCS begins). Force passthrough until unhook.
        // The actual DCS payload arrives via `put` calls.
        self.flush_line();
        self.passthrough = true;
    }

    fn put(&mut self, byte: u8) {
        // DCS payload byte. Write directly through.
        let _ = self.stdout.write_all(&[byte]);
    }

    fn unhook(&mut self) {
        // DCS string terminator. Stay in passthrough since we can't perfectly
        // restore the line state — the next CSI/OSC/newline will re-establish.
        // Conservative: don't auto-disable passthrough here, let an explicit
        // alt-screen reset do it. In practice DCS users (sixel/Kitty graphics)
        // are usually inside an alt-screen TUI anyway.
    }
}
