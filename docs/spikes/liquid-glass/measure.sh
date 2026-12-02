#!/bin/sh
# The spike window's own footprint (pinfold_sys::footprint, as `cargo xtask mem-gate` reads a
# window) after the mem-gate's 7 s settle, three runs per mode, at 1512x1890 with no backdrop.
# Run from this directory after `cargo build --release`.
set -u
bin=${CARGO_TARGET_DIR:-target}/release/spike-liquid-glass
row() {
    label=$1; shift
    runs=""
    for run in 1 2 3; do runs="$runs $(timeout 30 "$bin" "$@" --measure 2>/dev/null)"; done
    echo "| $label |$(echo $runs | sed 's/ / | /g; s/^/ /') |"
}
echo "| Mode | Run 1 MB | Run 2 MB | Run 3 MB |"
echo "| --- | --- | --- | --- |"
row "opaque" opaque
row "translucent 0.85" translucent
row "blur 0.85 (today)" blur
row "glass, whole window, 0.85" window --opacity 0.85
row "glass, whole window, 0.3, tinted" window --opacity 0.3 --tint
row "glass, chrome only, 0.85" chrome --opacity 0.85
row "glass absent, fallback to blur" window --pretend-old
