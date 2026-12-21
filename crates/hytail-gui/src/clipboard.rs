//! Clipboard helpers for the interface's explicit Copy and Paste actions.
//!
//! CPUI 0.4 reads and writes the Linux clipboard through X11, so text copied
//! in native Wayland applications cannot be pasted. Where a Wayland session
//! is present these helpers use arboard's Wayland data-control clipboard
//! instead, and fall back to CPUI everywhere else (X11, Windows, Android).
//!
//! The keyboard shortcuts inside text inputs are CPUI's own and are not
//! affected; the buttons are the reliable path under Wayland.

use cpui::Ui;

/// Text on the clipboard, for a Paste button.
pub fn read_text(ui: &Ui<'_>) -> Option<String> {
    #[cfg(target_os = "linux")]
    if let Some(text) = linux::read() {
        return Some(text);
    }
    ui.clipboard_text()
}

/// Puts `text` on the clipboard, for a Copy button.
pub fn write_text(ui: &mut Ui<'_>, text: &str) {
    #[cfg(target_os = "linux")]
    linux::write(text);
    ui.copy_text(text.to_owned());
}

#[cfg(target_os = "linux")]
mod linux {
    fn on_wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    /// Reads the Wayland clipboard. `None` outside Wayland, or when the
    /// compositor does not offer the data-control protocol.
    pub fn read() -> Option<String> {
        if !on_wayland() {
            return None;
        }
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    /// Writes the Wayland clipboard. arboard serves the content from a
    /// background thread, so the copy outlives this call.
    pub fn write(text: &str) {
        if !on_wayland() {
            return;
        }
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text.to_owned());
        }
    }
}
