//! Panel derecho: plan de Terraform y revisiones de Git (🎨 Maya).

use rune::tok::{self, type_};
use rune::{El, ScrollSpec, col, el, row, text};

use crate::State;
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
    let mut actions = row()
        .gap(6.0)
        .child(
            button(format!("diff-{n}"), "Cambios", p.text, p)
                .on_press(move |s: &mut State| s.show_diff(n)),
        )
        .child(
            button(format!("approve-{n}"), "Aprobar", p.ok, p)
                .on_press(move |s: &mut State| s.ask(Action::Approve, n)),
        );
    if provider == Provider::GitHub {
        actions = actions.child(
            button(format!("changes-{n}"), "Pedir cambios", p.warn, p)
                .on_press(move |s: &mut State| s.ask(Action::RequestChanges, n)),
        );
    }
    actions = actions.child(
        button(format!("comment-{n}"), "Comentar", p.muted, p)
            .on_press(move |s: &mut State| s.ask(Action::Comment, n)),
    );
    card(p)
        .child(line(&format!("#{n}  {}", r.title), NAME, p.text))
        .child(line(
            &format!("{} · {}{draft}", r.author, r.branch),
            MONO,
            p.muted,
        ))
        .child(line(&r.status, MONO, p.faint))
        .child(actions)
}

fn confirmation(confirm: &Confirm, p: Palette) -> El {
    let mut body = card(p)
        .border(1.0, p.warn)
        .child(line("CONFIRMAR", NAME, p.warn));
    let yes = match confirm {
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
            if *action != Action::Approve {
                body = body.child(line(comment, MONO, p.muted));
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

fn entry(key: String, name: &str, color: rune::Color) -> El {
    row()
        .key(key)
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .w_full()
        .h(24.0)
        .padding(8.0)
        .radius(5.0)
        .items_center()
        .child(text(name).font(MONO).color(color))
}

fn files(s: &State, p: Palette) -> El {
    let mut list = col()
        .w_full()
        .gap(1.0)
        .child(line(&s.cwd, NAME, p.muted))
        .child(
            entry("dir-up".to_owned(), "↑ subir (..)", p.accent)
                .on_press(|s: &mut State| s.list_files(Some(".."))),
        );
    for (i, name) in s.files.iter().take(MAX_ENTRIES).enumerate() {
        let color = if name.ends_with('/') {
            p.accent
        } else {
            p.text
        };
        list = list.child(
            entry(format!("entry-{i}"), name, color).on_press(move |s: &mut State| s.open_entry(i)),
        );
    }
    if s.files.len() > MAX_ENTRIES {
        let rest = s.files.len() - MAX_ENTRIES;
        list = list.child(line(&format!("… y {rest} más"), MONO, p.faint));
    }
    list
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
    if let Some(confirm) = &s.confirm {
        body = body.child(confirmation(confirm, p));
    }
    if !s.panel_note.is_empty() {
        body = body.child(line(&s.panel_note, MONO, p.warn));
    }
    body = if s.panel == Panel::Files {
        body.child(files(s, p))
    } else if terraform_on {
        body.child(terraform(s.plan.as_ref(), p))
    } else {
        let mut list = col().w_full().gap(10.0).child(
            button("reload".to_owned(), "Actualizar", p.accent, p)
                .on_press(|s: &mut State| s.refresh_reviews()),
        );
        for r in &s.reviews {
            list = list.child(review_card(r, s.provider, p));
        }
        body.child(list)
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
                .key("panel-scroll")
                .w_full()
                .flex_basis_frac(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(body),
        )
}
