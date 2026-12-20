//! Catppuccin themes for CPUI: Latte for the light appearance and Mocha for
//! the dark one. CPUI names its colors by role, so the palette is mapped onto
//! those roles instead of being used literally.
use cpui::{Color, Theme};

/// Catppuccin Mocha (dark).
pub fn mocha() -> Theme {
    let base = Theme::dark()
        .with_accent(Color::hex(0x74c7ec))
        .with_font_size(15.0);
    let red = Color::hex(0xf38ba8);
    let green = Color::hex(0xa6e3a1);
    let pink = Color::hex(0xf5c2e7);
    Theme {
        background: Color::hex(0x1e1e2e),
        foreground: Color::hex(0xcdd6f4),
        surface: Color::hex(0x181825),
        muted: Color::hex(0x313244),
        muted_foreground: Color::hex(0xa6adc8),
        border: Color::hex(0x45475a),
        border_strong: Color::hex(0x585b70),
        danger: red,
        danger_hover: red.mix(Color::hex(0xffffff), 0.10),
        danger_active: red.mix(Color::hex(0x000000), 0.12),
        danger_foreground: Color::hex(0x1e1e2e),
        success: green,
        success_foreground: Color::hex(0x1e1e2e),
        warning: pink,
        warning_foreground: Color::hex(0x1e1e2e),
        tooltip: Color::hex(0x313244),
        tooltip_foreground: Color::hex(0xcdd6f4),
        ..base
    }
}

/// Catppuccin Latte (light).
pub fn latte() -> Theme {
    let base = Theme::light()
        .with_accent(Color::hex(0x209fb5))
        .with_font_size(15.0);
    let red = Color::hex(0xd20f39);
    let green = Color::hex(0x40a02b);
    let pink = Color::hex(0xea76cb);
    Theme {
        background: Color::hex(0xeff1f5),
        foreground: Color::hex(0x4c4f69),
        surface: Color::hex(0xe6e9ef),
        muted: Color::hex(0xccd0da),
        muted_foreground: Color::hex(0x6c6f85),
        border: Color::hex(0xbcc0cc),
        border_strong: Color::hex(0xacb0be),
        danger: red,
        danger_hover: red.mix(Color::hex(0x000000), 0.10),
        danger_active: red.mix(Color::hex(0x000000), 0.20),
        danger_foreground: Color::hex(0xeff1f5),
        success: green,
        success_foreground: Color::hex(0xeff1f5),
        warning: pink,
        warning_foreground: Color::hex(0xeff1f5),
        tooltip: Color::hex(0xccd0da),
        tooltip_foreground: Color::hex(0x4c4f69),
        ..base
    }
}

/// The pair CPUI picks from according to the system appearance.
pub fn themes() -> (Theme, Theme) {
    (latte(), mocha())
}

/// Sapphire, for text and custom drawing that need the accent directly.
pub fn sapphire(dark: bool) -> Color {
    if dark { Color::hex(0x74c7ec) } else { Color::hex(0x209fb5) }
}
