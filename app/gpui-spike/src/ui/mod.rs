pub mod main;
pub mod overlay;

use gpui_kit::*;

/// The CSS custom properties from app/src/styles.css, light and dark.
pub struct Palette {
    pub bg: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub line: Rgba,
    pub line2: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub faint: Rgba,
    pub accent: Rgba,
    pub accent_ink: Rgba,
    pub accent_soft: Rgba,
    pub rec: Rgba,
    pub rec_ink: Rgba,
    pub rec_soft: Rgba,
    pub ok: Rgba,
}

/// System appearance, overridable with EARS_SPIKE_APPEARANCE=light|dark.
pub fn appearance(window: &Window) -> WindowAppearance {
    match std::env::var("EARS_SPIKE_APPEARANCE").as_deref() {
        Ok("dark") => WindowAppearance::Dark,
        Ok("light") => WindowAppearance::Light,
        _ => window.appearance(),
    }
}

pub fn palette(window: &Window) -> Palette {
    let dark = matches!(appearance(window), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    if dark {
        Palette {
            bg: rgb(0x17181b),
            surface: rgb(0x1f2125),
            raised: rgb(0x292b31),
            line: rgb(0x32353c),
            line2: rgb(0x4d515a),
            text: rgb(0xecedef),
            dim: rgb(0xb3b7be),
            faint: rgb(0x969ba3),
            accent: rgb(0x8aa4ff),
            accent_ink: rgb(0x0e1533),
            accent_soft: rgba(0x8aa4ff24),
            rec: rgb(0xff6f61),
            rec_ink: rgb(0x2b0b08),
            rec_soft: rgba(0xff6f6121),
            ok: rgb(0x4fc890),
        }
    } else {
        Palette {
            bg: rgb(0xf5f5f2),
            surface: rgb(0xffffff),
            raised: rgb(0xecece8),
            line: rgb(0xdcdcd6),
            line2: rgb(0x8e9197),
            text: rgb(0x1b1c1f),
            dim: rgb(0x4f5359),
            faint: rgb(0x666a71),
            accent: rgb(0x3554d1),
            accent_ink: rgb(0xffffff),
            accent_soft: rgba(0x3554d11a),
            rec: rgb(0xd63a2c),
            rec_ink: rgb(0xffffff),
            rec_soft: rgba(0xd63a2c17),
            ok: rgb(0x15774b),
        }
    }
}
