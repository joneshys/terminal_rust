//! Pruebas de la vista base (🧪 Quinn): happy path, casos borde y estado inicial.

use rune::{Env, Runtime};
use terminal::{State, view};

fn runtime() -> Runtime<State> {
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut rt = Runtime::new(State::default(), view, (1120.0, 700.0), env);
    rt.frame(0.0);
    rt
}

fn click_key(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("Elemento {key} presente"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    // Rune entrega `on_press` durante el frame siguiente al pointer_up.
    rt.frame(0.0);
}

#[test]
fn initial_state_has_seeded_blocks() {
    let rt = runtime();
    assert_eq!(rt.state.blocks.len(), 3);
    assert_eq!(rt.state.selected, 0);
    assert!(rt.find("add-block").is_some());
    assert!(rt.find("block-0").is_some());
}

#[test]
fn pressing_add_block_appends_and_selects_it() {
    let mut rt = runtime();
    click_key(&mut rt, "add-block");
    assert_eq!(rt.state.blocks.len(), 4);
    assert_eq!(rt.state.selected, 3);
}

#[test]
fn repeated_presses_accumulate_blocks() {
    let mut rt = runtime();
    for expected in 4..=6 {
        click_key(&mut rt, "add-block");
        assert_eq!(rt.state.blocks.len(), expected);
    }
}

#[test]
fn clicking_a_block_selects_it() {
    let mut rt = runtime();
    click_key(&mut rt, "block-2");
    assert_eq!(rt.state.selected, 2);
}

#[test]
fn clicking_a_tab_switches_active_tab() {
    let mut rt = runtime();
    assert_eq!(rt.state.active_tab, 0);
    click_key(&mut rt, "tab-1");
    assert_eq!(rt.state.active_tab, 1);
}

#[test]
fn selecting_out_of_range_is_ignored() {
    let mut state = State::default();
    state.select(99);
    assert_eq!(state.selected, 0);
}

#[test]
fn only_visible_lines_are_built() {
    let mut state = State::default();
    let block = state.blocks[0].clone();
    state.blocks = (0..100)
        .map(|_| {
            let mut b = block.clone();
            b.output = (0..200).map(|i| format!("línea {i}")).collect();
            b
        })
        .collect();
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut rt = Runtime::new(state, view, (1120.0, 700.0), env);
    rt.frame(0.0);
    rt.frame(0.0);
    let built = rt.elements().len();
    assert!(built < 2000, "elementos construidos: {built}");
}
