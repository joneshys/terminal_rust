//! vim real dentro de la app: teclado → PTY → archivo (🧪 Quinn).

use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use terminal::{State, view};

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    std::thread::sleep(Duration::from_millis(150));
    rt.state.drain();
    rt.frame(0.0);
}

fn wait(rt: &mut Runtime<State>, what: &str, done: impl Fn(&State) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(&rt.state) {
        assert!(
            Instant::now() < end,
            "tiempo agotado ({what}): {:?} {:?}",
            rt.state.full,
            rt.state.blocks
        );
        std::thread::sleep(Duration::from_millis(30));
        rt.state.drain();
    }
    rt.frame(0.0);
}

#[test]
fn vim_can_edit_and_save_a_file() {
    let path = std::env::temp_dir().join(format!("terminal-vim-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut state = State::live();
    state.start_shell(|| {});
    let mut rt = Runtime::new(state, view, (1120.0, 700.0), env);
    rt.frame(0.0);
    wait(&mut rt, "shell", |s| !s.cwd.is_empty());
    let (x, y) = rt.find("cmd").expect("campo de entrada");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    let file = path.to_string_lossy().replace('\\', "/");
    press(
        &mut rt,
        Key::Text(format!("vim -u NONE -i NONE \"{file}\"")),
    );
    press(&mut rt, Key::Enter);
    wait(&mut rt, "abrir vim", |s| s.full.is_some());

    press(&mut rt, Key::Text("i".to_owned()));
    press(&mut rt, Key::Text("hola mundo".to_owned()));
    wait(&mut rt, "ver el texto", |s| {
        s.full
            .as_ref()
            .is_some_and(|f| f.lines.iter().any(|l| l.starts_with("hola mundo")))
    });
    press(&mut rt, Key::Escape);
    press(&mut rt, Key::Text(":wq".to_owned()));
    press(&mut rt, Key::Enter);
    wait(&mut rt, "salir de vim", |s| {
        s.full.is_none() && !s.is_running()
    });

    let saved = std::fs::read_to_string(&path).expect("archivo guardado");
    assert_eq!(saved.trim_end(), "hola mundo");
    assert_eq!(rt.state.blocks.len(), 1);
    assert!(rt.state.blocks[0].ok);
    let _ = std::fs::remove_file(&path);
}
