#!/bin/sh
# Captures the test window in every mode over a white and a black backdrop, refusing any
# capture another window came into (check.py). Run from this directory after
# `cargo build --release`. Captures are of the test window's rectangle only.
set -u
bin=${CARGO_TARGET_DIR:-target}/release/spike-liquid-glass
mkdir -p shots
shot() {
    name=$1; shift
    [ -f "shots/$name.png" ] && return
    for attempt in 1 2 3; do
        timeout 20 "$bin" "$@" --shot "shots/$name.png" >/dev/null 2>&1
        if python3 -I check.py "shots/$name.png" "shots/$name.png.window.png"; then
            rm -f "shots/$name.png.window.png"
            return
        fi
        rm -f "shots/$name.png" "shots/$name.png.colours" "shots/$name.png.window.png"
        echo "$name: attempt $attempt refused and deleted"
    done
}
theme=${THEME:-Graphite Grid}
tag=$(printf %s "$theme" | tr ' ' '_')
for bd in white black; do
    for o in 0 0.3 0.5 0.6 0.7 0.85; do shot "$tag-window-$o-$bd" window --theme "$theme" --opacity $o --backdrop $bd; done
    for o in 0 0.3 0.5; do shot "$tag-window-$o-tint-$bd" window --theme "$theme" --opacity $o --tint --backdrop $bd; done
    for o in 0.3 0.85; do shot "$tag-chrome-$o-$bd" chrome --theme "$theme" --opacity $o --backdrop $bd; done
    shot "$tag-translucent-0.85-$bd" translucent --theme "$theme" --backdrop $bd
    shot "$tag-blur-0.85-$bd" blur --theme "$theme" --backdrop $bd
    shot "$tag-fallback-0.85-$bd" window --theme "$theme" --pretend-old --backdrop $bd
done
