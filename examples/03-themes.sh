#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 03-themes.sh — aurora adapts automatically to your terminal theme
#
# What it does: aurora uses ANSI color slots (0-15), not hardcoded RGB.
# That means the actual hues come from whatever theme your terminal is
# currently using — TokyoNight, Catppuccin, Dracula, Solarized, Gruvbox,
# the default, anything. Change your Ghostty theme and aurora's output
# updates with it, no config required.
#
# This script shows the same fake log rendered once. To see it in a
# different palette, change your terminal theme and re-run.
#
# Safe: echo only.
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

printf '\n\033[1m═══ aurora — colors adapt to your terminal palette ═══\033[0m\n\n'

$AURORA wrap -- bash -c 'cat <<'"'"'LOG'"'"'
[INFO] starting build at 2026-04-08T12:34:56Z
Compiling aurora v0.1.0 (/Users/you/Desktop/aurora)
  src/main.rs:42:15: error: cannot find value `foo` in this scope
warning: unused variable `bar` in src/lib.rs:101
Traceback (most recent call last):
  File "/path/to/script.py", line 17, in <module>
    raise ValueError("boom")
ValueError: boom
[1/4] Building...
[ERROR] failed
GET /api 200 OK 42ms | POST /login 401 8ms | POST /pay 500 1.5s
Finished release [optimized] target(s) in 12.34s
connected to 192.168.1.42:5432
commit a3b1c4d5e6f7890
fetched 1.2 MB from https://crates.io
LOG
'

printf '\n\033[2mabove colors come from your terminal'"'"'s active ANSI palette\033[0m\n'
printf '\033[2mchange your terminal theme and re-run to see it adapt\033[0m\n'
