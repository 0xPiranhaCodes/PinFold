# Why the macOS window rows read 56 to 64 MB on some runs

**Result: a window the system was hiding kept drawing, and Metal gave it a third drawable,
11.4 MB at 1512x1890. With that gone, a drawing window still sat at the 55.86 MB budget, and
libmalloc's space-efficient mode gives it about 3 MB back.
[ADR-0057](../../adr/0057-a-window-draws-only-while-it-shows.md) decides both
([#454](https://github.com/0xPiranhaCodes/pinfold.sh/issues/454)).**

All runs are on one Apple M1 Pro with a 5K display, macOS 27.0.1, on 2026-12-03 and 04, with a
person using the Mac. `sample.sh` prints MiB as `footprint` rounds them; `cargo xtask mem-gate`
prints MB of 10^6 bytes. `main` is a71c3f3.

## The third drawable

`sample.sh 6 busy Orca 1.5` opens a window that draws all the time, and 1.5 s later brings a
full-screen app to the front, which moves the window off screen as a person switching away does.

| | Footprint, MiB | `IOSurface`, MiB |
| --- | --- | --- |
| `main`, 6 runs | 64, 64, 63, 64, 64, 64 | 34 in all 6: three drawables |
| This change, 6 runs | 44 in all 6 | 22 in all 6: two drawables |

Tracing builds, not committed, showed the order of events on `main`: `Occluded(true)`, then one
call to `nextDrawable` that blocks for 170 to 375 ms and returns a drawable not seen before,
then `Focused(false)`. Three drawables of 11.2 MiB stay mapped 30 s later. A window covered by
another window does not do this, 1 of 8 runs: it takes a switch of Space or app. Behind a
locked screen, a build that drew before the system first showed its window read 60 to 61 MiB
with three drawables in 6 of 7 runs, and this change reads 18 to 19 MiB with none in 4 of 4,
as the window never shows.

Stopping on `Occluded` alone was tried first. With the switch 0.1 s after the core starts, 2 of
6 runs still got a third drawable: `nextDrawable` blocked for 171 and 1,092 ms, and
`Occluded(true)` reached the window only when it returned. So the renderer also skips a frame
while the one before it waits to be shown. `sample.sh 6 busy Orca 0.1` on the change as merged
reads two drawables in 4 runs and none in 2, where the window never showed.

## The margin

`sample.sh 4 busy` with no switch, so Metal's pool is counted (ADR-0030):

| | Footprint, MiB | `Malloc Small`, MiB |
| --- | --- | --- |
| `main` | 52, 53, 52, 53 | 12, 13, 12, 13 |
| This change | 47, 47, 47, 49 | 7, 7, 7, 10 |

53 MiB is 55.6 MB, against a budget of 55.86 MB. The pool is 24 regions of 128 KiB and 2.4 MiB
of `IOAccelerator` that a window holds for some seconds after it draws. A command queue of 2
buffers, and one persistent buffer in place of three `setVertexBytes` calls, left it unchanged.
`MallocSpaceEfficient=1` in the window's environment, with no other change, dropped
`Malloc Small` from 13 to 10 MiB and `Malloc Metadata` from about 900 to 600 KiB in 6 of 6 runs.

## The gate

Three runs each of `XDG_CONFIG_HOME=$(mktemp -d /tmp/pfx.XXXX) cargo xtask mem-gate`, branch
and `main` in turn, each row the gate's median of 3. The budget is 55.86 MB.

| Row, MB | `main` 1 | `main` 2 | `main` 3 | Change 1 | Change 2 | Change 3 |
| --- | --- | --- | --- | --- | --- | --- |
| Window, 1512x1890 | 49.78 | 49.89 | 49.73 | 47.38 | 46.27 | 46.27 |
| With text | 49.91 | 49.81 | 49.68 | 46.19 | 46.61 | 46.66 |
| With a full glyph cache | 50.48 | 49.91 | 49.84 | 46.66 | 46.58 | 46.66 |
| Highest of the 18 window rows | 62.78, fail | 51.59 | 51.50 | 48.20 | 48.30 | 48.32 |
| Next highest | 55.15 | 50.66 | 50.43 | 47.38 | 47.20 | 47.22 |
| Gate | fail | pass | pass | fail | pass | pass |

An earlier run of `main`, at 03c363c, read the full glyph cache row at 63.98 MB and failed five
window rows, at 55.89 to 63.98 MB.

Change 1 failed on one row, `with progress on 8 tabs`: its window never drew in two of its
three samples, as the person was in another Space, and the gate now fails such a row instead of
passing it at about 19 MB. For the same reason rows of the change read low where a window was
hidden part of the way through: 31.64, 35.14 and 35.52 MB in run 1, 34.49 and 35.80 MB in
run 3, and 9 rows over the three runs say `no CJK font`. Run 2, where nobody switched, has
neither.

The window says hello 352 ms after the core starts, against 323 ms on `main`, the medians of
16 runs each, with the re-execution and the first frame's wait together.

## Not tested

- Any other Mac, display or refresh rate, or macOS before 27.
- The time from a key to its echo on screen. `cargo xtask latency` measures it through the
  core, without a window.
- Hosted CI, where the macOS window row reads about 30 MB and nobody switches Space.
