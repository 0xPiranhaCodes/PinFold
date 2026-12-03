#!/bin/sh
# Prints one line per run of a measuring window: its footprint, its drawables' surfaces and its
# small-block heap, as `footprint` rounds them, in MiB.
# Usage, from the repository root, after `cargo xtask mem-gate` has built the binaries:
#   docs/spikes/hidden-window/sample.sh <runs> <busy|idle> [app] [seconds]
# `busy` runs a shell that prints a line every 20 ms, so the window draws all the time. With
# `app`, that app is brought to the front `seconds` after the core starts (default 1.5): if it
# is full screen, or in another Space, that hides the window as a person switching away does.
set -eu
runs=$1
screen=$2
app=${3:-}
after=${4:-1.5}
dir=$(mktemp -d /tmp/pfh.XXXXXX)
mkdir "$dir/config"
trap 'rm -rf "$dir"' EXIT
printf '#!/bin/sh\ni=0; while :; do i=$((i+1)); echo "line $i"; sleep 0.02; done\n' >"$dir/busy.sh"
chmod +x "$dir/busy.sh"
[ "$screen" = busy ] && export SHELL="$dir/busy.sh"
field() {
    grep -m1 "$1" "$dir/footprint" | awk '{print $1 $2}'
}
run=0
while [ "$run" -lt "$runs" ]; do
    run=$((run + 1))
    mkfifo "$dir/line"
    XDG_CONFIG_HOME="$dir/config" XDG_RUNTIME_DIR="$dir" \
        target/release-core/pinfold-core --window 1 1512x1890 >"$dir/line" 2>/dev/null &
    core=$!
    if [ -n "$app" ]; then (sleep "$after" && open -a "$app") & fi
    read -r window <"$dir/line"
    rm "$dir/line"
    sleep 7
    footprint --pid "$window" >"$dir/footprint" 2>&1
    kill "$core" "$window" 2>/dev/null || true
    wait "$core" 2>/dev/null || true
    printf '%s footprint %s surfaces %s malloc-small %s\n' "$run" \
        "$(grep -m1 -o 'Footprint: [0-9]* MB' "$dir/footprint" | cut -d' ' -f2)" \
        "$(field IOSurface)" "$(field 'Malloc Small')"
done
