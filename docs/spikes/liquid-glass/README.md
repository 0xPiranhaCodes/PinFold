# Spike: Liquid Glass behind the Metal view

Can PinFold show macOS 26's Liquid Glass (`NSGlassEffectView`) through its GLASS cells, what
does it cost in memory, and what does it do to text contrast? Input to the ADR that proposes
glass themes.

## Result

Yes. An `NSGlassEffectView` added under winit's content view, in the window's frame view, shows
through every cell the renderer already draws translucent (`GLASS`), with no change to
`pinfold-render` or `pinfold-sys`'s Metal code. It costs about 1.5 MB per window over today's
blur. Glass behind the whole window works at one opacity; glass behind the chrome only needs a
second opacity in the renderer and is not worth it yet.

The glass is legible only where the renderer keeps enough of the theme's background over it.
Over a white window behind, untinted glass at opacity 0 gives a grey ground (`#7a7a7a`) on which
Graphite Grid's idle state contrasts 1.65. From 0.7 up it passes 4.5. Plain translucency with
no glass, which is what the fallback before macOS 26 and a lost glass view give, is the worst
ground at any opacity, so a theme that passes on its background moved `1 - opacity` towards
white passes over glass too.

## What was built

`src/main.rs` opens a 1512x1890 window as PinFold does (full-size content view, transparent
title bar), draws with `pinfold_render::metal::MetalRenderer` and a theme loaded through
`pinfold_config::theme::load`, and in its glass modes adds the view:

- **Binding.** objc2-app-kit 0.3.2 has `NSGlassEffectView` and `NSGlassEffectContainerView`
  behind the `NSGlassEffectView` feature, with `style` (`Regular`, `Clear`), `tintColor`,
  `cornerRadius` and `contentView`. The class is looked up first with `AnyClass::get`, because
  the typed binding panics where the class does not exist. That lookup is the fallback: absent,
  the window gets today's blur. `--pretend-old` looks up a class that does not exist, and the
  window falls back.
- **Placement.** winit's content view hosts the `CAMetalLayer` and must stay winit's. The glass
  is added to its superview, ordered below it (`addSubview:positioned:NSWindowBelow
  relativeTo:`), with an autoresizing mask, so it needs no work on resize. The layer is already
  non-opaque when `background_opacity` is under 1, and GLASS cells and the clear already carry
  that opacity, so the glass shows exactly where the panes' default background is.
- **(a) whole window** (`window`): the glass fills the frame view. Chrome cells stay opaque, as
  today.
- **(b) chrome only** (`chrome`): the glass covers the top bar's height, the bar's cells are
  GLASS, and the panes are at the same opacity with nothing behind them.
- `--tint` sets the glass's `tintColor` to the theme's background at alpha 0.5.

## Contrast

`shots.sh` captures each mode over a white and a black window behind (`--backdrop`), and
`contrast.py` reads the ground in each and gives the lowest WCAG contrast of the text and the
five agent states on it. Text is drawn opaque, so its colour is the theme's. Graphite Grid, on
macOS 27.0.1 in dark appearance, `python3 -I contrast.py shots/*.png` over the full set
(six are committed, cropped to the top 1000 rows, and give the same numbers):

| Mode, opacity, behind | Pane ground | Lowest on pane | Bar ground | Lowest state on bar |
| --- | --- | --- | --- | --- |
| translucent 0.85, white | `#333333` | 4.85 idle | `#1a1d22` | 6.49 error |
| blur 0.85 (today), white | `#373737` | 4.57 idle | `#1a1d22` | 6.49 error |
| blur 0.85 (today), black | `#111111` | 7.25 idle | `#1a1d22` | 6.49 error |
| fallback, no class, 0.85, white | `#373737` | 4.57 idle | `#1a1d22` | 6.49 error |
| (a) glass 0, white | `#7a7a7a` | 1.65 idle ✗ | `#1a1d22` | 6.49 error |
| (a) glass 0, black | `#141414` | 7.08 idle | `#1a1d22` | 6.49 error |
| (a) glass 0.3, white | `#5b5b5b` | 2.61 idle ✗ | `#1a1d22` | 6.49 error |
| (a) glass 0.5, white | `#474747` | 3.57 idle ✗ | `#1a1d22` | 6.49 error |
| (a) glass 0.6, white | `#3d3d3d` | 4.17 idle ✗ | `#1a1d22` | 6.49 error |
| (a) glass 0.7, white | `#323232` | 4.93 idle | `#1a1d22` | 6.49 error |
| (a) glass 0.85, white | `#232323` | 6.04 idle | `#1a1d22` | 6.49 error |
| (a) glass 0.85, black | `#151515` | 7.02 idle | `#1a1d22` | 6.49 error |
| (a) glass 0, tinted, white | `#3d3d3d` | 4.17 idle ✗ | `#1a1d22` | 6.49 error |
| (a) glass 0.3, tinted, white | `#313131` | 5.00 idle | `#1a1d22` | 6.49 error |
| (a) glass 0.5, tinted, white | `#292929` | 5.59 idle | `#1a1d22` | 6.49 error |
| (b) chrome 0.3, white | `#9d9d9d` | 1.04 idle ✗ | `#878787` | 1.38 error ✗ |
| (b) chrome 0.85, white | `#333333` | 4.85 idle | `#2c2c2c` | 5.37 error |

What the numbers say:

- Over white, the glass's own ground is `#7a7a7a`, and the ground at opacity α fits
  `α × background + (1 − α) × #7a7a7a` within 2 levels (0.3: 91 predicted, 91 read; 0.5: 70,
  71; 0.7: 49, 50; 0.85: 34, 35). Over black the glass is `#141414`.
- Plain translucency over white fits `α × background + (1 − α) × #ffffff` (0.85: 54 predicted,
  51 read; blur 55). It is lighter than glass at every opacity, so it is the bound a theme check
  can use without a measured constant, and it is what a Mac before 26 shows.
- (b) at one opacity is either washed out (0.3, panes 1.04) or shows almost no glass on the bar
  (0.85, `#2c2c2c` against `#333333` for the panes). It needs a chrome opacity of its own,
  which means a second alpha in the shader and the GLASS bit on chrome cells.
- A tint lets the glass run at lower opacity (0.3 tinted passes at 5.00), but the fallback at
  the same opacity would not, so a tinted theme needs a second, higher opacity for the fallback.
  Left for later.

### The `PN_` themes at 0.8

The same captures for the four `PN_` themes (#551) at opacity 0.8, built against their branch
(`THEME=PN_Neon` and so on; two are committed). Over white, the fallback, plain translucency
with blur, is again the worst ground, and every theme holds 4.5 there:

| Theme | Glass, white | Glass, black | Fallback (blur), white | Lowest state on bar |
| --- | --- | --- | --- | --- |
| PN_Neon | `#242329` 7.19 | `#121117` 8.66 | `#3e3e44` 4.90 | 8.21 |
| PN_Holo | `#20242b` 7.69 | `#0e1219` 9.27 | `#3a3f45` 5.25 | 8.74 |
| PN_Orbit | `#242427` 7.27 | `#121214` 8.79 | `#3f3f41` 4.93 | 8.25 |
| PN_Ion | `#1e2727` 7.53 | `#0c1414` 9.19 | `#384141` 5.17 | 8.58 |

Each cell is the pane ground and the lowest contrast of text and states on it.

### PinFold's own window

The same check on PinFold's window, built from #554, not on the spike's. PinFold places its own
window, so `backdrop.swift` finds it by the window process's pid and puts a white or black
window directly under it (`orderWindow:NSWindowBelow relativeTo:` its window number), and
refuses the capture unless the window list then shows the two adjacent. `pinfold-shots.sh`
starts PinFold from a throwaway config, captures the window's rectangle over each backdrop,
and runs `check.py` on it:

| PinFold window | Over white | Over black | What it shows |
| --- | --- | --- | --- |
| PN_Neon, glass at 0.8 | `#242329` 7.19 | `#121117` 8.66 | the backdrop, through the glass |
| PN_Holo, glass at 0.8 | `#20242b` 7.69 | `#0e1219` 9.27 | the same |
| PN_Orbit, glass at 0.8 | `#242427` 7.27 | `#121214` 8.79 | the same |
| PN_Ion, glass at 0.8 | `#1e2727` 7.53 | `#0c1414` 9.19 | the same |
| PN_Neon, `background_opacity = 1` | `#0e0d14` 8.91 | `#0e0d14` 8.91 | opaque: no glass |
| Graphite Grid, 0.8 with blur | `#434343` 3.80 ✗ | `#101010` 7.31 | the blur, lighter than glass |

The glass rows equal the spike's own captures to the digit, so PinFold composites the glass as
the spike does. A window-only capture (`screencapture -l`) cannot show this: it draws the glass
view as part of the window, from nothing behind it, so a glass window reads opaque there. That
opaque `-l` ground is what a working glass window gives, and why the backdrop captures above
are the evidence. Four are committed in `shots/pinfold`, cropped to the top 1400 rows.

Graphite Grid at 0.8 over white, 3.80, is today's behaviour for a user who sets that opacity;
ADR-0049 leaves the opacity to the user under themes without `[glass]`.

## Memory

`measure.sh`: the spike window's own footprint, read with `pinfold_sys::footprint` as `cargo
xtask mem-gate` reads a window, after the mem-gate's 7 s settle, three runs per mode, 1512x1890,
no backdrop window:

| Mode | Run 1 MB | Run 2 MB | Run 3 MB |
| --- | --- | --- | --- |
| opaque | 48.78 | 48.79 | 49.09 |
| translucent 0.85 | 48.20 | 48.78 | 48.91 |
| blur 0.85 (today) | 48.15 | 48.84 | 47.99 |
| glass, whole window, 0.85 | 50.25 | 50.20 | 49.99 |
| glass, whole window, 0.3, tinted | 62.00 | 50.35 | 50.25 |
| glass, chrome only, 0.85 | 50.45 | 50.23 | 49.89 |
| glass absent, fallback to blur | 48.58 | 48.06 | 48.63 |

The glass adds 1.2 to 2.0 MB over blur by run medians (48.15 to 50.20). The 62.00 run did not
come back: five more runs of the same mode read 49.87, 49.87, 49.96, 49.94 and 50.05. The spike
is not PinFold's window (it has no core, link or tabs), so these are a difference, not a row of
the mem-gate; PinFold's own window rows are below.

PinFold's window today, `XDG_CONFIG_HOME=<short empty dir> cargo xtask mem-gate`, three runs,
the window rows: see [PinFold's window rows](#pinfolds-window-rows).

## PinFold's window rows

PinFold's own window on `main`, `XDG_CONFIG_HOME=<short empty dir> cargo xtask mem-gate`, the
window rows, in MB, limit 55.86:

| Row, 1512x1890 | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| Window on macOS | 49.63 | 54.85 | 60.88 ✗ |
| with text | 49.78 | 50.12 | 49.66 |
| with a full glyph cache | 51.04 | 50.02 | 49.61 |
| with 8 tabs | 49.63 | 54.82 | 49.86 |
| with its context menu open | 49.51 | 49.71 | 49.79 |
| with a Rewind prompt | 49.94 | 50.05 | 61.44 ✗ |
| with a program's toast | 49.81 | 50.02 | 61.39 ✗ |
| with the markdown reader | 49.23 | 49.56 | 48.92 |
| with the inbox open over 8 agents | 50.27 | 49.79 | 49.81 |
| after the inbox closed over 8 agents | 49.68 | 49.76 | 50.92 |
| with an answer prompt over the inbox, 8 agents | 49.99 | 50.10 | 51.10 |
| with the timeline open on that run | 49.97 | 50.02 | 50.58 |
| after the timeline closed on that run | 50.07 | 49.97 | 49.78 |
| with an agent run | 49.33 | 49.43 | 50.92 |
| with progress on 8 tabs | 51.51 | 51.73 | 52.15 |
| with the inbox open over 8 agents and 16 outside | 49.63 | 50.12 | 51.79 |
| with 8 agents needing you | 49.89 | 49.84 | 49.86 |

Run 3's three rows marked ✗ read 60.88 to 61.44 where its other rows read 48.92 to 52.15, and
run 2's first and 8-tab rows read 54.8 where run 1 read 49.6: this is `main`, with no glass,
so the window rows jump by 5 to 11 MB now and then on this Mac. The glass row's numbers in
#554 are read against the same run's plain window row for that reason. Run 1's checkpoint and core rows failed because the disk
filled during it, not for memory; they are not window rows. Runs that reuse a `target` from an
earlier run can stop at "checkpoint take printed no JSON line": the gate's `fs::copy` into
`target/release-core` rewrites the old binary in place, and macOS kills it (exit 137) for a code
signature that no longer matches its cached one. Deleting `target/release-core/pinfold` and
`pinfold-window` before a run avoids it. The glass window's own row is in #554.

## How the captures are taken

Only the test window is captured, never the screen: `screencapture -l <window number>` gives
the test window alone, but it renders the glass without what is behind it (the same `#202020`
over white and over black), so the composited pixels come from `screencapture -R` over the
test window's own rectangle. Both spike windows sit at the floating level at fixed positions,
the backdrop under the test window, so no other app's window comes between. `check.py` then
refuses a capture unless every glyph core of the `-l` capture is in the `-R` capture and the
empty pane is one colour, and `shots.sh` deletes a refused capture and takes it again, up to
three times. Earlier versions without fixed positions, the floating level and the check
captured the desktop once and another app's window twice; those files were deleted at once.

## Not verified

- Light appearance. Every number above is in dark appearance; the glass adapts to it. The ADR
  should force the glass view's appearance from the theme, which this spike did not try.
- Active and inactive windows. One capture of tinted glass at 0.5 read `#494949` where three
  more read `#292929`; a window that lost focus is the likely cause and was not pinned down.
- `Clear` style, `cornerRadius` under the rounded window corner, and the glass with the native
  full-screen space.
- Wallpapers. The bound above holds for any backdrop between black and white, but a backdrop
  is not the only input: the glass also refracts and lights its edges.
- Older macOS. This Mac runs 27.0.1; the fallback was exercised only with `--pretend-old`.

## Run it

```sh
cd docs/spikes/liquid-glass
cargo build --release
./shots.sh                        # THEME="Dracula" ./shots.sh for another theme
python3 -I contrast.py shots/*.png
./measure.sh
./pinfold-shots.sh <path to pinfold-core> shots/pinfold PN_Neon 'theme = "PN_Neon"'
```

Throwaway code, kept out of the product workspace (ADR-0019).
