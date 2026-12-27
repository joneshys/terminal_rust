//! Contraste y jerarquía de la paleta `sereno` (🧪 Quinn): AA >= 4.5.

use terminal::theme::{contrast, dark};

#[test]
fn text_muted_and_faint_pass_wcag_aa_on_background() {
    let p = dark();
    assert!(contrast(p.text, p.bg) >= 4.5);
    assert!(contrast(p.muted, p.bg) >= 4.5);
    assert!(contrast(p.faint, p.bg) >= 4.5);
    assert!(contrast(p.text, p.surface) >= 4.5);
    assert!(contrast(p.muted, p.surface) >= 4.5);
    assert!(contrast(p.faint, p.sidebar) >= 4.5);
    assert!(contrast(p.faint, p.surface) >= 4.5);
}

#[test]
fn accent_and_ok_pass_wcag_aa_on_surfaces() {
    let p = dark();
    assert!(contrast(p.accent_text, p.accent) >= 4.5);
    assert!(contrast(p.accent, p.surface) >= 4.5);
    assert!(contrast(p.ok, p.surface) >= 4.5);
}

#[test]
fn surfaces_have_progressive_elevation() {
    let p = dark();
    let lum = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    assert!(lum(p.bg) < lum(p.sidebar));
    assert!(lum(p.sidebar) < lum(p.surface));
    assert!(lum(p.surface) < lum(p.surface_hi));
}
