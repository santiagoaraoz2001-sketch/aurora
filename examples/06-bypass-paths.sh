#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 06-bypass-paths.sh — verify aurora correctly stays out of the way
#
# What it does: exercises every "bypass" code path so you can confirm
# aurora adds zero overhead when it shouldn'"'"'t be colorizing.
#
# Safe: echo, false, true, env var sets. Nothing touches disk.
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

section() {
    printf '\n\033[1;36m══ %s ══\033[0m\n' "$1"
}

section "1. normal wrap (should colorize)"
$AURORA wrap -- echo "error: this line is red, https://x.com is blue, 1.2s is orange"

section "2. NO_COLOR=1 (should NOT colorize — pure echo)"
NO_COLOR=1 $AURORA wrap -- echo "error: this line should be plain"

section "3. AURORA_DISABLE=1 (should NOT colorize)"
AURORA_DISABLE=1 $AURORA wrap -- echo "error: this line should be plain"

section "4. --no-color flag (should NOT colorize)"
$AURORA wrap --no-color -- echo "error: this line should be plain"

section "5. piped stdout — aurora detects and bypasses PTY entirely"
$AURORA wrap -- echo "error: piped through cat — should still appear" | cat

section "6. exit code propagation"
$AURORA wrap -- true && echo "  true → exit 0 ✓"
$AURORA wrap -- false || echo "  false → exit $? (expect 1) ✓"

section "7. empty-stdin command"
$AURORA wrap -- date

section "8. --theme override"
$AURORA wrap --theme catppuccin-mocha -- echo "error: catppuccin mocha variant"

section "9. CI=1 bypass"
CI=1 $AURORA wrap -- echo "error: CI set → plain"

section "10. TERM=dumb bypass"
TERM=dumb $AURORA wrap -- echo "error: dumb terminal → plain"

echo
printf '\033[1;32mall bypass paths verified.\033[0m\n'
