#!/bin/sh
# Retakes the pictures of the README: img/demo.gif and img/*.png.
#
# Nothing appears on your screen and your own session is not touched. Everything
# runs in private compositors, with their own XDG_RUNTIME_DIR and HOME:
#
#   weston --backend=headless          frames are taken here (weston-screenshooter)
#     └ niri (outer, nested)           only receives the keys of inject
#         └ niri (inner, nested)       foot + no-tengo-enie
#
# Why two niris: niri (smithay) gives virtual-keyboard keys straight to the focused
# window, past the input-method grab, so a virtual keyboard on the niri that runs
# no-tengo-enie would never reach it. On the outer niri, the focused window is
# the inner niri, and for the inner niri those keys are ordinary keyboard input.
#
#   sh demo/capture.sh
#
# Needs: niri, weston with weston-screenshooter, foot, bash, cargo, ImageMagick.
# Both niris render in software (LIBGL_ALWAYS_SOFTWARE=1).
set -eu

if [ "${1:-}" = --shot ]; then
    # Called by inject for each `shot NAME` of scene.keys.
    cd "$RAW"
    WAYLAND_DISPLAY="$HOST" weston-screenshooter >/dev/null
    f=$(ls -t wayland-screenshot-*.png | head -1)
    mv "$f" "$2.png"
    exit 0
fi

here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
img=$repo/img
niri=${NIRI:-niri}
work=${WORK:-$(mktemp -d)}
mkdir -p "$work/run" "$work/home" "$work/raw" "$img"
chmod 700 "$work/run"

cargo build --release --manifest-path "$repo/Cargo.toml"
cargo build --release --manifest-path "$here/inject/Cargo.toml"
tool=$repo/target/release/no-tengo-enie
inject=$here/inject/target/release/inject

pids=
cleanup() {
    for p in $pids; do kill "$p" 2>/dev/null || true; done
    [ -n "${WORK:-}" ] || rm -rf "$work"
}
trap cleanup EXIT INT TERM

# A clean environment: only what the compositors and foot need.
run() { # run LOG CMD...: start CMD in the background, remember its PID
    log=$1; shift
    (cd "$work/home" && exec env -i HOME="$work/home" PATH="$PATH" XDG_RUNTIME_DIR="$work/run" \
        LANG=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=warn,niri=info "$@") >"$work/$log" 2>&1 &
    pids="$! $pids"
}
socket_of() { # socket_of LOG: wait for niri to name its Wayland socket
    for _ in $(seq 100); do
        s=$(sed -n 's/.*listening on Wayland socket: //p' "$work/$1" | sed 's/\x1b\[[0-9;]*m//g')
        [ -n "$s" ] && { echo "$s"; return; }
        sleep 0.1
    done
    echo "capture: $1 did not start, see $work/$1" >&2
    exit 1
}

host=wl-shot-$$
run weston.log weston --backend=headless --socket="$host" --shell=kiosk --debug \
    --renderer=pixman --width="${SHOT_W:-960}" --height="${SHOT_H:-280}" --idle-time=0
sleep 1.5
run outer.log env WAYLAND_DISPLAY="$host" "$niri" -c "$here/outer.kdl"
outer=$(socket_of outer.log)
run inner.log env WAYLAND_DISPLAY="$outer" "$niri" -c "$here/inner.kdl"
inner=$(socket_of inner.log)
run foot.log env WAYLAND_DISPLAY="$inner" PS1='$ ' TERM=foot \
    foot -c "$here/foot.ini" bash --norc --noprofile
sleep 2
run tool.log env WAYLAND_DISPLAY="$inner" "$tool"
sleep 1

env -i PATH="$PATH" XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$outer" \
    HOST="$host" RAW="$work/raw" SHOT_CMD="sh '$here/capture.sh' --shot" \
    "$inject" "${SCENE:-$here/scene.keys}"

# Another scene (SCENE=file): leave its frames in $WORK/raw and stop here.
[ -z "${SCENE:-}" ] || exit 0

# Only the top of the screen has anything on it.
r=$work/raw
for f in "$r"/*.png; do
    magick "$f" -crop "${SHOT_W:-960}x${CROP_H:-200}+0+0" +repage -strip "$f"
done

# Stills for the README.
cp "$r/04-enie.png" "$img/enie.png"
cp "$r/07-e-right.png" "$img/variants.png"

# The GIF: every frame, with its own duration (1/100 s).
magick -delay 80 "$r/01-empty.png" -delay 160 "$r/02-question.png" \
    -delay 70 "$r/03-ma.png" -delay 160 "$r/04-enie.png" -delay 70 "$r/05-caf.png" \
    -delay 140 "$r/06-e.png" -delay 100 "$r/07-e-right.png" -delay 100 "$r/08-e-left.png" \
    -delay 300 "$r/09-done.png" -loop 0 -layers Optimize "$img/demo.gif"
echo "capture: wrote $img/demo.gif, enie.png and variants.png"
