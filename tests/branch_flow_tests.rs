//! De una rama a `main` con los botones: git real con remoto local y `gh` falso.

use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use terminal::flow::{self, Repo, Step};
use terminal::{State, view};

#[test]
fn only_possible_steps_are_offered_and_branches_get_a_safe_name() {
    let mut repo = Repo {
        branch: "main".to_owned(),
        base: "main".to_owned(),
        changes: vec![" M a.rs".to_owned()],
        ahead: 0,
        behind: 0,
        unpushed: 0,
    };
    assert_eq!(flow::steps(&repo, false), [Step::Publish]);
    let line = flow::command(Step::Publish, &repo, false, "Añadir botón's $(x)").expect("orden");
    assert!(
        line.starts_with("git switch -c 'feature/anadir-boton-s-x' && git add -A"),
        "{line}"
    );
    assert!(line.contains(r"-m 'Añadir botón'\''s $(x)'"), "{line}");
    assert_eq!(flow::command(Step::Publish, &repo, false, "  "), None);

    repo.branch = "feature/x".to_owned();
    repo.changes.clear();
    repo.ahead = 1;
    assert_eq!(
        flow::steps(&repo, false),
        [Step::OpenRequest, Step::UpdateBase]
    );
    assert_eq!(flow::steps(&repo, true), [Step::UpdateBase]);
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..3 {
        let end = Instant::now() + Duration::from_secs(40);
        loop {
            rt.state.drain();
            if !rt.state.is_running() && !rt.state.cwd.is_empty() {
                break;
            }
            assert!(
                Instant::now() < end,
                "tiempo agotado: {:?}",
                rt.state.blocks
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    rt.update(|_, _| {});
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("falta {key}: {:?} {}", rt.state.repo, rt.state.panel_note));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn run(rt: &mut Runtime<State>, command: &str) {
    rt.state.input.clear();
    rt.state.input.insert(command);
    rt.state.submit();
    settle(rt);
    assert!(
        rt.state.blocks.last().is_some_and(|b| b.ok),
        "{:?}",
        rt.state.blocks.last()
    );
}

#[test]
fn buttons_commit_push_open_the_request_and_update_main() {
    let dir = std::env::temp_dir().join(format!("terminal-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).expect("carpeta");
    std::fs::write(
        dir.join("bin/gh"),
        "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/log\"\n\
         case \"$1 $2\" in 'api user') echo yo ;; 'pr list') echo '[]' ;; esac\n",
    )
    .expect("gh falso");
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
    run(
        &mut rt,
        &format!(
            "cd \"{win}\" && chmod +x bin/gh && export PATH=\"$(cygpath -u \"{win}/bin\"):$PATH\""
        ),
    );
    run(
        &mut rt,
        "git init -q --bare -b main origin.git && git clone -q origin.git work 2>/dev/null && cd work",
    );
    run(
        &mut rt,
        "git config user.name t && git config user.email t@t && git switch -q -c main 2>/dev/null; echo uno > a.txt && git add -A && git commit -qm inicio && git push -q -u origin main && git remote set-head origin main",
    );
    run(&mut rt, "echo dos > b.txt");

    click(&mut rt, "panel-git");
    settle(&mut rt);
    click(&mut rt, "step-publish");
    // El mensaje se escribe abajo y se entrega con Enter; después se confirma.
    click(&mut rt, "cmd");
    rt.key(KeyEvent {
        key: Key::Text("agregar b".to_owned()),
        mods: Mods::default(),
    });
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert!(rt.state.confirm.is_some(), "{}", rt.state.panel_note);
    click(&mut rt, "confirm");
    settle(&mut rt);
    let repo = rt.state.repo.clone().expect("repo");
    assert_eq!(repo.branch, "feature/agregar-b");
    assert!(
        repo.changes.is_empty() && repo.unpushed == 0 && repo.ahead == 1,
        "{repo:?}"
    );

    click(&mut rt, "step-open");
    click(&mut rt, "confirm");
    settle(&mut rt);
    let log = std::fs::read_to_string(dir.join("bin/log")).unwrap_or_default();
    assert!(log.contains("pr create --base main --fill"), "{log}");

    click(&mut rt, "step-update");
    click(&mut rt, "confirm");
    settle(&mut rt);
    assert_eq!(rt.state.repo.as_ref().expect("repo").branch, "main");
    let _ = std::fs::remove_dir_all(&dir);
}
