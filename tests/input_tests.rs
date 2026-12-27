//! Escribir en la app real: teclado → shell → bloque (🧪 Quinn).

use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use terminal::{State, view};

fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn wait(rt: &mut Runtime<State>, done: fn(&State) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(&rt.state) {
        assert!(
            Instant::now() < end,
            "tiempo agotado: {:?}",
            rt.state.blocks
        );
        std::thread::sleep(Duration::from_millis(20));
        rt.state.drain();
    }
    rt.frame(0.0);
}

#[test]
fn typing_and_enter_runs_the_command_and_history_recalls_it() {
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut state = State::live();
    state.start_shell(|| {});
    let mut rt = Runtime::new(state, view, (1120.0, 700.0), env);
    rt.frame(0.0);
    wait(&mut rt, |s| !s.cwd.is_empty());

    let (x, y) = rt.find("cmd").expect("campo de entrada");
    assert!(y < 700.0, "la entrada debe verse en la ventana: y={y}");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    press(&mut rt, Key::Text("echo hola".to_owned()), Mods::default());
    assert_eq!(rt.state.input.text, "echo hola");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.input.text, "");
    wait(&mut rt, |s| !s.is_running());
    assert_eq!(rt.state.blocks[0].output, ["hola"]);
    assert!(rt.state.blocks[0].ok);
    let time = &rt.state.blocks[0].time;
    let parts: Vec<u32> = time.split(':').filter_map(|p| p.parse().ok()).collect();
    assert!(time.len() == 8 && parts.len() == 3, "hora HH:MM:SS: {time}");

    press(&mut rt, Key::Up, Mods::default());
    assert_eq!(rt.state.input.text, "echo hola");
    press(&mut rt, Key::Down, Mods::default());
    assert_eq!(rt.state.input.text, "");

    press(&mut rt, Key::Text("sleep 30".to_owned()), Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    std::thread::sleep(Duration::from_millis(800));
    press(&mut rt, Key::Command('c'), Mods::default());
    wait(&mut rt, |s| !s.is_running());
    assert!(!rt.state.blocks[1].ok);

    press(&mut rt, Key::Text("clear".to_owned()), Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.blocks.is_empty());
}
