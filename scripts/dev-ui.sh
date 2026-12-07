#!/usr/bin/env bash
# Desktop window with hot reload, against a real runner.
#   - the start page comes from the Vite server of the runner repository (npm run dev:launcher, port 5175)
#   - the runner pages load their assets from its second Vite server (npm run dev:vite), because the debug runner build
#     uses Vite while public/hot exists
# Runners left over from an earlier run are stopped first.
# Ctrl+C stops everything and removes public/hot, so a later production build is not pointed at a dead server.
set -euo pipefail

RUNNER=${RUNNER:-$HOME/github/leucobryum}

# One dev-ui at a time. The lock is released by the kernel when this script exits, however it exits.
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/jar-dev-ui.lock"
if ! flock -n 9; then
    echo "make dev-ui is already running. Stop it first (Ctrl+C in its terminal)." >&2
    exit 1
fi
pids=()

# Each server runs in its own session. A background job of a script ignores Ctrl+C, and `npm run` leaves its node child
# running when it is killed, so stopping means signalling the whole group.
start() {
    (cd "$RUNNER" && exec setsid "$@" 9>&-) &
    pids+=($!)
}

cleanup() {
    trap - EXIT INT TERM
    for pid in "${pids[@]}"; do kill -TERM -- "-$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true; done
    rm -f "$RUNNER/public/hot"
}
trap cleanup EXIT INT TERM

wait_for_port() {
    for _ in $(seq 1 100); do
        (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && return 0
        sleep 0.2
    done
    echo "Nothing listens on port $1" >&2
    return 1
}

(cd "$RUNNER" && cargo build)

# Runners left over from an earlier session keep the old binary and hold the ports. Stop them, then start fresh.
BIN="$RUNNER/target/debug/leucobryum"
stop_old_runners() {
    pkill -TERM -f "^$BIN( |\$)" 2>/dev/null || return 0
    for _ in $(seq 1 50); do
        pgrep -f "^$BIN( |\$)" >/dev/null || return 0
        sleep 0.2
    done
    pkill -KILL -f "^$BIN( |\$)" 2>/dev/null || true
}
stop_old_runners
docker compose --project-directory "$RUNNER" up -d postgres

start npm run dev:launcher
start npm run dev:vite
wait_for_port 5175
wait_for_port 5173

mkdir -p ui && [ -e ui/index.html ] || touch ui/index.html # frontendDist must exist; devUrl is what the window loads
JAR_BIN="$BIN" JAR_DIR="$RUNNER" cargo tauri dev 9>&-
