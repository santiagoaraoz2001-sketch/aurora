#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 01-showcase.sh — comprehensive pattern showcase
#
# What it does: pipes a fake multi-stage build/test/server log through
# aurora so you can see every built-in pattern colorized in one go.
#
# Safe: only echoes text via a heredoc. No files touched, no network, no
# system state changed. Nothing runs except echo/cat/bash/aurora.
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

$AURORA wrap -- bash -c 'cat <<'"'"'LOG'"'"'
================================================================
aurora showcase — every built-in pattern in one fake log stream
================================================================

[INFO] starting build at 2026-04-08T12:34:56Z
[INFO] fetching https://github.com/santiagoaraoz2001-sketch/aurora
[INFO] downloaded 1.2 MB in 340ms
[1/8] resolving dependencies
[2/8] compiling serde v1.0.228
[3/8] compiling regex v1.12.3
[4/8] compiling vte v0.15.0
[5/8] compiling portable-pty v0.9.0

warning: unused variable `foo`
  --> src/main.rs:42:9
warning: field `bar` is never read
  --> src/lib.rs:101:5
note: hint: add `#[allow(dead_code)]` to suppress this

error: cannot find value `undefined_name` in this scope
  --> src/parser.rs:175:20
   |
175|     let x = undefined_name;
   |             ^^^^^^^^^^^^^^
[ERROR] failed to compile: 1 error, 2 warnings

[6/8] compiling engine
[7/8] compiling runloop
[8/8] linking aurora
Finished release [optimized] target(s) in 12.34s

================================================================
running integration tests
================================================================
test engine::tests::url_gets_colored ............ ok (2ms)
test engine::tests::error_keyword_colored ....... ok (1ms)
test engine::tests::http_status_mapped .......... ok (3ms)
test parser::tests::alt_screen_passthrough ...... FAILED (8ms)
test parser::tests::osc52_preserved ............. ok (1ms)
test runloop::tests::sigwinch_propagates ........ ok (12ms)

failures:
---- parser::tests::alt_screen_passthrough stdout ----
thread '"'"'parser::tests::alt_screen_passthrough'"'"' panicked at src/parser.rs:88:9
assertion failed: passthrough == true

Traceback (most recent call last):
  File "/Users/me/project/worker.py", line 17, in process
    result = do_work(payload)
  File "/Users/me/project/worker.py", line 42, in do_work
    raise ValueError(f"invalid payload")
ValueError: invalid payload

================================================================
HTTP access log
================================================================
GET  /api/users                                          200 OK   42ms
POST /api/login                                          401      8ms
GET  /api/health                                         200 OK   3ms
GET  /api/users/7c3f8b2a-1d4e-4a9f-b8c7-3e2d1f0a9b8c     200 OK   12ms
POST /api/payments                                       500      1.5s
GET  /api/reports                                        404      4ms

================================================================
connection events
================================================================
connected to 192.168.1.42:5432 in 25ms
peer: 10.0.0.1:8080
commit a3b1c4d5e6f7890 — initial release
head: 9f8e7d6c5b4a3928 — fix: handle osc52 correctly

fatal: remote authentication failed
panic: runtime error: index out of range

================================================================
final: 1 error, 2 warnings, 5 passed, 1 failed
================================================================
LOG
'
