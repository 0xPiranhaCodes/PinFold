//! Spike: Liquid Glass (NSGlassEffectView, macOS 26+) behind PinFold's Metal view.
//!
//! `cargo run --release -- <mode> [--theme NAME] [--opacity F] [--tint] [--backdrop white|black]
//! [--shot PATH | --measure] [--pretend-old]`
//!
//! Modes: `opaque`, `translucent` (today's opacity, no blur), `blur` (today's opacity and
//! winit's private-CGS blur), `window` (glass behind the whole window), `chrome` (glass behind
//! the top bar only, panes at the same opacity).

use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{NSColor, NSGlassEffectView, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use pinfold_config::theme::Theme;
use pinfold_proto::{Cell, Frame, GLASS};
use pinfold_render::cpu::Renderer;
use pinfold_render::font::Font;
use pinfold_render::metal::MetalRenderer;
use pinfold_render::padding::Padding;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, PhysicalSize};

/// Where the test window sits, in points from the top left of the main screen.
const AT: (f64, f64) = (200.0, 200.0);
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::macos::WindowAttributesExtMacOS;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId, WindowLevel};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Opaque,
    Translucent,
    Blur,
    GlassWindow,
    GlassChrome,
}

struct Args {
    mode: Mode,
    theme: String,
    opacity: f32,
    tint: bool,
    backdrop: Option<&'static str>,
    shot: Option<String>,
    measure: bool,
    pretend_old: bool,
}

fn args() -> Args {
    let mut raw = std::env::args().skip(1);
    let mode = match raw.next().as_deref() {
        Some("opaque") => Mode::Opaque,
        Some("translucent") => Mode::Translucent,
        Some("blur") => Mode::Blur,
        Some("window") => Mode::GlassWindow,
        Some("chrome") => Mode::GlassChrome,
        _ => {
            eprintln!("usage: spike-liquid-glass opaque|translucent|blur|window|chrome [options]");
            std::process::exit(2);
        }
    };
    let mut args = Args {
        mode,
        theme: "Graphite Grid".into(),
        opacity: if mode == Mode::Opaque { 1.0 } else { 0.85 },
        tint: false,
        backdrop: None,
        shot: None,
        measure: false,
        pretend_old: false,
    };
    while let Some(flag) = raw.next() {
        match flag.as_str() {
            "--theme" => args.theme = raw.next().unwrap_or_default(),
            "--opacity" => args.opacity = raw.next().and_then(|f| f.parse().ok()).unwrap_or(0.85),
            "--tint" => args.tint = true,
            "--backdrop" => {
                args.backdrop = Some(if raw.next().as_deref() == Some("black") { "black" } else { "white" })
            }
            "--shot" => args.shot = raw.next(),
            "--measure" => args.measure = true,
            "--pretend-old" => args.pretend_old = true,
            other => panic!("unknown flag {other}"),
        }
    }
    args
}

/// Loads a bundled theme by name through PinFold's own loader, from a throwaway config.
fn theme(name: &str) -> Theme {
    let dir = std::env::temp_dir().join(format!("glass-spike-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("pinfold.toml");
    std::fs::write(&config, format!("theme = {name:?}\n")).unwrap();
    let (theme, notes) = pinfold_config::theme::load(&config).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    for note in notes {
        eprintln!("theme note: {note}");
    }
    theme
}

fn ns_view(window: &Window) -> *mut AnyObject {
    let RawWindowHandle::AppKit(handle) = window.window_handle().unwrap().as_raw() else {
        unreachable!("macOS only")
    };
    handle.ns_view.as_ptr().cast()
}

fn ns_colour(rgb: u32, alpha: f64) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from((rgb >> shift) & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), alpha)
}

/// Puts a glass view under winit's content view: over its whole frame, or over its top
/// `height` points. Returns false where the class does not exist (macOS before 26), so the
/// caller can fall back to the blur.
fn add_glass(window: &Window, height: Option<f64>, tint: Option<u32>, pretend_old: bool) -> bool {
    let name = if pretend_old { c"NSGlassEffectViewNotHere" } else { c"NSGlassEffectView" };
    if AnyClass::get(name).is_none() {
        return false;
    }
    let mtm = MainThreadMarker::new().unwrap();
    let content = ns_view(window);
    // SAFETY: winit's handle is a live NSView on the main thread; its superview is the
    // window's frame view. The class exists (checked above), so the typed binding is sound.
    unsafe {
        let superview: *mut AnyObject = msg_send![content, superview];
        let bounds: NSRect = msg_send![superview, bounds];
        let frame = match height {
            None => bounds,
            Some(h) => NSRect::new(
                NSPoint::new(0.0, bounds.size.height - h),
                NSSize::new(bounds.size.width, h),
            ),
        };
        let glass = NSGlassEffectView::new(mtm);
        glass.setFrame(frame);
        // Width sizable, and height sizable or pinned to the top (NSViewMinYMargin).
        let mask: usize = if height.is_none() { 2 | 16 } else { 2 | 8 };
        let () = msg_send![&*glass, setAutoresizingMask: mask];
        glass.setCornerRadius(0.0);
        if let Some(rgb) = tint {
            glass.setTintColor(Some(&ns_colour(rgb, 0.5)));
        }
        let glass: &NSView = &glass;
        let () = msg_send![superview, addSubview: glass, positioned: -1_isize, relativeTo: content];
    }
    true
}

/// A frame: the top bar with the five agent states, then pane text over the glass.
fn frame(theme: &Theme, rows: u16, columns: u16, glass_chrome: bool) -> Frame {
    let pane = theme.background | GLASS;
    let bar = if glass_chrome { pane } else { theme.chrome.tab };
    let mut cells = vec![Cell { character: ' ', foreground: theme.foreground, background: pane }; usize::from(rows) * usize::from(columns)];
    let mut put = |row: u16, column: &mut u16, text: &str, colour: u32, ground: u32| {
        for character in text.chars() {
            if row < rows && *column < columns {
                cells[usize::from(row) * usize::from(columns) + usize::from(*column)] =
                    Cell { character, foreground: colour, background: ground };
            }
            *column += 1;
        }
    };
    let s = theme.states;
    let states = [
        ("◆ api  needs you", s.needs_you),
        ("● build  running", s.running),
        ("✓ docs  done", s.done),
        ("✕ tests  error", s.error),
        ("○ shell  idle", s.idle),
    ];
    let mut column = 0;
    for c in 0..columns {
        put(0, &mut { c }, " ", theme.foreground, bar);
    }
    for (text, colour) in states {
        put(0, &mut column, " ", colour, bar);
        put(0, &mut column, text, colour, bar);
        put(0, &mut column, "  ", colour, bar);
    }
    let lines: [(&str, u32); 8] = [
        ("$ cargo test --workspace --no-fail-fast", theme.foreground),
        ("   Compiling pinfold-render v0.1.0-beta.5", theme.green),
        ("    Finished `test` profile in 41.2s", theme.foreground),
        ("test glass::falls_back_before_macos_26 ... ok", theme.green),
        ("test glass::contrast_over_white ... FAILED", theme.red),
        ("warning: unused import `NSColor`", theme.yellow),
        ("note: see docs/spikes/liquid-glass/README.md", theme.blue),
        ("~/pinfold on main via 🦀 1.99", theme.magenta),
    ];
    for (row, (text, colour)) in (2..).zip(lines) {
        put(row, &mut 1, text, colour, pane);
    }
    for (row, (text, colour)) in (11..).zip(states) {
        put(row, &mut 1, text, colour, pane);
    }
    Frame { rows, columns, cells, ..Frame::default() }
}

struct App {
    args: Args,
    theme: Theme,
    window: Option<Window>,
    backdrop: Option<Window>,
    renderer: Option<MetalRenderer>,
}

impl App {
    fn draw(&mut self) {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else { return };
        let size = window.inner_size();
        let scale = window.scale_factor();
        let padding = Padding::scaled(scale);
        renderer.resize(size.width, size.height, padding);
        let (rows, columns) = padding.grid(size.width, size.height, renderer.cell_size());
        let glass_chrome = self.args.mode == Mode::GlassChrome;
        renderer.draw(&frame(&self.theme, rows, columns, glass_chrome)).unwrap();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let size = PhysicalSize::new(1512, 1890);
        if let Some(colour) = self.args.backdrop {
            let backdrop = event_loop
                .create_window(Window::default_attributes().with_inner_size(PhysicalSize::new(1800, 2100)).with_position(LogicalPosition::new(100.0, 100.0)).with_window_level(WindowLevel::AlwaysOnTop).with_title("backdrop"))
                .unwrap();
            let rgb = if colour == "white" { 0xffffff } else { 0x000000 };
            // SAFETY: a live NSView on the main thread; NSWindow retains the colour.
            unsafe {
                let native: *mut AnyObject = msg_send![ns_view(&backdrop), window];
                let () = msg_send![native, setBackgroundColor: &*ns_colour(rgb, 1.0)];
            }
            self.backdrop = Some(backdrop);
        }
        let opaque = self.args.mode == Mode::Opaque;
        let attributes = Window::default_attributes()
            .with_inner_size(size)
            .with_position(LogicalPosition::new(AT.0, AT.1))
            // Floating, as the backdrop is, so no other app's window comes between them.
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_title("liquid-glass spike")
            .with_transparent(!opaque)
            .with_fullsize_content_view(true)
            .with_titlebar_transparent(true)
            .with_title_hidden(true);
        let window = event_loop.create_window(attributes).unwrap();
        let scale = window.scale_factor();
        let mut renderer = MetalRenderer::new(&window, Font::bundled().unwrap(), 13.0 * scale as f32, || ()).unwrap();
        renderer.set_colours(self.theme.background, None);
        let translucent = renderer.set_background_opacity(self.args.opacity);
        window.set_transparent(translucent);
        let tint = self.args.tint.then_some(self.theme.background);
        let fell_back = match self.args.mode {
            Mode::Blur => {
                window.set_blur(true);
                false
            }
            Mode::GlassWindow => !add_glass(&window, None, tint, self.args.pretend_old),
            Mode::GlassChrome => {
                let padding = Padding::scaled(scale);
                let bar = (padding.top + renderer.cell_size().1 + padding.gap) as f64 / scale;
                !add_glass(&window, Some(bar), tint, self.args.pretend_old)
            }
            _ => false,
        };
        if fell_back {
            eprintln!("NSGlassEffectView is absent: falling back to the blur");
            window.set_blur(translucent);
        }
        // SAFETY: a live NSView on the main thread.
        let number: isize = unsafe {
            let native: *mut AnyObject = msg_send![ns_view(&window), window];
            msg_send![native, windowNumber]
        };
        eprintln!("window {number}, scale {scale}, glass {}", !fell_back && matches!(self.args.mode, Mode::GlassWindow | Mode::GlassChrome));
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.draw();
        if let Some(path) = self.args.shot.clone() {
            // `-l` renders a window's glass without what is behind it, so the composited
            // pixels come from the test window's own rectangle on screen, in points (-R).
            // The window is placed at AT, inside the backdrop, so the rectangle holds only the
            // test window over the backdrop.
            let size = self.window.as_ref().unwrap().inner_size().to_logical::<f64>(scale);
            let rect = format!("-R{},{},{},{}", AT.0, AT.1, size.width, size.height);
            let s = self.theme.states;
            let colours = [self.theme.background, self.theme.foreground, s.needs_you, s.running, s.done, s.error, s.idle];
            let colours: Vec<String> = colours.iter().map(|c| format!("{c:06x}")).collect();
            std::fs::write(format!("{path}.colours"), colours.join(" ") + "\n").unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                let window = std::process::Command::new("screencapture")
                    .args(["-x", "-o", &format!("-l{number}"), &format!("{path}.window.png")])
                    .status();
                let rect = std::process::Command::new("screencapture").args(["-x", &rect, &path]).status();
                let _ = std::io::Write::write_all(
                    &mut std::io::stderr(),
                    format!("screencapture {path}: {window:?} {rect:?}\n").as_bytes(),
                );
                std::process::exit(0);
            });
        }
        if self.args.measure {
            std::thread::spawn(|| {
                // The mem-gate's window settle.
                std::thread::sleep(Duration::from_secs(7));
                let bytes = pinfold_sys::footprint(std::process::id()).unwrap();
                println!("{:.2}", bytes as f64 / 1e6);
                std::process::exit(0);
            });
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested | WindowEvent::Resized(_) => self.draw(),
            _ => {}
        }
    }
}

fn main() {
    let args = args();
    let theme = theme(&args.theme);
    let event_loop = EventLoop::new().unwrap();
    let mut app = App { args, theme, window: None, backdrop: None, renderer: None };
    event_loop.run_app(&mut app).unwrap();
}
