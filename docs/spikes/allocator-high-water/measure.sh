#!/bin/sh
# Measures what the core keeps after #476's 64 agent launches and #502's 1,000 API calls,
# with macOS's default allocator and with MallocSpaceEfficient=1 (proposed ADR-0054).
#
# Usage: docs/spikes/allocator-high-water/measure.sh [runs]   (macOS, from the workspace root)
# Needs target/release-core/pinfold-core and pinfold, which `cargo xtask mem-gate` builds.
# Prints, per row and allocator: the median phys_footprint in MB (10^6 bytes) and the live heap
# in bytes that `heap -s` counts, then how long `pinfold-core --replay` takes on the truecolor
# corpus. The inputs follow `write_rewind_inputs` ("off") and `write_api_inputs` in xtask.
set -eu
runs=${1:-3}
root=$(pwd)
core=$root/target/release-core/pinfold-core
tools=$root/target/release-core/pinfold
corpus=$root/target/corpora/truecolor
[ -x "$core" ] && [ -x "$tools" ] || { echo "build first: cargo xtask mem-gate" >&2; exit 1; }
dir=$(mktemp -d /tmp/pfhw.XXXX)
trap 'kill ${pid:-} 2>/dev/null || true; rm -rf "$dir"' EXIT
# The generated scripts quote paths in single quotes.
case "$root$dir" in *\'*) echo "refusing a path with a single quote" >&2; exit 1 ;; esac
# Only the core gets the space-efficient allocator, and only in its rows.
unset MallocSpaceEfficient

# 8 panes that only sleep.
mkdir -p "$dir/idle/pinfold"
: > "$dir/idle/pinfold/pinfold.toml"
printf '#!/bin/sh\nexec /bin/sleep 86400\n' > "$dir/idle/agent.sh"

# 8 agent panes that each launch 8 quick agents in tabs, one at a time, then take and list
# checkpoints on all 64 runs over `pinfold mcp`, with [rewind] off. Each makes done<pane> only if
# all of that succeeded.
l=$dir/launch
mkdir -p "$l/pinfold" "$l/state" "$l/work"
echo a > "$l/work/a.txt"
printf '[rewind]\nenabled = false\n' > "$l/pinfold/pinfold.toml"
for p in 0 1 2 3 4 5 6 7; do
    printf '#!/bin/sh\nexit 0\n' > "$l/quick$p.sh"
    chmod +x "$l/quick$p.sh"
    printf '[agents.quick%s]\ncommand = ["%s"]\n' "$p" "$l/quick$p.sh" >> "$l/pinfold/pinfold.toml"
done
cat > "$l/agent.sh" <<EOF
#!/bin/sh
cd '$l/work' || exit 1
'$tools' ctl status running 'checkpoints'
me=\$('$tools' ctl list | grep -o '^[0-9]*\*' | tr -d '*')
ok=1
i=0; while [ \$i -lt 8 ]; do
  '$tools' agent quick\$me --tab 2>/dev/null || ok=0
  id=\$('$tools' ctl list --json | tr '}' '\n' | grep -F "/quick\$me.sh\"" | sed 's/.*"id":\([0-9]*\).*/\1/')
  while [ -n "\$id" ] && '$tools' ctl list --json | grep -q "\"id\":\$id,"; do sleep 0.1; done
  i=\$((i + 1))
done
{ echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}'
p=8; while [ \$p -lt 72 ]; do
  for name in checkpoint_take_v1 checkpoint_list_v1; do
    printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"%s","arguments":{"pane":%s}}}\n' \$p \$name \$p
  done
  p=\$((p + 1))
done; } | '$tools' mcp > /dev/null || ok=0
[ \$ok = 1 ] && : > '$l'/done\$me
exec /bin/sleep 86400
EOF

# The first pane makes 1,000 `pinfold ctl list` calls once `go` appears, then makes `done`.
a=$dir/api
mkdir -p "$a/pinfold"
: > "$a/pinfold/pinfold.toml"
cat > "$a/agent.sh" <<EOF
#!/bin/sh
cd '$a' && mkdir lock 2>/dev/null || exec /bin/sleep 86400
while [ ! -e go ]; do /bin/sleep 0.1; done
i=0; while [ \$i -lt 1000 ]; do '$tools' ctl list >/dev/null || exit; i=\$((i + 1)); done
: > done
exec /bin/sleep 86400
EOF
chmod +x "$dir"/*/agent.sh

footprint_of() { footprint -p "$1" 2>/dev/null | awk '/phys_footprint:/ { print $2 * 1024; exit }'; }
live_of() { heap -s "$1" 2>/dev/null | sed -n 's/^All zones: [0-9]* nodes (\([0-9]*\) bytes).*/\1/p' | head -1; }

# once <row> <settle>: starts a core over the row, settles, prints "<footprint> <live>".
once() {
    rt=$(mktemp -d /tmp/pfrt.XXXX)
    rm -rf "$a/lock" "$a/go" "$a/done" "$l"/done*
    env $malloc XDG_CONFIG_HOME="$dir/$1" SHELL="$dir/$1/agent.sh" HOME="$dir/$1/state" \
        XDG_STATE_HOME="$dir/$1/state" XDG_RUNTIME_DIR="$rt" "$core" --idle 8 >/dev/null 2>&1 &
    pid=$!
    sleep "$2"
    if [ "$1" = api ]; then
        : > "$a/go"
        wait_for "$a/done" $pid ""
        sleep 3
    fi
    if [ "$1" = launch ] && [ "$(ls "$l"/done* 2>/dev/null | wc -l)" -ne 8 ]; then
        echo "the launches had not all succeeded after $2 s" >&2; exit 1
    fi
    echo "$(footprint_of $pid) $(live_of $pid)"
    kill $pid
    wait $pid 2>/dev/null || true
    rm -rf "$rt"
}

# wait_for <file> <pid> <pattern or ""> : until the file exists (or holds the pattern), failing
# if the process ends or 300 s pass.
wait_for() {
    t=0
    while if [ -n "$3" ]; then ! grep -q "$3" "$1" 2>/dev/null; else [ ! -e "$1" ]; fi; do
        kill -0 "$2" 2>/dev/null && [ $t -lt 1500 ] || { echo "no $1 from $2" >&2; exit 1; }
        sleep 0.2; t=$((t + 1))
    done
}

median() { sort -n | awk '{ v[NR] = $1 } END { print v[int((NR + 1) / 2)] }'; }

echo "| Row | Allocator | Footprint, MB | Live heap, bytes |"
echo "| --- | --- | --- | --- |"
for mode in default space-efficient; do
    malloc=; if [ $mode = space-efficient ]; then malloc=MallocSpaceEfficient=1; fi
    for row in "idle 5" "launch 90" "api 3"; do
        set -- $row
        : > "$dir/readings"
        n=0; while [ $n -lt "$runs" ]; do once "$1" "$2" >> "$dir/readings"; n=$((n + 1)); done
        fp=$(cut -d' ' -f1 < "$dir/readings" | median)
        live=$(cut -d' ' -f2 < "$dir/readings" | median)
        printf '| %s | %s | %.2f | %s |\n' "$1" $mode "$(echo "$fp / 1000000" | bc -l)" "$live"
    done
done

# The cost: seconds to drain a 26.8 MB truecolor corpus through one pane, the median of runs.
[ -f "$corpus" ] || exit 0
for mode in default space-efficient; do
    malloc=; if [ $mode = space-efficient ]; then malloc=MallocSpaceEfficient=1; fi
    : > "$dir/times"
    n=0; while [ $n -lt "$runs" ]; do
        start=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
        env $malloc "$core" --replay "$corpus" > "$dir/out" 2>/dev/null &
        pid=$!
        wait_for "$dir/out" $pid drained
        perl -MTime::HiRes=time -e "printf \"%.3f\n\", time - $start" >> "$dir/times"
        kill $pid; wait $pid 2>/dev/null || true
        n=$((n + 1))
    done
    echo "replay, $mode: $(median < "$dir/times") s"
done
