//! Sección de carpetas del panel derecho (🧪 Quinn).

use std::time::{Duration, Instant};

use rune::{Env, Runtime};
use terminal::tools::Panel;
use terminal::{State, view};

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

#[test]
fn folders_can_be_browsed_by_clicking() {
    let dir = std::env::temp_dir().join(format!("terminal-dirs-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("mi carpeta 'x'")).expect("carpeta");
    std::fs::write(dir.join("nota uno.txt"), "x").expect("archivo");
    let env = Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut state = State::live();
    state.start_shell(|| {});
    let mut rt = Runtime::new(state, view, (1120.0, 700.0), env);
    rt.frame(0.0);
    settle(&mut rt);
    let cd = format!("cd \"{}\"", dir.to_string_lossy().replace('\\', "/"));
    rt.state.input.insert(&cd);
    rt.state.submit();
    settle(&mut rt);

    click(&mut rt, "panel-files");
    settle(&mut rt);
    assert_eq!(rt.state.panel, Panel::Files);
    assert_eq!(rt.state.files, ["mi carpeta 'x'/", "nota uno.txt"]);

    let blocks = rt.state.blocks.len();
    click(&mut rt, "entry-0");
    settle(&mut rt);
    assert!(rt.state.cwd.ends_with("mi carpeta 'x'"), "{}", rt.state.cwd);
    assert!(rt.state.files.is_empty());
    assert_eq!(rt.state.blocks.len(), blocks, "navegar no crea bloques");

    click(&mut rt, "dir-up");
    settle(&mut rt);
    assert_eq!(rt.state.files.len(), 2);
    // Un archivo se escribe en la entrada, sin ejecutarse.
    rt.state.input.insert("vim");
    click(&mut rt, "entry-1");
    assert_eq!(rt.state.input.text, "vim 'nota uno.txt' ");

    // Lo creado por un comando aparece solo.
    rt.state.input.clear();
    rt.state.input.insert("mkdir nueva");
    rt.state.submit();
    settle(&mut rt);
    settle(&mut rt);
    assert!(
        rt.state.files.contains(&"nueva/".to_owned()),
        "{:?}",
        rt.state.files
    );
    let _ = std::fs::remove_dir_all(&dir);
}
