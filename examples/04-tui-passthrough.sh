#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 04-tui-passthrough.sh — interactive TUI correctness test
#
# What it does: wraps real full-screen programs (less, vim -R, htop if
# installed) to verify aurora's alt-screen passthrough works. You should
# see each TUI look EXACTLY as it normally does — no color corruption, no
# garbled output, no leaked escape codes. Press q / :q to exit each.
#
# Safe: vim is opened READ-ONLY (-R) on Cargo.toml. less is read-only by
# nature. htop is read-only. No writes, no modifications anywhere.
#
# Press the quit key for each tool when it opens:
#   less: q
#   vim:  :q<enter>  (or just q since vim -R lets you quit with q)
#   htop: q
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

pause() {
    printf '\n\033[1;33m→ Press Enter to launch: %s\033[0m ' "$1"
    read -r _
}

echo "aurora TUI passthrough test"
echo "If any of these look wrong (garbled, colored incorrectly, won'"'"'t quit),"
echo "that'"'"'s an aurora bug. They should look identical to the unwrapped version."
echo

pause "less Cargo.toml    (press q to exit)"
$AURORA wrap -- less Cargo.toml

pause "vim -R README.md   (press :q<enter> or ZZ to exit)"
$AURORA wrap -- vim -R README.md

if command -v htop >/dev/null 2>&1; then
    pause "htop              (press q to exit)"
    $AURORA wrap -- htop
else
    echo "(htop not installed — skipping)"
fi

if command -v btop >/dev/null 2>&1; then
    pause "btop              (press q to exit)"
    $AURORA wrap -- btop
else
    echo "(btop not installed — skipping)"
fi

echo
echo "done. If every TUI looked normal, passthrough works correctly."
