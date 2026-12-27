//! Flujo completo del panel de Git con un `gh` falso: clics, teclado y órdenes enviadas.

use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use terminal::{State, view};

const FAKE: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> "$(dirname "$0")/log"
case "$1 $2" in
  "api user") echo yo ;;
  "pr list") echo '[{"number":2,"title":"del bot","author":{"login":"bot"},"headRefOid":"abc","statusCheckRollup":[{"conclusion":"SUCCESS"}]}]' ;;
esac
"#;

fn settle(rt: &mut Runtime<State>) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        rt.state.drain();
        if !rt.state.is_running() && !rt.state.cwd.is_empty() {
            break;
        }
        assert!(Instant::now() < end, "tiempo agotado");
        std::thread::sleep(Duration::from_millis(20));
    }
    rt.update(|_, _| {});
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("falta {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

#[test]
fn requesting_changes_and_closing_send_exactly_what_was_confirmed() {
    let dir = std::env::temp_dir().join(format!("terminal-gh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("carpeta");
    std::fs::write(dir.join("gh"), FAKE).expect("gh falso");
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut state = State::live();
    state.start_shell(|| {});
    let mut rt = Runtime::new(state, view, (1120.0, 900.0), env);
    rt.frame(0.0);
    settle(&mut rt);
    let win = dir.to_string_lossy().replace('\\', "/");
    rt.state.input.insert(&format!(
        "cd \"{win}\" && chmod +x gh && export PATH=\"$(cygpath -u \"{win}\"):$PATH\""
    ));
    rt.state.submit();
    settle(&mut rt);
    let log = || std::fs::read_to_string(dir.join("log")).unwrap_or_default();

    click(&mut rt, "panel-git");
    settle(&mut rt);
    let (x, y) = rt.find("cmd").expect("entrada");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    // Sin comentario: el siguiente Enter es el comentario, no un comando.
    let blocks = rt.state.blocks.len();
    click(&mut rt, "changes-2");
    click(&mut rt, "cmd");
    press(&mut rt, Key::Text("falta la 'prueba'".to_owned()));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.blocks.len(), blocks, "no se ejecuta como comando");
    assert!(
        !log().contains("pr review"),
        "nada sin confirmar: {}",
        log()
    );
    // Mientras se confirma no hay nada más en el panel que pueda taparlo.
    assert!(rt.find("reload").is_none() && rt.find("diff-2").is_none());
    click(&mut rt, "confirm");
    settle(&mut rt);
    settle(&mut rt);
    assert!(
        log().contains("pr review 2 --request-changes --body falta la 'prueba'"),
        "{}",
        log()
    );

    // Cancelar no envía; confirmar cierra y borra la rama.
    click(&mut rt, "close-2");
    click(&mut rt, "cancel");
    assert!(!log().contains("pr close"));
    click(&mut rt, "delete-2");
    click(&mut rt, "confirm");
    settle(&mut rt);
    settle(&mut rt);
    assert!(log().contains("pr close 2 --delete-branch"), "{}", log());
    let _ = std::fs::remove_dir_all(&dir);
}
