# ADR-0057: A window draws only while it shows, and runs with libmalloc's space-efficient mode

- **Status:** Accepted
- **Date:** 2026-12-03

## Context

`cargo xtask mem-gate` read the macOS window rows over their 55.86 MB budget on some runs
([#454](https://github.com/0xPiranhaCodes/pinfold.sh/issues/454)), and ADR-0030 left a window
with three or four drawables unexplained. The spike in
[`docs/spikes/hidden-window`](../spikes/hidden-window/README.md) finds two causes.

**A third drawable.** The window server takes no frame from a window it is hiding: during a
switch to another Space or app, and behind a locked screen. A frame presented then stays in
flight, the next call to `nextDrawable` blocks, for 170 ms to over a second in the traces, and
it returns a third drawable, 11.4 MB at 1512x1890, which Metal keeps. `maximumDrawableCount` of
2 does not stop it. The call blocks the main thread, so the window cannot even hear that it is
hidden. Runs on a Mac whose user switched away from the gate's windows read 61 to 64 MB.

**No margin when Metal's pool is counted.** A window that drew in its last seconds holds
5.4 MiB that Metal owns (ADR-0030), and with it two drawables read 55.2 to 56.0 MB on `main`.
ADR-0030 measured 54.15 to 54.8 MB, so about 1.2 MB of margin has gone since.

## Decision

1. A window draws only while the system says it shows. `WindowEvent::Occluded` sets it; a
   window that shows again is drawn at once. On macOS a new window draws nothing until the
   system first says it shows, as one opened behind a locked screen never does.
2. On Metal, a frame is skipped while the frame before it waits to be shown. The drawable's
   presented handler says when it is, and wakes the event loop to draw the skipped frame, once
   and only if one was skipped. A frame that has waited 1 s no longer holds the next one back,
   so a handler that never comes cannot stop a window for good. Offscreen, nothing waits.
3. On macOS `pinfold-window` runs with `MallocSpaceEfficient=1`, by the re-execution ADR-0054
   gives the core, and restores the caller's setting for what it starts.
4. The gate fails a macOS window row whose window reads less than its two drawables: it never
   drew, and proves nothing.

## Alternatives

- **Raise the budget.** The third drawable is 11.4 MB of real memory a hidden window holds.
- **Stop drawing on `Occluded` alone.** Measured: it misses a switch during startup, where the
  window is blocked in `nextDrawable` before the event reaches it, 2 of 6 runs.
- **A queue of 2 command buffers, or one buffer in place of `setVertexBytes`.** Measured:
  neither changes what Metal's pool holds.
- **Have the core set the variable for the window it starts.** A window started another way,
  by the app bundle or by hand, would run without it.
- **An sRGB window, to build fewer ColorSync tables.** ADR-0030 turned it down for its effect
  on how colours are matched.

## Consequences

- A hidden window holds two drawables, and one that never showed holds none. What changed
  while it was hidden is drawn when it shows.
- A new macOS window is empty for the frame between showing and its first draw. Before, its
  first frame was drawn before it showed.
- Frames closer together than the display's refresh wait for the one before them instead of
  blocking in `nextDrawable`, and each such frame is composed twice. A window printing 50
  lines a second drew 205 frames in 7 s against 237.
- The window's heap reads about 3 MiB lower, and the window starts through one more `execve`.
- The gate's macOS window rows need the screen unlocked and their windows in view: a row whose
  window never drew fails, and one hidden part of the way through reads low.
- `pinfold-sys` depends on `block2` directly, for the handler. `objc2-metal` already built it.

Revisit if the presented handler proves late on a display with a variable refresh rate, or if
a Mac holds a third drawable while its window shows.

## Amendment, 2026-12-04

Decision 4 does not apply on GitHub-hosted runners. There a macOS window row read 23.46 MB on
`main` before this ADR, barely over the 22.86 MB of two drawables, as the runner's virtual GPU
does not count drawables as a Mac's does: a drawn window reads about 46 MB on an M1 Pro.
Decision 3's allocator setting takes about 3 MB off, so every row fell under the line and
failed as "never drew" on `main` after #567. The check stays on for local runs, where it
catches a hidden window, and the gate skips it when `GITHUB_ACTIONS` is set.
