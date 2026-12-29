//! Clipboard helpers for the interface's Copy and Paste actions.
//!
//! On a Wayland session the primary backend is the core `wl_data_device`
//! protocol, spoken by smithay-clipboard over CPUI's own Wayland connection
//! (the one that owns the focused surface). That protocol is not filtered
//! out of Flatpak sandboxes, unlike the privileged data-control protocols
//! arboard prefers — and unlike the X11 selection, which on KDE does not
//! mirror Wayland-owned content.
//!
//! Fallbacks, in order: arboard (its Wayland data-control backend on a
//! normal desktop, X11 elsewhere), then CPUI's own clipboard (X11). They
//! only run when the native backend is unavailable, such as X11 sessions
//! and offscreen contexts.
use cpui::Ui;

/// Text on the clipboard, for Paste.
pub fn read_text(ui: &Ui<'_>) -> Option<String> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && let Some(text) = native::read(ui)
    {
        return text;
    }
    #[cfg(target_os = "linux")]
    if let Some(text) = arboard::Clipboard::new().ok().and_then(|mut cb| cb.get_text().ok()) {
        return Some(text);
    }
    ui.clipboard_text()
}

/// Puts `text` on the clipboard, for Copy.
pub fn write_text(ui: &mut Ui<'_>, text: &str) {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && native::write(ui, text) {
        return;
    }
    #[cfg(target_os = "linux")]
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(text.to_owned());
    }
    ui.copy_text(text.to_owned());
}

/// The native Wayland clipboard: core `wl_data_device` over the display
/// connection CPUI is already using for the window, so selection offers
/// arrive while our surface has keyboard focus. A worker thread owns the
/// event queue; `read` and `write` are served from the UI thread.
#[cfg(target_os = "linux")]
mod native {
    use std::sync::{Mutex, OnceLock, PoisonError};

    use cpui::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    use cpui::Ui;

    type Clipboard = smithay_clipboard::Clipboard;

    /// Created once from the first real window's display; a failed attempt
    /// (offscreen, X11 window) does not poison later calls.
    static CLIPBOARD: OnceLock<Mutex<Option<Clipboard>>> = OnceLock::new();

    fn with_clipboard<R>(ui: &Ui<'_>, f: impl FnOnce(&Clipboard) -> R) -> Option<R> {
        let slot = CLIPBOARD.get_or_init(|| Mutex::new(None));
        let mut guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_none() {
            *guard = Some(create(ui)?);
        }
        Some(f(guard.as_ref()?))
    }

    fn create(ui: &Ui<'_>) -> Option<Clipboard> {
        let handle = ui.display_handle().ok()?;
        let RawDisplayHandle::Wayland(display) = handle.as_raw() else {
            return None;
        };
        // SAFETY: CPUI's window is alive while its frame is being built, and
        // the clipboard worker only runs while the app does.
        Some(unsafe { Clipboard::new(display.display.as_ptr()) })
    }

    fn debug<T>(result: &Result<T, impl std::fmt::Display>, what: &str) {
        if std::env::var_os("HYTAIL_CLIPBOARD_DEBUG").is_some()
            && let Err(error) = result
        {
            eprintln!("clipboard native {what}: {error}");
        }
    }

    /// `Some(None)` when the native backend is available but holds no text.
    pub fn read(ui: &Ui<'_>) -> Option<Option<String>> {
        with_clipboard(ui, |clipboard| {
            let result = clipboard.load();
            debug(&result, "load");
            result.ok()
        })
    }

    pub fn write(ui: &Ui<'_>, text: &str) -> bool {
        with_clipboard(ui, |clipboard| clipboard.store(text.to_owned())).is_some()
    }
}
