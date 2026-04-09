#!/usr/bin/env bash
# ──────────────────────────────────────────────────────────────────────────
# 02-streaming.sh — real-time streaming with delays
#
# What it does: emits log lines one at a time with sleeps in between so
# you can watch aurora colorize each line as it arrives (not all at once).
# Also demonstrates the idle threshold — set AURORA_SPINNER=1 to also see
# the spinner appear during the 2-second pauses.
#
# Safe: echo + sleep. No files, no network, no state.
# Press Ctrl-C to abort early.
# ──────────────────────────────────────────────────────────────────────────
set -e
cd "$(dirname "$0")/.."
AURORA="${AURORA:-./target/release/aurora}"

echo "Starting slow stream. Ctrl-C to abort. Set AURORA_SPINNER=1 to see the spinner."
echo

$AURORA wrap -- bash -c '
echo "[INFO] server starting..."
sleep 0.4
echo "[INFO] binding to http://127.0.0.1:8080"
sleep 0.3
echo "[INFO] loading config from /etc/app/config.toml"
sleep 0.5
echo "GET /api/health 200 OK 4ms"
sleep 0.3
echo "GET /api/users 200 OK 42ms"
sleep 2.0   # long pause — spinner territory if AURORA_SPINNER=1
echo "warning: slow query detected (1.8s) on /api/reports"
sleep 0.4
echo "POST /api/login 401 Unauthorized 12ms"
sleep 0.3
echo "POST /api/login 401 Unauthorized 11ms"
sleep 0.3
echo "POST /api/login 401 Unauthorized 9ms"
sleep 0.6
echo "error: too many failed logins from 192.168.1.42"
sleep 0.4
echo "[INFO] closing connection a3b1c4d5e6f7890"
sleep 0.3
echo "[INFO] shutdown complete in 1.23s"
'
