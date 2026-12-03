#!/bin/sh
# Captures PinFold's own window (not the spike's) over a white and a black backdrop that
# backdrop.swift puts directly under it, so the glass shows through only what is behind it.
#
# ./pinfold-shots.sh <pinfold binary> <out dir> <name> <config toml line>...
# e.g. ./pinfold-shots.sh ../../../target/release/pinfold shots PN_Neon 'theme = "PN_Neon"'
#
# Each capture is the window's rectangle only (`screencapture -R`), refused by check.py unless
# every glyph core of the window-only capture (`-l`) is in it and the empty pane is one colour.
set -u
bin=$1 out=$2 name=$3; shift 3
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
home=$(mktemp -d /tmp/pfs.XXXX)
mkdir -p "$home/pinfold" "$home/run"
printf '%s\n' "$@" > "$home/pinfold/pinfold.toml"
# Twelve lines of text at the top, then an idle shell, so the lower panes stay empty.
printf '#!/bin/sh\nfor i in 1 2 3 4 5 6 7 8 9 10 11 12; do echo "glass check line $i"; done\nexec /bin/sh\n' > "$home/agent.sh"
chmod +x "$home/agent.sh"
XDG_CONFIG_HOME=$home XDG_RUNTIME_DIR=$home/run HOME=$home SHELL=$home/agent.sh \
    "$bin" --window 1 1512x1890 >/dev/null 2>"$home/log" &
core=$!
sleep 6
window=$(pgrep -P "$core" -f pinfold-window | head -1)
[ -n "$window" ] || { echo "no window process"; cat "$home/log"; kill "$core"; exit 1; }
status=0
for backdrop in ffffff 000000; do
    shot=$out/$name-$backdrop.png
    ok=
    for attempt in 1 2 3; do
        swift "$here/backdrop.swift" "$window" "$backdrop" 8 > "$home/where" &
        drop=$!
        sleep 4
        read -r number x y w h < "$home/where"
        if grep -q '^ordered' "$home/where"; then
            screencapture -x -o -l"$number" "$shot.window.png"
            screencapture -x -R"$x,$y,$w,$h" "$shot"
            if python3 -I "$here/check.py" "$shot" "$shot.window.png"; then ok=1; fi
        fi
        wait "$drop"
        rm -f "$shot.window.png"
        [ -n "$ok" ] && break
        rm -f "$shot"
    done
    [ -n "$ok" ] || { echo "refused $shot"; status=1; }
done
kill "$core"; wait "$core" 2>/dev/null
grep -i "glass\|opacity" "$home/log"
rm -rf "$home"
exit $status
