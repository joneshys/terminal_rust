//! Copiar errores y salidas, y navegación por ruta.

use rune::{Env, Runtime};
use terminal::tools::Panel;
use terminal::{State, flow, view};

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("falta {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn errors_can_be_copied_from_the_block_and_from_the_panel() {
    let mut state = State::default();
    let block = &mut state.blocks[0];
    block.command = "gh pr merge 1".to_owned();
    block.output = vec!["GraphQL: no".to_owned(), "segunda línea".to_owned()];
    state.panel = Panel::Git;
    state.panel_note = "NO se envió (código 1)".to_owned();
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut rt = Runtime::new(state, view, (1120.0, 900.0), env);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    rt.frame(0.0);

    click(&mut rt, "copy-0");
    assert_eq!(
        clipboard.text().as_deref().map(String::as_str),
        Some("$ gh pr merge 1\nGraphQL: no\nsegunda línea")
    );
    click(&mut rt, "copy-note");
    assert_eq!(
        clipboard.text().as_deref().map(String::as_str),
        Some("NO se envió (código 1)")
    );
}

#[test]
fn the_path_is_split_into_clickable_parents() {
    assert_eq!(
        flow::crumbs("/d/Rust/mi carpeta"),
        [
            ("/".to_owned(), "/".to_owned()),
            ("d".to_owned(), "/d".to_owned()),
            ("Rust".to_owned(), "/d/Rust".to_owned()),
            ("mi carpeta".to_owned(), "/d/Rust/mi carpeta".to_owned()),
        ]
    );
}
