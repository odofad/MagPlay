#!/usr/bin/env bash
# The window in a real Wayland compositor, without a screen or a GPU: a headless sway with
# Mesa's software drivers (lavapipe for Vulkan, llvmpipe for GL). Checks what a host and a
# compositor rule see (build plan M1.7): hello first, with backend and software; the window's
# app id `magplay`; quit ends MagPlay with 0. Then the picture (M1.8): each colour fixture's
# bars, read back from a screenshot. Then the player joined to the window (M1.9): a clip
# opened by protocol shows its frame, plays to its end, and quits. Then the overlay (M3.6):
# drawn, the window's top-left corner is darker than the bar under it; hidden, it is the bar.
# Then `window` `size` (M4.3): a floating window takes the size asked for.
# Run on the stick for the real GPUs.
#
#   tests/view/sway.sh              needs sway, swaymsg, grim, and Mesa's Vulkan and GL drivers
#   DRAWING=gpu tests/view/sway.sh  on a machine with a real GPU: hello must say software false
#
# With DRAWING=gpu, sway itself draws on the GPU (its render node, /dev/dri/renderD128 unless
# RENDER_NODE says otherwise): a sway drawing in software offers clients no GPU buffers, so
# MagPlay could not draw on the GPU and would rightly fall back to software.
set -euo pipefail
cd "$(dirname "$0")/../.."
command -v sway >/dev/null || { echo "sway.sh: sway is not installed" >&2; exit 1; }
cargo build --locked --offline --quiet -p magplay
cargo build --locked --offline --quiet -p magplay-view --example still
work=$(mktemp -d)
trap 'kill "$sway_pid" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -m 700 "$work/run"
export XDG_RUNTIME_DIR="$work/run" XDG_STATE_HOME="$work/state"
unset WAYLAND_DISPLAY DISPLAY SWAYSOCK
drawing="${DRAWING:-software}"
case "$drawing" in
  software) software=true; renderer=(WLR_RENDERER=pixman) ;;
  gpu) software=false; renderer=(WLR_RENDERER=gles2 "WLR_RENDER_DRM_DEVICE=${RENDER_NODE:-/dev/dri/renderD128}") ;;
  *) echo "sway.sh: DRAWING is software or gpu" >&2; exit 2 ;;
esac
env WLR_BACKENDS=headless "${renderer[@]}" WLR_LIBINPUT_NO_DEVICES=1 sway -c /dev/null >"$work/sway.log" 2>&1 &
sway_pid=$!
shopt -s nullglob
sock="" ipc=""
for _ in $(seq 100); do
  for f in "$XDG_RUNTIME_DIR"/wayland-[0-9]; do sock=${f##*/}; done
  for f in "$XDG_RUNTIME_DIR"/sway-ipc.*; do ipc=$f; done
  [ -n "$sock" ] && [ -n "$ipc" ] && break
  sleep 0.1  # §7 allowed: polling for sway's sockets
done
[ -n "$sock" ] && [ -n "$ipc" ] || { cat "$work/sway.log"; echo "sway.sh: sway did not start" >&2; exit 1; }
export WAYLAND_DISPLAY="$sock" SWAYSOCK="$ipc"

# The log lines a test may read, whole, as the log module writes them (rulebook §9):
# "<time>  DEBUG  <module>  <message>", the message as the code gives it.
log_line() { grep -qE "^[0-9T:.Z-]+  $1  [a-z_]+ +$2\$" "$3"; }
on_screen() { log_line DEBUG "frame $1 on screen" "$2"; }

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
  grep -m1 "INFO   window    drawing with" "$work/err-$backend" || true
  check "$backend: hello is the first line" "grep -q '\"event\":\"hello\"' <<<'$first'"
  check "$backend: hello says $backend" "grep -q '\"backend\":\"$backend\"' <<<'$first'"
  check "$backend: software is $software" "grep -q '\"software\":$software' <<<'$first'"
  check "$backend: the window has the app id magplay" "grep -q '\"app_id\": \"magplay\"' <<<\"\$tree\""
  check "$backend: the surface is Fifo" "log_line DEBUG 'surface [A-Za-z0-9]+, Fifo, [0-9]+x[0-9]+' '$work/err-$backend'"
  check "$backend: quit is answered and ends MagPlay with 0" "[ $status -eq 0 ] && grep -q '\"event\":\"ok\",\"id\":1' '$work/out-$backend'"
  [ "$fails" -eq 0 ] || { echo "--- stderr"; cat "$work/err-$backend"; }
done
# The picture: one still of each clip with bars, on each backend, read back from the screen.
for backend in vulkan gl; do
  for clip in $(awk '/^clip: /{c=$2} /^bars: /{print c}' fixtures/out/manifest.txt); do
    mkfifo "$work/still"
    WGPU_BACKEND=$backend timeout 60 target/debug/examples/still "fixtures/out/$clip" 1 <"$work/still" 2>"$work/still.log" &
    pid=$!
    exec 3>"$work/still"
    shown=""
    for _ in $(seq 100); do
      if on_screen 1 "$work/still.log"; then shown=yes; break; fi
      sleep 0.1  # §7 allowed: polling for the frame on screen
    done
    swaymsg -t get_tree >"$work/tree.json"
    grim -t ppm "$work/shot.ppm"
    exec 3>&-
    wait "$pid" || true
    rm "$work/still"
    if [ -z "$shown" ]; then echo "FAIL  $backend $clip: no window"; cat "$work/still.log"; fails=$((fails + 1)); continue; fi
    printf '%-7s' "$backend"
    python3 -I tests/view/bars.py "$work/tree.json" "$work/shot.ppm" fixtures/out/manifest.txt "$clip" || fails=$((fails + 1))
  done
done
# No adapter MagPlay can use (WGPU_BACKEND names one that is not here): no hello, one error
# with the code no_gpu, exit 1 (M4.5).
WGPU_BACKEND=dx12 timeout 30 target/debug/magplay --debug </dev/null >"$work/out-nogpu" 2>"$work/err-nogpu" && status=0 || status=$?
check "no_gpu: with no usable adapter MagPlay says so and exits 1" "[ $status -eq 1 ] && [ \"\$(wc -l <'$work/out-nogpu')\" -eq 1 ] && grep -q '\"code\":\"no_gpu\"' '$work/out-nogpu'"
# Tiled so far: the compositor's sizes are not remembered (M4.4).
state="$work/state/magplay/state.txt"
check "state: no size remembered from tiled windows" "[ ! -e '$state' ]"
# The player and the window together, as a host drives them. Floating from here on, so the
# window's size is its own (M4.3) and not the tiling's.
swaymsg 'for_window [app_id="magplay"] floating enable' >/dev/null
mkfifo "$work/host"
timeout 60 target/debug/magplay --debug <"$work/host" >"$work/host.out" 2>"$work/host.err" &
pid=$!
exec 3>"$work/host"
clip="$PWD/fixtures/out/colour-bt709.mp4"
echo "{\"cmd\":\"open\",\"path\":\"$clip\",\"frame\":1,\"id\":1}" >&3
for _ in $(seq 100); do on_screen 1 "$work/host.err" && break; sleep 0.1; done  # §7 allowed: polling for the frame on screen
check "player: frame 1 of the clip opened is on screen" "on_screen 1 '$work/host.err'"
swaymsg -t get_tree >"$work/tree.json"
grim -t ppm "$work/shot.ppm"
# The overlay is on from the start: its block darkens the corner over the first bar; off,
# the bar shows, and the bars are checked without it.
with_overlay=$(python3 -I tests/view/corner.py "$work/tree.json" "$work/shot.ppm")
echo '{"cmd":"overlay","on":false,"id":10}' >&3
without_overlay=$with_overlay
for _ in $(seq 100); do
  grim -t ppm "$work/shot.ppm"
  without_overlay=$(python3 -I tests/view/corner.py "$work/tree.json" "$work/shot.ppm")
  [ $((without_overlay - with_overlay)) -ge 30 ] && break
  sleep 0.1  # §7 allowed: polling for the redraw without the overlay
done
check "overlay: the corner is darker with the overlay ($with_overlay) than without ($without_overlay)" "[ $((without_overlay - with_overlay)) -ge 30 ]"
printf '%-7s' "player"
python3 -I tests/view/bars.py "$work/tree.json" "$work/shot.ppm" fixtures/out/manifest.txt colour-bt709.mp4 || fails=$((fails + 1))
echo '{"cmd":"overlay","on":true,"id":11}' >&3
# The size the host asks for is the window's (floating): sway reports the inner size. A
# size in the window's first two seconds would count as a tiling compositor's (M4.4).
sleep 2  # §7 allowed: the window must have been open two seconds for a size to be its own
echo '{"cmd":"window","size":"480x270","id":12}' >&3
inner=""
for _ in $(seq 100); do
  inner=$(swaymsg -t get_tree | python3 -I tests/view/inner_size.py)
  [ "$inner" = "480x270" ] && break
  sleep 0.1  # §7 allowed: polling for the compositor's resize
done
check "window: size 480x270 asked for is the window's inner size ($inner)" "[ '$inner' = '480x270' ]"
# The same clip opened again at the same frame says "frame 1 on screen" again: the line
# comes for the first frame of every open, whatever its number (M3's finding 3).
said_before=$(grep -c 'frame 1 on screen' "$work/host.err")
echo "{\"cmd\":\"open\",\"path\":\"$clip\",\"frame\":1,\"id\":13}" >&3
for _ in $(seq 100); do [ "$(grep -c 'frame 1 on screen' "$work/host.err")" -gt "$said_before" ] && break; sleep 0.1; done  # §7 allowed: polling for the line
check "player: opening again at the same frame says the frame is on screen again" "[ \"\$(grep -c 'frame 1 on screen' '$work/host.err')\" -gt $said_before ]"
echo '{"cmd":"play","id":2}' >&3
for _ in $(seq 150); do grep -q '"state":"ended"' "$work/host.out" && break; sleep 0.1; done  # §7 allowed: polling for the end
check "player: the clip plays to its end in the window" "grep -q '\"state\":\"ended\"' '$work/host.out'"
echo '{"cmd":"quit","id":3}' >&3
exec 3>&-
status=0; wait "$pid" || status=$?
check "player: quit ends MagPlay with 0" "[ $status -eq 0 ]"
[ "$fails" -eq 0 ] || { echo "--- stdout"; cat "$work/host.out"; echo "--- stderr"; grep -v '^MESA' "$work/host.err"; }
# The floating window's size is remembered (M4.4), and the next run opens at it.
check "state: the file holds the size the window had" "grep -qx 'size: 480x270' '$state'"
mkfifo "$work/again"
timeout 60 target/debug/magplay --debug <"$work/again" >"$work/again.out" 2>"$work/again.err" &
pid=$!
exec 3>"$work/again"
inner=""
for _ in $(seq 100); do
  inner=$(swaymsg -t get_tree | python3 -I tests/view/inner_size.py || true)
  [ "$inner" = "480x270" ] && break
  sleep 0.1  # §7 allowed: polling for the window to open
done
check "state: the next run opens at the remembered size ($inner)" "[ '$inner' = '480x270' ]"
echo '{"cmd":"quit","id":1}' >&3
exec 3>&-
wait "$pid" || true

[ "$fails" -eq 0 ] || { echo "sway.sh: $fails checks failed" >&2; exit 1; }
echo "sway.sh: all checks passed"
