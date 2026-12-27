//! Terminal estilo Warp en Rust + Rune.
//! `cargo run` abre la ventana; `-- --snap terminal.png` renderiza headless.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    rune::run(terminal::app_spec());
}
