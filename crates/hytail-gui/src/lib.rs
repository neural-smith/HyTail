//! HyTail's shared CPUI interface.
//!
//! One `App` drives the desktop window and the Android activity; only the
//! bridge backend differs between them.

#[cfg(target_os = "android")]
pub mod android;
pub mod clipboard;
pub mod platform;
pub mod session;
pub mod theme;
pub mod ui;

use cpui::Options;

/// Runs the desktop window with the shared interface.
#[cfg(not(target_os = "android"))]
pub fn run() -> Result<(), cpui::Error> {
    let (light, dark) = theme::themes();
    cpui::run(
        Options::new("HyTail")
            .size(690, 540)
            .min_size(520, 410)
            .app_id("org.neural_smith.HyTail")
            .themes(light, dark),
        ui::App::default(),
    )
}

/// The Android entry point, loaded from `libhytail_gui.so` by CPUI's activity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: cpui::AndroidApp) {
    android::init(&android);
    let (light, dark) = theme::themes();
    let options = Options::new("HyTail")
        .app_id("org.neural_smith.HyTail")
        .themes(light, dark);
    if let Err(error) = cpui::run(android, options, ui::App::default()) {
        eprintln!("HyTail: {error}");
    }
}
