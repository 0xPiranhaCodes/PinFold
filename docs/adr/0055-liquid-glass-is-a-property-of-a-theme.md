# ADR-0055: Liquid Glass is a property of a theme, drawn by NSGlassEffectView

- **Status:** Accepted
- **Date:** 2026-11-29
- **Accepted by:** the maintainer, 2026-11-29, in review of [#550], with three answers recorded
  below: ADR-0049 section 3 changes as section 3 says, a user theme's `[glass]` is ignored with
  one log line and never refused, and `Config::background_opacity` becomes `Option<f32>`.

## Context

On macOS PinFold's window can be translucent today: `background_opacity` makes the panes'
default background translucent, and `background_blur` asks winit to blur what is behind,
through a private CoreGraphics call with its radius fixed at 80 (`apply_background` in
`crates/pinfold-ui/src/window.rs`). The renderer marks those cells `GLASS`, and they, the clear
and the padding carry the opacity to the `CAMetalLayer` (`crates/pinfold-render/src/metal.rs`).
ADR-0049 section 3 says both keys work under any theme.

macOS 26 brings Liquid Glass, and AppKit draws it with `NSGlassEffectView`. The maintainer asked
for it in PinFold, and for a set of futuristic themes named `PN_<name>` that, alone among
themes, get it. Those themes are `PN_Neon`, `PN_Holo`, `PN_Orbit` and `PN_Ion`, bundled as
ordinary themes first (`crates/pinfold-config/themes/`).

The spike `docs/spikes/liquid-glass/` measured it on macOS 27.0.1, dark appearance, with
PinFold's own renderer and theme loader, at 1512x1890:

- **It works with no change to the renderer.** An `NSGlassEffectView` added to the window's
  frame view, under winit's content view, shows through exactly the cells drawn `GLASS`.
  objc2-app-kit 0.3.2, already a dependency of `pinfold-sys`, binds the class behind its
  `NSGlassEffectView` feature. The typed binding panics where the class does not exist, so the
  class is looked up by name first, and its absence is the fallback.
- **Memory.** The spike window's footprint after the mem-gate's settle, three runs each: blur
  at 0.85 48.15, 48.84 and 47.99 MB; glass behind the whole window at 0.85 50.25, 50.20 and
  49.99 MB. So about 1.2 to 2.0 MB a window.
- **Contrast.** Over a white window behind, untinted glass at opacity 0 is `#7a7a7a`, and
  Graphite Grid's idle state reads 1.65 on it; at 0.6 it reads 4.17, at 0.7 4.93, at 0.85
  6.04. Today's blur at 0.85 reads 4.57 there. The ground at opacity α fits `α × background +
  (1 − α) × #7a7a7a` for glass and `α × background + (1 − α) × #ffffff` for plain translucency,
  which is lighter at every opacity. So the background moved `1 − α` towards white is a ground
  no backdrop makes worse, with glass or with today's blur.
- **Glass behind the chrome only** does not work at one opacity: at 0.3 the panes read 1.04,
  and at 0.85 the bar's glass is `#2c2c2c` beside the panes' `#333333`, hardly there.

The rules this must keep: `unsafe` only in `pinfold-sys`; the window may fail, never a PTY;
agent states are glyph, colour and word at 4.5 on their ground (ADR-0049 section 5); prompts
drawn by PinFold stay opaque and outside pane text (ADR-0049 section 6); config is untrusted
input (`docs/design/threat-model.md`).

## Decision

### 1. A theme declares glass with a `[glass]` table

```toml
[glass]
opacity = 0.8
```

- `opacity` is required in the table, a number from 0.5 to 1. It is the opacity the theme's
  panes have over the glass, and the lowest the theme is checked at.
- Only a **bundled** theme's `[glass]` is used. In a user's theme file, or under `[colors]` in
  `pinfold.toml`, the table parses and is ignored, with one log line saying glass is only for
  PinFold's own themes. Such a file is never refused for it. So a user who copies `PN_Neon.toml` into `themes/` to change a colour
  gets an ordinary theme, not a refused file.
- The four `PN_` themes gain `opacity = 0.8`. No other bundled theme has the table.
- Glass is for dark themes: a `[glass]` on a theme whose background is light by ADR-0049's 0.179
  is ignored with a log line. Every number above is in dark appearance, and the glass view is
  given the dark appearance (`NSAppearanceNameDarkAqua`) so the system's light mode does not
  change its ground. A light glass theme needs its own measurement first.

### 2. The check: one more surface

For a glass theme, ADR-0049 section 5's surfaces gain a sixth, **glass**: the background moved
`1 − opacity` towards white, `#ffffff`. The states step on it as on the others, so a theme
whose state falls short is made legible rather than refused, and the check of section 5,
including the fallback, holds on six surfaces. The foreground must also contrast at least 4.5
on it; if it does not, the theme is used without glass, the log names the ratio, and the panes
are opaque. The `PN_` themes pass without a step: a test in `theme.rs` holds their text and
states to 4.5 on that ground at 0.8 and their states to the file's.

Prompts and chrome are opaque, as today, so section 6 does not change.

### 3. `background_opacity` and `background_blur` under a glass theme

This **changes ADR-0049 section 3**, which said both keys work under any theme, and which now
points here. Under a theme
without `[glass]` they work as today. Under a glass theme on macOS:

| The user's `background_opacity` | Opacity drawn | Behind the panes, macOS 26 and later | Before 26 |
| --- | --- | --- | --- |
| not set | the theme's | glass | today's blur |
| from the theme's to under 1 | the user's | glass | today's blur |
| under the theme's | the theme's, and the log says so once | glass | today's blur |
| 1 | 1 | nothing: the glass view is not made | nothing |

- `background_blur` is not read under a glass theme: glass replaces the blur on 26, and the
  fallback turns the blur on whatever it says, since the theme was checked for any backdrop.
- To tell "not set" from 1, `Config::background_opacity` becomes `Option<f32>`; its range and
  its default for every other theme, 1, do not change.
- A reload that changes theme or either key adds or drops the view as the table says. On Linux
  a glass theme is an ordinary theme, as both keys are macOS only.

### 4. Where the code goes

- **`pinfold-sys`**, `glass.rs`, behind the `menu` feature, which only the window builds and
  which already brings objc2-app-kit; it gains the `NSGlassEffectView` and `NSAppearance`
  features of that crate, and no new crate. One function, `glass::attach(window) ->
  Option<Glass>`: on the main thread, with an AppKit handle, and only if `NSGlassEffectView`
  exists by name, it adds the view to the content view's superview, ordered below it, with an
  autoresizing mask, corner radius 0, style regular and the dark appearance. `Glass` removes the
  view when dropped. Each `unsafe` block has a `// SAFETY:` comment. Absent class, other thread,
  other handle: `None`, and the caller falls back.
- **`pinfold-config`** parses `[glass]` and runs the check of section 2. The core reads neither.
- **`pinfold-ui`**, `apply_background`, picks glass, blur or neither by the table above, and
  keeps the `Glass` beside the window.
- **Whole window, not chrome only.** The renderer is unchanged: chrome needs a second opacity
  in the shader and the `GLASS` bit on chrome cells before it can sit on glass, which waits
  until someone asks for it.

### 5. Memory

`cargo xtask mem-gate` gains "Window on macOS under PN_Neon, 1512x1890". It is the spike's
1.2 to 2.0 MB over the plain window row, inside the window budget, which does not change. A
window not under a glass theme makes no view and is unchanged. The `[glass]` table is 4 bytes
on the theme.

### 6. Security

- No new input crosses a trust boundary: `[glass]` is one number in a theme file, parsed in the
  window with the file checks of ADR-0049 section 2, and out of range refuses the file as any
  bad key does.
- Program output cannot reach the glass: the view sits under the Metal layer, which pane cells
  and PinFold's opaque prompts are drawn on. A program can make its own pane opaque with OSC 11,
  as today, never more translucent.
- A hostile wallpaper or window behind cannot make the states illegible, because the check uses
  the worst ground any backdrop gives.

### 7. Slices

Each one PR of about 400 changed lines, in this order.

1. `pinfold_sys::glass`, the features, and a test that the absent class gives `None`. The
   ADR-0049 section 3 amendment landed with this ADR.
2. `[glass]` in `pinfold-config`, the bundled-only rule, the sixth surface, `Option` for
   `background_opacity`, and `docs/configuration.md`.
3. `apply_background` in the window, reload, the mem-gate row, and window captures of a `PN_`
   theme over a white and a black backdrop with the spike's `check.py` and `contrast.py`.
4. `opacity = 0.8` in the four `PN_` themes, and their docs.

## Consequences

- PinFold's own themes show Liquid Glass on macOS 26 and later and look as today's blur before
  it, at the same opacity and with the same legibility.
- A user cannot add glass to their own theme. If that is wanted, the check already holds for any
  dark theme, and section 1's bundled-only rule is the one line to change.
- `background_opacity` and `background_blur` mean less under a glass theme than under others.
  `docs/configuration.md` must say so beside the keys.
- About 1.5 MB more per window under a glass theme, none otherwise.
- Revisit if the light appearance or an inactive window is measured to give a lighter ground
  than white-backed translucency (the spike could not pin either down), if users want glass
  behind the chrome, if a tint is wanted (the spike's tinted glass passed at 0.3, but the
  fallback at 0.3 would not), or if `NSGlassEffectView` changes in a later macOS.

[#550]: https://github.com/0xPiranhaCodes/pinfold.sh/pull/550
