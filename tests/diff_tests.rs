//! Vista de cambios por archivo (🧪 Quinn).

use std::time::{Duration, Instant};

use rune::{Env, Runtime};
use terminal::diff::{self, Kind};
use terminal::tools::Panel;
use terminal::{State, view};

#[test]
fn a_diff_is_split_by_file_and_classified() {
    let raw = "diff --git a/a b.txt b/a b.txt\nindex 1..2 100644\n--- a/a b.txt\n+++ b/a b.txt\n\
               @@ -1,3 +1,3 @@\n igual\n-fuera\n+dentro\n--- una raya\n\
               diff --git a/n.rs b/n.rs\nnew file mode 100644\n--- /dev/null\n+++ b/n.rs\n@@ -0,0 +1 @@\n+x\n";
    let d = diff::parse("t".to_owned(), raw.to_owned());
    assert_eq!(d.files.len(), 2);
    let first = &d.files[0];
    assert_eq!(
        (first.path.as_str(), first.added, first.removed),
        ("a b.txt", 1, 2)
    );
    let kinds: Vec<Kind> = first.lines.iter().map(|l| l.0).collect();
    assert_eq!(
        kinds,
        [
            Kind::Note,
            Kind::Context,
            Kind::Removed,
            Kind::Added,
            Kind::Removed
        ]
    );
    assert_eq!(first.lines[1].1, "igual");
    assert_eq!((d.files[1].path.as_str(), d.files[1].added), ("n.rs", 1));
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..2 {
        let end = Instant::now() + Duration::from_secs(40);
        loop {
            rt.state.drain();
            if !rt.state.is_running() && !rt.state.cwd.is_empty() {
                break;
            }
            assert!(Instant::now() < end, "tiempo agotado");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    rt.update(|_, _| {});
    rt.frame(0.0);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("falta {key}: {}", rt.state.panel_note));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn local_changes_open_in_their_own_view() {
    let dir = std::env::temp_dir().join(format!("terminal-diff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("carpeta");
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
    // Una línea más larga que la rejilla del PTY no debe partirse.
    let long = "z".repeat(300);
    for command in [
        format!(
            "cd \"{win}\" && git init -q -b main . && git config user.name t && git config user.email t@t"
        ),
        "printf 'uno\\ndos\\n' > a.txt && git add -A && git commit -qm inicio".to_owned(),
        format!("printf 'uno\\n{long}\\n' > a.txt && echo nuevo > 'b c.txt'"),
    ] {
        rt.state.input.insert(&command);
        rt.state.submit();
        settle(&mut rt);
    }
    click(&mut rt, "panel-git");
    settle(&mut rt);
    assert_eq!(rt.state.panel, Panel::Git);
    let blocks = rt.state.blocks.len();
    click(&mut rt, "local-diff");
    settle(&mut rt);
    let d = rt.state.diff.as_ref().expect("vista de cambios");
    let paths: Vec<&str> = d.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.txt", "b c.txt"]);
    assert!(d.files[0].lines.contains(&(Kind::Added, long.clone())));
    assert!(
        d.files[0]
            .lines
            .contains(&(Kind::Removed, "dos".to_owned()))
    );
    assert_eq!(rt.state.blocks.len(), blocks, "no crea bloques");
    assert!(rt.find("file-0").is_some() && rt.find("file-1").is_some());
    click(&mut rt, "close-diff");
    assert!(rt.state.diff.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
