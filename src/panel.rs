//! Panel derecho: plan de Terraform y revisiones de Git (🎨 Maya).

use rune::tok::{self, type_};
use rune::{El, ScrollSpec, col, el, row, text};

use crate::State;
use crate::flow::{self, Repo, Step};
use crate::plan::{Kind, Plan, Resource};
use crate::review::{Action, Provider, Review};
use crate::theme::Palette;
use crate::tools::{Confirm, Panel};

pub const WIDTH: f32 = 440.0;
const MONO: tok::TextStyle = tok::TextStyle::new(11.5, 420.0).mono();
const NAME: tok::TextStyle = tok::TextStyle::new(12.0, 650.0).mono();
/// Recursos dibujados como máximo; el resto se cuenta.
const MAX_RESOURCES: usize = 100;

pub(crate) fn button(key: String, label: &str, color: rune::Color, p: Palette) -> El {
    el().key(key)
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .h(26.0)
        .padding(8.0)
        .radius(6.0)
        .items_center()
        .fill(p.surface_hi)
        .child(text(label).font(type_::LABEL).color(color))
}

fn line(content: &str, style: tok::TextStyle, color: rune::Color) -> El {
    text(content).font(style).color(color).wrap().w_full()
}

fn card(p: Palette) -> El {
    col()
        .w_full()
        .gap(5.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.surface)
}

fn count(n: usize, label: &str, color: rune::Color, p: Palette) -> El {
    el().h(24.0)
        .padding(8.0)
        .radius(6.0)
        .items_center()
        .fill(p.surface)
        .child(text(format!("{n} {label}")).font(NAME).color(color))
}

fn resource(r: &Resource, p: Palette) -> El {
    let (mark, color) = match r.kind {
        Kind::Create => ("+ crear", p.ok),
        Kind::Update => ("~ cambiar", p.warn),
        Kind::Delete => ("- destruir", p.danger),
        Kind::Replace => ("-/+ reemplazar", p.danger),
    };
    let mut body = card(p)
        .child(line(mark, NAME, color))
        .child(line(&r.address, NAME, p.text));
    for attr in &r.attrs {
        body = body.child(line(attr, MONO, p.muted));
    }
    body
}

fn terraform(plan: Option<&Plan>, p: Palette) -> El {
    let mut body = col().w_full().gap(10.0);
    let Some(plan) = plan else {
        return body.child(line(
            "Ejecuta `terraform plan` y aquí verás el resumen.",
            MONO,
            p.faint,
        ));
    };
    body = body.child(
        row()
            .gap(6.0)
            .child(count(plan.add, "crear", p.ok, p))
            .child(count(plan.change, "cambiar", p.warn, p))
            .child(count(plan.destroy, "destruir", p.danger, p))
            .child(count(plan.replace, "reempl.", p.danger, p)),
    );
    if !plan.risks.is_empty() {
        let mut risks = card(p)
            .border(1.0, p.danger)
            .child(line("RIESGOS", NAME, p.danger));
        for risk in &plan.risks {
            risks = risks.child(line(risk, MONO, p.text));
        }
        body = body.child(risks);
    }
    if plan.resources.is_empty() {
        body = body.child(line("Sin cambios.", MONO, p.ok));
    }
    for r in plan.resources.iter().take(MAX_RESOURCES) {
        body = body.child(resource(r, p));
    }
    if plan.resources.len() > MAX_RESOURCES {
        let rest = plan.resources.len() - MAX_RESOURCES;
        body = body.child(line(&format!("… y {rest} recursos más"), MONO, p.faint));
    }
    body
}

fn review_card(r: &Review, provider: Provider, p: Palette) -> El {
    let n = r.number;
    let draft = if r.draft { " · borrador" } else { "" };
    let mut actions = row().gap(6.0).child(
        button(format!("diff-{n}"), "Cambios", p.text, p)
            .on_press(move |s: &mut State| s.show_diff(n)),
    );
    if !r.own {
        actions = actions.child(
            button(format!("approve-{n}"), "Aprobar", p.ok, p)
                .on_press(move |s: &mut State| s.ask(Action::Approve, n)),
        );
    }
    if provider == Provider::GitHub && !r.own {
        actions = actions.child(
            button(format!("changes-{n}"), "Pedir cambios", p.warn, p)
                .on_press(move |s: &mut State| s.ask(Action::RequestChanges, n)),
        );
    }
    actions = actions.child(
        button(format!("comment-{n}"), "Comentar", p.muted, p)
            .on_press(move |s: &mut State| s.ask(Action::Comment, n)),
    );
    // Fila aparte: fusionar no debe quedar junto a las demás acciones.
    let merge = r.mergeable.then(|| {
        row().child(
            button(format!("merge-{n}"), "Fusionar", p.accent, p)
                .on_press(move |s: &mut State| s.ask(Action::Merge, n)),
        )
    });
    let delete = if provider == Provider::GitHub {
        "Cerrar y borrar rama"
    } else {
        "Eliminar"
    };
    let closing = row()
        .gap(6.0)
        .child(
            button(format!("close-{n}"), "Cerrar", p.muted, p)
                .on_press(move |s: &mut State| s.ask(Action::Close, n)),
        )
        .child(
            button(format!("delete-{n}"), delete, p.danger, p)
                .on_press(move |s: &mut State| s.ask(Action::Delete, n)),
        );
    let mut body = card(p)
        .child(line(&format!("#{n}  {}", r.title), NAME, p.text))
        .child(line(
            &format!("{} · {}{draft}", r.author, r.branch),
            MONO,
            p.muted,
        ))
        .child(line(&r.status, MONO, p.faint));
    if r.own {
        body = body.child(line("Es tuyo: solo puedes comentar.", MONO, p.warn));
    }
    body = body.child(actions);
    if let Some(merge) = merge {
        body = body.child(merge);
    }
    body.child(closing)
}

/// Archivos que se enumeran antes de subir.
const MAX_CHANGES: usize = 12;

/// Rama actual y el siguiente paso posible hacia la principal.
fn my_branch(s: &State, repo: &Repo, p: Palette) -> El {
    let open = s.reviews.iter().any(|r| r.branch == repo.branch);
    let mut body = card(p)
        .child(line("MI RAMA", NAME, p.accent))
        .child(line(
            &format!("{} → {}", repo.branch, repo.base),
            NAME,
            p.text,
        ))
        .child(line(
            &format!(
                "{} archivos sin commit · {} sin subir · {} por delante · {} por detrás",
                repo.changes.len(),
                repo.unpushed,
                repo.ahead,
                repo.behind
            ),
            MONO,
            p.muted,
        ));
    let steps = flow::steps(repo, open);
    if steps.is_empty() {
        body = body.child(line("Todo al día.", MONO, p.ok));
    }
    let mut buttons = col().gap(6.0);
    if !repo.changes.is_empty() {
        buttons = buttons.child(
            row().child(
                button("local-diff".to_owned(), "Ver cambios", p.text, p)
                    .on_press(|s: &mut State| s.show_local_diff()),
            ),
        );
    }
    for step in steps {
        buttons = buttons.child(
            row().child(
                button(step.key().to_owned(), step.label(), p.accent, p)
                    .on_press(move |s: &mut State| s.ask_step(step)),
            ),
        );
    }
    body.child(buttons)
}

fn confirmation(confirm: &Confirm, p: Palette) -> El {
    let mut body = card(p)
        .border(1.0, p.warn)
        .child(line("CONFIRMAR", NAME, p.warn));
    let yes = match confirm {
        Confirm::Step { step, message } => {
            body = body.child(line(step.label(), NAME, p.text));
            if *step == Step::Publish {
                body = body.child(line(message, MONO, p.muted));
            }
            format!("Confirmar: {}", step.label())
        }
        Confirm::Apply { command, reasons } => {
            body = body.child(line(command, NAME, p.text));
            for reason in reasons {
                body = body.child(line(reason, MONO, p.muted));
            }
            "Aplicar de todos modos".to_owned()
        }
        Confirm::Review {
            action,
            number,
            body: comment,
        } => {
            body = body.child(line(&format!("{} #{number}", action.label()), NAME, p.text));
            match action {
                Action::Approve | Action::Close => {}
                Action::Delete => {
                    body = body.child(line(
                        "No se puede deshacer desde aquí: borra la rama (local y remota) o el MR.",
                        MONO,
                        p.danger,
                    ));
                }
                Action::Merge => {
                    let short: String = comment.chars().take(8).collect();
                    body = body.child(line(
                        &format!("commit {short} → se une a la rama base"),
                        MONO,
                        p.muted,
                    ));
                }
                Action::RequestChanges | Action::Comment => {
                    body = body.child(line(comment, MONO, p.muted));
                }
            }
            format!("Confirmar: {}", action.label())
        }
    };
    body.child(
        row()
            .gap(8.0)
            .child(
                button("confirm".to_owned(), &yes, p.danger, p)
                    .on_press(|s: &mut State| s.accept()),
            )
            .child(
                button("cancel".to_owned(), "Cancelar", p.text, p)
                    .on_press(|s: &mut State| s.cancel()),
            ),
    )
}

/// Entradas dibujadas como máximo.
const MAX_ENTRIES: usize = 500;

/// Icono dibujado: no depende de que la fuente tenga símbolos.
fn icon(folder: bool, p: Palette) -> El {
    if folder {
        col()
            .w(16.0)
            .child(el().w(7.0).h(3.0).radius(1.0).fill(p.warn))
            .child(el().w(16.0).h(10.0).radius(2.0).fill(p.warn))
    } else {
        col().w(16.0).items_center().child(
            el().w(11.0)
                .h(14.0)
                .radius(2.0)
                .border(1.0, p.faint)
                .fill(p.surface),
        )
    }
}

fn entry(key: String, name: &str, folder: bool, p: Palette) -> El {
    let label = name.trim_end_matches('/').to_owned();
    row()
        .key(key)
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .w_full()
        .h(28.0)
        .gap(10.0)
        .padding(8.0)
        .radius(6.0)
        .items_center()
        .hover(p.surface_hi)
        .child(icon(folder, p))
        .child(
            text(label)
                .font(MONO)
                .color(if folder { p.text } else { p.muted }),
        )
}

fn files(s: &State, p: Palette) -> El {
    let mut path = col().w_full().gap(2.0);
    let crumbs = flow::crumbs(&s.cwd);
    let last = crumbs.len() - 1;
    // Cada nivel sangrado bajo el anterior: se ve dónde estás.
    for (i, (name, full)) in crumbs.into_iter().enumerate() {
        let here = i == last;
        let depth = f32::from(u8::try_from(i.min(8)).unwrap_or(8));
        path = path.child(
            row()
                .key(format!("crumb-{i}"))
                .role("button")
                .label(full.clone())
                .focusable(true)
                .w_full()
                .h(22.0)
                .items_center()
                .gap(8.0)
                .radius(5.0)
                .hover(p.surface_hi)
                .child(el().w(depth * 12.0))
                .child(icon(true, p))
                .child(
                    text(name)
                        .font(if here { NAME } else { MONO })
                        .color(if here { p.accent } else { p.muted }),
                )
                .on_press(move |s: &mut State| s.list_files(Some(&full))),
        );
    }
    let folders = s.files.iter().filter(|f| f.ends_with('/')).count();
    let summary = format!("{folders} carpetas · {} archivos", s.files.len() - folders);
    let mut list = col().w_full().gap(1.0);
    if last > 0 {
        list = list.child(
            entry("dir-up".to_owned(), ".. (subir)", true, p)
                .on_press(|s: &mut State| s.list_files(Some(".."))),
        );
    }
    for (i, name) in s.files.iter().take(MAX_ENTRIES).enumerate() {
        list = list.child(
            entry(format!("entry-{i}"), name, name.ends_with('/'), p)
                .on_press(move |s: &mut State| s.open_entry(i)),
        );
    }
    if s.files.len() > MAX_ENTRIES {
        let rest = s.files.len() - MAX_ENTRIES;
        list = list.child(line(&format!("… y {rest} más"), MONO, p.faint));
    }
    col()
        .w_full()
        .gap(10.0)
        .child(card(p).child(line("RUTA", NAME, p.faint)).child(path))
        .child(line(&summary, MONO, p.faint))
        .child(list)
}

pub(crate) fn side(s: &State, p: Palette) -> El {
    let terraform_on = s.panel == Panel::Terraform;
    let title = if s.panel == Panel::Files {
        "Carpetas"
    } else if terraform_on {
        "Plan de Terraform"
    } else if s.provider == Provider::GitLab {
        "Merge requests (GitLab)"
    } else {
        "Pull requests (GitHub)"
    };
    let mut body = col().w_full().gap(10.0);
    if !s.panel_note.is_empty() {
        body = body.child(line(&s.panel_note, MONO, p.warn)).child(
            row().child(
                button("copy-note".to_owned(), "Copiar mensaje", p.muted, p)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| tx.copy(s.panel_note.clone())),
            ),
        );
    }
    let body = if s.panel == Panel::Files {
        body.child(files(s, p))
    } else if terraform_on {
        body.child(terraform(s.plan.as_ref(), p))
    } else {
        let mut list = col().w_full().gap(10.0);
        // Lo que se va a subir se muestra siempre antes: el repositorio puede ser público.
        if let Some(repo) = &s.repo {
            list = list.child(my_branch(s, repo, p));
            if !repo.changes.is_empty() {
                let mut files = card(p).child(line("Se incluirán:", NAME, p.warn));
                for change in repo.changes.iter().take(MAX_CHANGES) {
                    files = files.child(line(change, MONO, p.text));
                }
                if repo.changes.len() > MAX_CHANGES {
                    let rest = repo.changes.len() - MAX_CHANGES;
                    files = files.child(line(&format!("… y {rest} más"), MONO, p.faint));
                }
                list = list.child(files);
            }
        }
        list = list.child(
            button("reload".to_owned(), "Actualizar", p.accent, p)
                .on_press(|s: &mut State| s.refresh_reviews()),
        );
        for r in &s.reviews {
            list = list.child(review_card(r, s.provider, p));
        }
        body.child(list)
    };

    // La confirmación sustituye a la lista: así siempre está a la vista y nada la tapa.
    // Cambiar de clave vuelve el desplazamiento arriba, donde están los avisos.
    let (scroll, body) = if let Some(confirm) = &s.confirm {
        ("panel-confirm", confirmation(confirm, p))
    } else if s.panel_note.is_empty() {
        ("panel-scroll", body)
    } else {
        ("panel-notice", body)
    };

    col()
        .key("panel")
        .w(WIDTH)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(12.0)
        .fill(p.sidebar)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.border)
        .child(line(title, type_::TITLE, p.text))
        .child(
            col()
                .key(scroll)
                .w_full()
                .flex_basis_frac(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(body),
        )
}
