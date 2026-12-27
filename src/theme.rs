//! Paleta `sereno`: carbón neutro + un solo acento teal apagado.
//! Misma familia cromática que el tema `sereno` de OpenCode (una sola hues, sin arcoíris).

use rune::{Color, oklcha};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub surface_hi: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub ok: Color,
    pub ok_soft: Color,
    pub warn: Color,
    pub danger: Color,
    pub danger_soft: Color,
}

pub fn dark() -> Palette {
    Palette {
        bg: oklcha(0.16, 0.008, 220.0, 1.0),
        sidebar: oklcha(0.185, 0.008, 220.0, 1.0),
        surface: oklcha(0.22, 0.009, 220.0, 1.0),
        surface_hi: oklcha(0.27, 0.010, 220.0, 1.0),
        border: oklcha(1.0, 0.0, 0.0, 0.08),
        border_strong: oklcha(1.0, 0.0, 0.0, 0.16),
        text: oklcha(0.93, 0.005, 220.0, 1.0),
        muted: oklcha(0.74, 0.008, 220.0, 1.0),
        faint: oklcha(0.62, 0.008, 220.0, 1.0),
        accent: oklcha(0.75, 0.065, 185.0, 1.0),
        accent_soft: oklcha(0.75, 0.065, 185.0, 0.13),
        accent_text: oklcha(0.20, 0.030, 190.0, 1.0),
        ok: oklcha(0.76, 0.075, 155.0, 1.0),
        ok_soft: oklcha(0.76, 0.075, 155.0, 0.12),
        warn: oklcha(0.80, 0.110, 80.0, 1.0),
        danger: oklcha(0.72, 0.150, 25.0, 1.0),
        danger_soft: oklcha(0.30, 0.070, 25.0, 1.0),
    }
}

/// Contraste WCAG (1.0 = mismo color, 21.0 = blanco sobre negro).
/// `Color` ya está en sRGB lineal, así que basta la luminancia ponderada.
pub fn contrast(a: Color, b: Color) -> f32 {
    let l = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let (hi, lo) = (l(a).max(l(b)), l(a).min(l(b)));
    (hi + 0.05) / (lo + 0.05)
}
