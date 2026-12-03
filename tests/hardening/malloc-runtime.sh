#!/bin/sh
# Shows that the hardened runtime keeps libmalloc's MallocSpaceEfficient (ADR-0054, #562).
# It runs by hand on macOS, from the repository root:
#
#   sh tests/hardening/malloc-runtime.sh [path/to/PinFold.app]
#
# 1. A probe, unsigned, ad hoc signed, and ad hoc signed with the hardened runtime, prints its
#    footprint after freeing 64 MB of small blocks, with the variable 0 and 1.
# 2. Given a signed app, its core runs with MallocStackLogging=1: libmalloc prints a line each
#    time it starts, so two lines under one pid show it read a Malloc variable both before and
#    after the core re-executed itself with MallocSpaceEfficient=1.
set -eu

WORK=$(mktemp -d /tmp/pfmalloc.XXXXXX)
trap 'rm -rf "$WORK"' EXIT

cc -O1 -o "$WORK/plain" tests/hardening/malloc-runtime.c
cp "$WORK/plain" "$WORK/adhoc"
cp "$WORK/plain" "$WORK/runtime"
codesign --force --sign - "$WORK/adhoc" 2>/dev/null
codesign --force --sign - --options runtime "$WORK/runtime" 2>/dev/null

for probe in plain adhoc runtime; do
  for value in 0 1; do
    printf '%-8s MallocSpaceEfficient=%s  ' "$probe" "$value"
    MallocSpaceEfficient=$value "$WORK/$probe"
  done
done

if [ $# -gt 0 ]; then
  core=$1/Contents/MacOS/pinfold-core
  echo "== $core: $(codesign -dv "$core" 2>&1 | grep -Eo 'flags=[^ ]+')"
  # An unknown flag makes the core print its usage and exit, after the re-execution.
  MallocStackLogging=1 "$core" --malloc-runtime-probe 2>&1 | grep 'recording malloc' || true
fi
