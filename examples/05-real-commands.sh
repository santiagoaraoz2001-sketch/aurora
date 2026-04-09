#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 05-real-commands.sh — wrap actual read-only tools
#
# What it does: runs aurora around a handful of genuinely useful commands
# that happen to emit colorable output. Every command is strictly read-only.
#
# Safe:
#   - python3 -c 'raise ValueError(...)' — prints a traceback to stderr, no files
#   - cargo --version — prints version, no writes
#   - git log / git status — read-only
#   - ls -la src/ — read-only
#   - curl --head https://example.com — single HEAD request, no body downloaded
#
# NOTE: `curl` does make one network request (HEAD to example.com). If you want
# to run this entirely offline, comment out the curl section at the bottom.
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

section() {
    printf '\n\033[1;36m══ %s ══\033[0m\n' "$1"
}

section "python3 traceback (deliberate)"
$AURORA wrap -- python3 -c '
def a():
    return b()
def b():
    return c()
def c():
    raise ValueError("boom from nested call")
a()
' || true   # expect non-zero exit

section "cargo --version"
if command -v cargo >/dev/null 2>&1; then
    $AURORA wrap -- cargo --version
else
    echo "(cargo not installed — skipping)"
fi

section "git log --oneline -5 (aurora repo)"
if [ -d .git ]; then
    $AURORA wrap -- git log --oneline -5
else
    echo "(not a git repo — skipping)"
fi

section "git status (read-only)"
if [ -d .git ]; then
    $AURORA wrap -- git status
fi

section "ls -la src/"
$AURORA wrap -- ls -la src/

section "curl --head https://example.com"
if command -v curl >/dev/null 2>&1; then
    $AURORA wrap -- curl --silent --head https://example.com || true
else
    echo "(curl not installed — skipping)"
fi

echo
printf '\033[1;32mdone.\033[0m\n'
