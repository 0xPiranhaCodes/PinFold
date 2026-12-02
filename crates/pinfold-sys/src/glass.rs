//! Liquid Glass behind the window's Metal view on macOS 26 and later (ADR-0055).
//!
//! The glass is an `NSGlassEffectView` in the window's frame view, ordered below winit's
//! content view, which hosts the Metal layer. It shows through every cell the renderer draws
//! translucent, and nothing else changes. Where the class does not exist, before macOS 26,
//! [`attach`] gives nothing and the caller keeps today's blur.

use std::ffi::CStr;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions,
    NSGlassEffectView, NSGlassEffectViewStyle, NSView, NSWindowOrderingMode,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const CLASS: &CStr = c"NSGlassEffectView";

/// The glass behind one window. Dropping it takes the view out of the window.
pub struct Glass {
    view: Retained<NSGlassEffectView>,
}

impl Drop for Glass {
    fn drop(&mut self) {
        self.view.removeFromSuperview();
    }
}

/// Whether this Mac has the Objective-C class `name`.
fn has_class(name: &CStr) -> bool {
    AnyClass::get(name).is_some()
}

/// Puts the glass under `window`'s content view, in dark appearance, filling the window and
/// following its size. Gives nothing off the main thread, for a handle that is not AppKit's,
/// for a view not yet in a window, or where `NSGlassEffectView` does not exist.
pub fn attach(window: &impl HasWindowHandle) -> Option<Glass> {
    let mtm = MainThreadMarker::new()?;
    // The typed class panics where the class is absent, so it is looked up by name first.
    if !has_class(CLASS) {
        return None;
    }
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let content = handle.ns_view.cast::<NSView>();
    // SAFETY: the live AppKit handle is an NSView, borrowed for this call, on the main thread.
    let content: &NSView = unsafe { content.as_ref() };
    // SAFETY: on the main thread; AppKit returns the frame view retained, or nothing before the
    // view is in a window.
    let superview = unsafe { content.superview() }?;
    let view = NSGlassEffectView::new(mtm);
    view.setFrame(superview.bounds());
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    view.setStyle(NSGlassEffectViewStyle::Regular);
    view.setCornerRadius(0.0);
    // SAFETY: AppKit's constant, a static NSString that lives as long as the process.
    let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua });
    view.setAppearance(dark.as_deref());
    superview.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(content));
    Some(Glass { view })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0055, section 4: the class is found by name, so an absent one is a fallback and not
    /// a panic. This Mac's AppKit has `NSView` and no class of the other name.
    #[test]
    fn an_absent_class_is_found_absent() {
        assert!(has_class(c"NSView"));
        assert!(!has_class(c"NSGlassEffectViewNotHere"));
    }

    /// Off the main thread, as a test runs, there is never glass.
    #[test]
    fn off_the_main_thread_there_is_no_glass() {
        struct NoWindow;
        impl HasWindowHandle for NoWindow {
            fn window_handle(
                &self,
            ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError>
            {
                Err(raw_window_handle::HandleError::Unavailable)
            }
        }
        assert!(attach(&NoWindow).is_none());
    }
}
