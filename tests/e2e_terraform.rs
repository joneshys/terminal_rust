//! Terraform real en Git Bash, solo con `terraform_data` (local, sin nube).
//! Ejecutar con: cargo test --test e2e_terraform -- --ignored

use std::time::{Duration, Instant};

use terminal::State;
use terminal::tools::Panel;

fn settle(s: &mut State) {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        s.drain();
        if !s.is_running() && !s.cwd.is_empty() {
            return;
        }
        assert!(Instant::now() < end, "tiempo agotado: {:?}", s.blocks);
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn run(s: &mut State, command: &str) {
    s.input.clear();
    s.input.insert(command);
    s.submit();
    settle(s);
}

fn config(value: &str) -> String {
    format!(
        "resource \"terraform_data\" \"web\" {{\n  input = sensitive(\"clave-{value}\")\n  \
         triggers_replace = \"{value}\"\n}}\n"
    )
}

#[test]
#[ignore = "necesita terraform instalado"]
fn real_plan_reaches_the_panel_and_apply_waits() {
    let dir = std::env::temp_dir().join(format!("terminal-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("carpeta");
    std::fs::write(dir.join("main.tf"), config("uno")).expect("config");

    let mut s = State::live();
    s.start_shell(|| {});
    settle(&mut s);
    run(
        &mut s,
        &format!("cd \"{}\"", dir.to_string_lossy().replace('\\', "/")),
    );
    run(&mut s, "terraform init -no-color");
    run(&mut s, "terraform plan -no-color");
    let plan = s.plan.as_ref().expect("plan en el panel");
    assert_eq!((plan.add, plan.replace), (1, 0), "{plan:?}");
    assert_eq!(s.panel, Panel::Terraform);

    // Sin -target: queda pendiente hasta confirmar.
    let blocks = s.blocks.len();
    run(&mut s, "terraform apply -auto-approve -no-color");
    assert!(s.confirm.is_some());
    assert_eq!(s.blocks.len(), blocks);
    s.accept();
    settle(&mut s);
    assert!(
        s.blocks.last().is_some_and(|b| b.ok),
        "{:?}",
        s.blocks.last()
    );

    std::fs::write(dir.join("main.tf"), config("dos")).expect("config");
    run(&mut s, "terraform plan -no-color");
    let plan = s.plan.as_ref().expect("segundo plan");
    assert_eq!(plan.replace, 1, "{plan:?}");
    assert!(plan.risks.iter().any(|r| r.contains("terraform_data.web")));
    assert!(!format!("{plan:?}").contains("clave-"), "{plan:?}");

    let left = std::fs::read_dir(std::env::temp_dir())
        .expect("temp")
        .filter_map(Result::ok)
        .filter(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            name.starts_with(&format!("terminal-{}-", std::process::id()))
        })
        .count();
    assert_eq!(left, 0, "quedaron archivos del plan");
    let _ = std::fs::remove_dir_all(&dir);
}
