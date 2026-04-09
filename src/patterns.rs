//! Built-in pattern library.
//!
//! This file contains ONLY data: the array of regex patterns and their role
//! assignments. The engine that compiles them lives in `rules.rs`.
//!
//! ## Conventions
//!
//! - Patterns are NOT line-anchored unless they explicitly use `^`/`$`. Each
//!   pattern is matched against a single line at a time, so `^` and `$` work
//!   without `(?m)`.
//! - Use the `regex` crate's syntax (RE2-style: linear time, no backreferences,
//!   no lookaround). Anything that requires backtracking is forbidden.
//! - Set `priority` higher to win on overlap. Default rules use 100; per-command
//!   rules can use 200+ to override globals.
//! - Keep patterns SIMPLE. A failing match on a 1MB log line is a bug.

use crate::rules::{Rule, Scope};
use crate::theme::Role;

/// The built-in rules array. Loaded once at startup; never mutated.
///
/// Phase 1 set: 5 starter rules covering the most common patterns. Phase 2
/// expands this to ~25-30 rules including language-specific tracebacks.
pub const BUILTIN: &[Rule] = &[
    // ── Phase 1 starter rules ─────────────────────────────────────────────

    // URLs (http/https). Matches the whole URL up to whitespace or quotes.
    Rule {
        name: "url",
        pattern: r#"https?://[^\s'<>()\[\]"]+"#,
        groups: &[],
        role: Role::Url,
        priority: 80,
        scope: Scope::Global,
    },
    // File path with line and optional column: `/path/to/file.rs:42:15` or
    // `src/main.rs:10`. Restricted to common source extensions to avoid
    // false positives on times like `12:34:56`.
    Rule {
        name: "path-with-line",
        pattern: r"(?:[\w./~-]+\.(?:rs|py|js|ts|tsx|jsx|go|c|h|cpp|hpp|cc|cxx|java|kt|swift|rb|php|sh|bash|zsh|fish|lua|sql|json|toml|yaml|yml|md|html|css|scss|vue|svelte))(?::\d+(?::\d+)?)?",
        groups: &[],
        role: Role::Path,
        priority: 90,
        scope: Scope::Global,
    },
    // Generic error keyword at the start of a line or after a separator.
    // Matches: `error:`, `Error:`, `ERROR`, `fatal:`, `panic:`, `FAIL`,
    // `FAILED`, `failure`. Bold red.
    Rule {
        name: "error-keyword",
        pattern: r"(?i)\b(?:error|fatal|panic|failed|failure|fail)(?::|\b)",
        groups: &[],
        role: Role::Error,
        priority: 200,
        scope: Scope::Global,
    },
    // Warning keywords: `warning:`, `WARN`, `deprecated`.
    Rule {
        name: "warning-keyword",
        pattern: r"(?i)\b(?:warning|warn|deprecated|deprecation)(?::|\b)",
        groups: &[],
        role: Role::Warning,
        priority: 190,
        scope: Scope::Global,
    },
    // Numbers in context: durations (1.23s, 400ms, 5m, 1h), sizes (1.2 MB,
    // 512KB, 4GiB), percentages (42%). Catches the trailing unit.
    Rule {
        name: "number-with-unit",
        pattern: r"\b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|m|h|d|%|[KMGT]i?B|[KMGT]i?b|bytes?|kB|MB|GB|TB)\b",
        groups: &[],
        role: Role::Number,
        priority: 70,
        scope: Scope::Global,
    },
    // ── Phase 2 expanded rules ────────────────────────────────────────────

    // Success markers (lower priority than error so "PASSED but error" still
    // colors error first). `OK`, `PASS`, `passed`, `success`, `ok`, `done`.
    Rule {
        name: "success-keyword",
        pattern: r"(?i)\b(?:passed|success(?:ful)?|succeeded|ok|done|built|compiled|installed|completed)\b",
        groups: &[],
        role: Role::Success,
        priority: 60,
        scope: Scope::Global,
    },
    // Info / note markers.
    Rule {
        name: "info-keyword",
        pattern: r"(?i)\b(?:info|note|hint|tip)(?::|\b)",
        groups: &[],
        role: Role::Info,
        priority: 50,
        scope: Scope::Global,
    },
    // IPv4 addresses.
    Rule {
        name: "ipv4",
        pattern: r"\b(?:25[0-5]|2[0-4]\d|[01]?\d\d?)(?:\.(?:25[0-5]|2[0-4]\d|[01]?\d\d?)){3}(?::\d+)?\b",
        groups: &[],
        role: Role::Ip,
        priority: 75,
        scope: Scope::Global,
    },
    // Git SHAs (7 to 40 hex chars, word-bounded). Conservative: require at
    // least 7 chars to avoid matching short hex literals.
    Rule {
        name: "git-sha",
        pattern: r"\b[0-9a-f]{7,40}\b",
        groups: &[],
        role: Role::Hash,
        priority: 40,
        scope: Scope::Global,
    },
    // UUIDs.
    Rule {
        name: "uuid",
        pattern: r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b",
        groups: &[],
        role: Role::Hash,
        priority: 85,
        scope: Scope::Global,
    },
    // Build prefixes: `[1/4]`, `[BUILD]`, `[INFO]`, `[ERROR]`, `[WARN]`.
    // Whole bracket gets the accent style; specific levels get error/warn.
    Rule {
        name: "build-progress",
        pattern: r"\[\s*\d+\s*/\s*\d+\s*\]",
        groups: &[],
        role: Role::Accent,
        priority: 95,
        scope: Scope::Global,
    },
    Rule {
        name: "build-error-bracket",
        pattern: r"\[\s*(?:ERROR|ERR|FAIL|FAILED|FATAL)\s*\]",
        groups: &[],
        role: Role::Error,
        priority: 210,
        scope: Scope::Global,
    },
    Rule {
        name: "build-warn-bracket",
        pattern: r"\[\s*(?:WARN|WARNING)\s*\]",
        groups: &[],
        role: Role::Warning,
        priority: 200,
        scope: Scope::Global,
    },
    Rule {
        name: "build-info-bracket",
        pattern: r"\[\s*(?:INFO|DEBUG|TRACE|NOTE|BUILD)\s*\]",
        groups: &[],
        role: Role::Info,
        priority: 180,
        scope: Scope::Global,
    },
    // Python traceback header line.
    Rule {
        name: "python-traceback",
        pattern: r"^Traceback \(most recent call last\):",
        groups: &[],
        role: Role::Error,
        priority: 220,
        scope: Scope::Global,
    },
    // Python `File "/path/to/x.py", line N` — color the path and the line num.
    Rule {
        name: "python-frame",
        pattern: r#"File "[^"]+", line \d+"#,
        groups: &[],
        role: Role::Frame,
        priority: 110,
        scope: Scope::Global,
    },
    // Python exception class names (CamelCaseError / CamelCaseException).
    Rule {
        name: "python-exception",
        pattern: r"\b[A-Z][A-Za-z0-9]*(?:Error|Exception|Warning)\b",
        groups: &[],
        role: Role::Error,
        priority: 115,
        scope: Scope::Global,
    },
    // Rust panic line: `thread 'main' panicked at ...`.
    Rule {
        name: "rust-panic",
        pattern: r"thread '[^']*' panicked at",
        groups: &[],
        role: Role::Error,
        priority: 220,
        scope: Scope::Global,
    },
    // Node / JS stack frame: `at funcName (file.js:42:15)` — frame style.
    Rule {
        name: "node-frame",
        pattern: r"^\s*at .+ \([^)]+:\d+:\d+\)",
        groups: &[],
        role: Role::Frame,
        priority: 110,
        scope: Scope::Global,
    },
    // Go error format: `path/file.go:42:15: error msg`.
    Rule {
        name: "go-error-line",
        pattern: r"^[\w./]+\.go:\d+:\d+:",
        groups: &[],
        role: Role::Path,
        priority: 100,
        scope: Scope::Global,
    },
    // gcc/clang error/warning lines: `file:line:col: error:` (the keyword is
    // also matched separately by `error-keyword`, but this catches the prefix).
    Rule {
        name: "gcc-clang-prefix",
        pattern: r"^[^:]+:\d+:\d+:\s*(?:error|warning|note):",
        groups: &[],
        role: Role::Frame,
        priority: 100,
        scope: Scope::Global,
    },
    // ISO 8601 timestamps in logs.
    Rule {
        name: "iso-timestamp",
        pattern: r"\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:?\d{2})?\b",
        groups: &[],
        role: Role::Dim,
        priority: 30,
        scope: Scope::Global,
    },
    // HTTP status codes after a method.
    Rule {
        name: "http-status-success",
        pattern: r"\b2\d{2}\b(?: OK| Created| Accepted| No Content)?",
        groups: &[],
        role: Role::Success,
        priority: 65,
        scope: Scope::Global,
    },
    Rule {
        name: "http-status-redirect",
        pattern: r"\b3\d{2}\b",
        groups: &[],
        role: Role::Info,
        priority: 65,
        scope: Scope::Global,
    },
    Rule {
        name: "http-status-client-error",
        pattern: r"\b4\d{2}\b",
        groups: &[],
        role: Role::Warning,
        priority: 195,
        scope: Scope::Global,
    },
    Rule {
        name: "http-status-server-error",
        pattern: r"\b5\d{2}\b",
        groups: &[],
        role: Role::Error,
        priority: 205,
        scope: Scope::Global,
    },
    // JSON-style quoted keys (`"key":`). Cosmetic; low priority.
    Rule {
        name: "json-key",
        pattern: r#""[A-Za-z_][A-Za-z0-9_]*"\s*:"#,
        groups: &[],
        role: Role::Json,
        priority: 35,
        scope: Scope::Global,
    },
    // Per-command rule examples (cargo): `Compiling`, `Finished`, `Running`.
    Rule {
        name: "cargo-compiling",
        pattern: r"^\s*Compiling\b",
        groups: &[],
        role: Role::Info,
        priority: 200,
        scope: Scope::Commands(&["cargo"]),
    },
    Rule {
        name: "cargo-finished",
        pattern: r"^\s*Finished\b",
        groups: &[],
        role: Role::Success,
        priority: 200,
        scope: Scope::Commands(&["cargo"]),
    },
    Rule {
        name: "cargo-running",
        pattern: r"^\s*Running\b",
        groups: &[],
        role: Role::Accent,
        priority: 200,
        scope: Scope::Commands(&["cargo"]),
    },
];
