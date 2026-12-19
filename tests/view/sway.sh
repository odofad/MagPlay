#!/usr/bin/env bash
# The window in a real Wayland compositor, without a screen or a GPU: a headless sway with
# Mesa's software drivers (lavapipe for Vulkan, llvmpipe for GL). Checks what a host and a
# compositor rule see (build plan M1.7): hello first, with backend and software; the window's
# app id `magplay`; quit ends MagPlay with 0. Run on the stick for the real GPUs.
#
#   tests/view/sway.sh    needs sway, Mesa's Vulkan and GL drivers, and swaymsg
set -euo pipefail
cd "$(dirname "$0")/../.."
command -v sway >/dev/null || { echo "sway.sh: sway is not installed" >&2; exit 1; }
cargo build --locked --offline --quiet -p magplay
work=$(mktemp -d)
trap 'kill "$sway_pid" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -m 700 "$work/run"
export XDG_RUNTIME_DIR="$work/run" XDG_STATE_HOME="$work/state"
unset WAYLAND_DISPLAY DISPLAY SWAYSOCK
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c /dev/null >"$work/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 100); do
  sock=$(ls "$XDG_RUNTIME_DIR" 2>/dev/null | grep -m1 '^wayland-[0-9]*$' || true)
  [ -n "$sock" ] && [ -n "$(ls "$XDG_RUNTIME_DIR" | grep -m1 '^sway-ipc' || true)" ] && break
  sleep 0.1  # §7 allowed: polling for sway's sockets
done
[ -n "${sock:-}" ] || { cat "$work/sway.log"; echo "sway.sh: sway did not start" >&2; exit 1; }
export WAYLAND_DISPLAY="$sock" SWAYSOCK="$XDG_RUNTIME_DIR/$(ls "$XDG_RUNTIME_DIR" | grep -m1 '^sway-ipc')"

fails=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; fails=$((fails + 1)); fi; }

# One run per backend wgpu can be held to: WGPU_BACKEND limits what MagPlay can choose from.
for backend in vulkan gl; do
  mkfifo "$work/in-$backend"
  WGPU_BACKEND=$backend timeout 30 target/debug/magplay --debug <"$work/in-$backend" >"$work/out-$backend" 2>"$work/err-$backend" &
  pid=$!
  exec 3>"$work/in-$backend"
  for _ in $(seq 200); do [ -s "$work/out-$backend" ] && break; sleep 0.1; done  # §7 allowed: polling for hello
  tree=""
  for _ in $(seq 50); do
    tree=$(swaymsg -t get_tree)
    grep -q '"app_id": "magplay"' <<<"$tree" && break
    sleep 0.1  # §7 allowed: polling for the window
  done
  echo '{"cmd":"quit","id":1}' >&3
  exec 3>&-
  status=0; wait "$pid" || status=$?
  first=$(head -1 "$work/out-$backend")
  echo "--- $backend: $first"
  grep -m1 "drawing with" "$work/err-$backend" || true
  check "$backend: hello is the first line" "grep -q '\"event\":\"hello\"' <<<'$first'"
  check "$backend: hello says $backend" "grep -q '\"backend\":\"$backend\"' <<<'$first'"
  check "$backend: software is true on Mesa's software drivers" "grep -q '\"software\":true' <<<'$first'"
  check "$backend: the window has the app id magplay" "grep -q '\"app_id\": \"magplay\"' <<<\"\$tree\""
  check "$backend: the surface is Fifo" "grep -q 'Fifo' '$work/err-$backend'"
  check "$backend: quit is answered and ends MagPlay with 0" "[ $status -eq 0 ] && grep -q '\"event\":\"ok\",\"id\":1' '$work/out-$backend'"
  [ "$fails" -eq 0 ] || { echo "--- stderr"; cat "$work/err-$backend"; }
done
[ "$fails" -eq 0 ] || { echo "sway.sh: $fails checks failed" >&2; exit 1; }
echo "sway.sh: all checks passed"
