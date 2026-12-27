//! Autocompletado con Tab (🧪 Quinn).

use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use terminal::complete;
use terminal::{State, view};

#[test]
fn completion_is_applied_to_the_last_word() {
    let one = |m: &[&str]| m.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        complete::apply("cat no", &one(&["notas.txt"])).0,
        "cat notas.txt "
    );
    assert_eq!(complete::apply("cd sr", &one(&["src/"])).0, "cd src/");
    assert_eq!(
        complete::apply("cat mi", &one(&["mi archivo.txt"])).0,
        r"cat mi\ archivo.txt "
    );
    let (line, note) = complete::apply("cat re", &one(&["reporte-a", "reporte-b"]));
    assert_eq!(line, "cat reporte-");
    assert!(note.contains("reporte-a") && note.contains("reporte-b"));
    assert_eq!(complete::apply("cat zz", &[]).0, "cat zz");
}

#[test]
fn completion_asks_for_commands_or_files_and_quotes_the_word() {
    assert!(complete::command("gi").is_some_and(|c| c.starts_with("compgen -c -- 'gi'")));
    assert!(complete::command("cat $(rm)").is_some_and(|c| c.contains("compgen -f -- '$(rm)'")));
    assert_eq!(complete::command(""), None);
}

fn wait(rt: &mut Runtime<State>, done: fn(&State) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(&rt.state) {
        assert!(
            Instant::now() < end,
            "tiempo agotado: {:?}",
            rt.state.input.text
        );
        std::thread::sleep(Duration::from_millis(20));
        rt.state.drain();
    }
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
fn tab_completes_a_file_and_keeps_the_keyboard_in_the_input() {
    let dir = std::env::temp_dir().join(format!("terminal-tab-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("carpeta");
    std::fs::write(dir.join("informe-final.txt"), "x").expect("archivo");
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
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    let cd = format!("cd \"{}\"", dir.to_string_lossy().replace('\\', "/"));
    press(&mut rt, Key::Text(cd));
    press(&mut rt, Key::Enter);
    wait(&mut rt, |s| !s.is_running());

    press(&mut rt, Key::Text("cat inf".to_owned()));
    press(&mut rt, Key::Tab);
    wait(&mut rt, |s| !s.is_running());
    assert_eq!(rt.state.input.text, "cat informe-final.txt ");
    assert_eq!(rt.state.blocks.len(), 1, "completar no crea bloques");
    // El teclado sigue en la entrada.
    press(&mut rt, Key::Text("z".to_owned()));
    assert_eq!(rt.state.input.text, "cat informe-final.txt z");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn matches_can_be_chosen_with_keys_or_mouse() {
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut state = State::live();
    state.input.insert("vim rep");
    state.open_menu(vec!["reporte-b.txt".to_owned(), "reporte-a.txt".to_owned()]);
    let mut rt = Runtime::new(state, view, (1120.0, 700.0), env);
    rt.frame(0.0);
    let (x, y) = rt.find("cmd").expect("campo de entrada");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    press(&mut rt, Key::Tab);
    assert_eq!(rt.state.input.text, "vim reporte-a.txt");
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.input.text, "vim reporte-b.txt");
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.input.text, "vim reporte-a.txt");
    press(&mut rt, Key::Enter);
    assert_eq!(
        rt.state.input.text, "vim reporte-a.txt ",
        "elige, no ejecuta"
    );
    assert!(rt.state.menu.is_none() && rt.state.blocks.is_empty());

    // Esc deshace; un clic elige.
    rt.state.input.clear();
    rt.state.input.insert("vim rep");
    let both = vec!["reporte-a.txt".to_owned(), "reporte-b.txt".to_owned()];
    rt.state.open_menu(both.clone());
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.input.text, "vim rep");
    assert!(rt.state.menu.is_none());
    rt.update(|s, _| s.open_menu(both.clone()));
    rt.frame(0.0);
    let (x, y) = rt.find("option-1").expect("opción en pantalla");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.input.text, "vim reporte-b.txt ");
}
