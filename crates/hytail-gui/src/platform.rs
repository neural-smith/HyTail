//! Host integration the shared interface cannot do through CPUI alone.

/// Opens `url` in the user's browser.
///
/// Failures are deliberately ignored: a missing opener must never take the
/// bridge down or crash the interface.
pub fn open_url(url: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = crate::android::open_url(url);
    }
    #[cfg(not(target_os = "android"))]
    {
        use std::process::Command;
        let result = if cfg!(target_os = "windows") {
            Command::new("cmd").args(["/C", "start", "", url]).spawn()
        } else if cfg!(target_os = "macos") {
            Command::new("open").arg(url).spawn()
        } else {
            Command::new("xdg-open").arg(url).spawn()
        };
        let _ = result;
    }
}
