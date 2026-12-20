// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! Gasho.GPUI's colors, which egpui's components draw with: gasho-web's dark theme (`.dark` of
//! `apps/web/src/index.css`, its oklch values in sRGB), as the defaults of Gasho.GPUI's `src/ui/theme/palette.rs` and
//! its `egpui_theme` in `src/ui/theme.rs`. The installer takes no theme plugin, so they are constants here.

use gpui::{App, Hsla, px, rgba};

/// `--background`.
const BACKGROUND: u32 = 0x0a0a0aff;
/// `--foreground`.
const FOREGROUND: u32 = 0xfafafaff;
/// `--surface`.
const SURFACE: u32 = 0x121212ff;
/// `--surface-raised`.
const SURFACE_RAISED: u32 = 0x1b1b1bff;
/// `--surface-hover`.
const SURFACE_HOVER: u32 = 0x242424ff;
/// `--primary`.
const PRIMARY: u32 = 0xe5e5e5ff;
/// `--muted-foreground`.
const MUTED_FG: u32 = 0xa1a1a1ff;
/// neutral-500: text dimmer than `--muted-foreground`.
const SUBTLE_FG: u32 = 0x737373ff;
/// `--destructive`.
const DESTRUCTIVE: u32 = 0xff6467ff;
/// `--border`: white at 10%.
const BORDER: u32 = 0xffffff1a;
/// `--border-hover`: white at 22%.
const BORDER_HOVER: u32 = 0xffffff38;
/// `--ring` at half its alpha, as Gasho.GPUI gives egpui its focus ring.
const RING: u32 = 0x73737380;
/// A monospace font each platform has, as Gasho.GPUI's `MONO`.
const MONO: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(target_os = "windows") {
    "Consolas"
} else {
    "Liberation Mono"
};
/// `--radius` (`RADIUS_LG` of Gasho.GPUI): egpui's `rounded_sm` to `rounded_2xl` are then Gasho's.
const RADIUS: f32 = 10.0;

fn color(value: u32) -> Hsla {
    rgba(value).into()
}

/// egpui's theme in Gasho.GPUI's colors.
fn egpui_theme() -> egpui::Theme {
    let primary = color(PRIMARY);
    egpui::Theme {
        bg: color(BACKGROUND),
        surface: color(SURFACE),
        surface_hover: color(SURFACE_HOVER),
        surface_raised: color(SURFACE_RAISED),
        border: color(BORDER),
        border_hover: color(BORDER_HOVER),
        border_subtle: color(BORDER),
        text_primary: color(FOREGROUND),
        text_secondary: color(MUTED_FG),
        text_subtle: color(MUTED_FG),
        text_muted: color(SUBTLE_FG),
        text_disabled: color(SUBTLE_FG),
        accent: primary,
        accent_subtle: primary.opacity(0.06),
        accent_glow: primary.opacity(0.08),
        accent_ring: color(RING),
        indicator_active: color(RING),
        destructive: color(DESTRUCTIVE),
        // The platform's own UI font: the installer does not carry Gasho.GPUI's Gen Interface JP yet, and egpui's
        // Geist and JetBrains Mono are not loaded (`egpui::init`), so naming them would draw in what GPUI falls back to.
        font_sans: ".SystemUIFont".into(),
        font_mono: MONO.into(),
        radius: px(RADIUS),
        ..egpui::Theme::dark()
    }
}

/// Tailwind's green-400, as the design has it: what has gone in.
pub fn success() -> Hsla {
    color(0x4ade80ff)
}

/// Tailwind's amber-400, as the design has it: what the person has to see to.
pub fn warning() -> Hsla {
    color(0xfbbf24ff)
}

/// Sets egpui's theme, which its components draw with.
pub fn set(cx: &mut App) {
    cx.set_global(egpui_theme());
}
