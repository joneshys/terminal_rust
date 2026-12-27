//! Terminal estilo Warp en Rust + Rune — núcleo de estado y vista.

#![forbid(unsafe_code)]

pub mod alt;
pub mod complete;
pub mod diff;
pub mod flow;
pub mod panel;
pub mod plan;
pub mod review;
pub mod screen;
pub mod shell;
pub mod state;
pub mod theme;
pub mod tools;
pub mod view;

use rune::{AppSpec, Tx, Waker};

pub use state::{Block, State};
pub use view::view;

pub fn app_spec() -> AppSpec<State> {
    AppSpec::<State> {
        scenes: &[("one-block", |s| s.add_block())],
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("terminal", (1120.0, 700.0), State::live, view)
    }
}

fn setup(s: &mut State, waker: Waker) {
    s.start_shell(move || waker());
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    if !s.focus_requested {
        s.focus_requested = true;
        tx.focus("cmd", false);
    }
    s.forward_typed();
    s.drain()
}
