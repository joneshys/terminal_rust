//! PR de GitHub (`gh`) y MR de GitLab (`glab`): lectura y órdenes.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    GitHub,
    GitLab,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Approve,
    RequestChanges,
    Comment,
    Merge,
    Close,
    /// GitHub no borra PR: cierra y borra la rama. GitLab sí borra el MR.
    Delete,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Approve => "Aprobar",
            Self::RequestChanges => "Pedir cambios",
            Self::Comment => "Comentar",
            Self::Merge => "Fusionar",
            Self::Close => "Cerrar",
            Self::Delete => "Eliminar",
        }
    }
}

#[derive(Debug)]
pub struct Review {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub branch: String,
    pub draft: bool,
    /// Lo abrió la cuenta con sesión: GitHub no deja aprobarlo.
    pub own: bool,
    /// Commit que se listó; la fusión solo vale para ese.
    pub head: String,
    /// Aprobado, con checks en verde y sin cambios pedidos ni borrador.
    pub mergeable: bool,
    /// Estado de aprobación y de checks, si el proveedor lo da.
    pub status: String,
}

/// Lee la lista JSON de `gh pr list` o `glab mr list`.
pub fn parse(provider: Provider, json: &str) -> Result<Vec<Review>, String> {
    let root: Value = serde_json::from_str(json.trim()).map_err(|_| {
        json.lines()
            .filter(|l| !l.trim().is_empty())
            .take(4)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let items = root.as_array().ok_or("respuesta inesperada")?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    Ok(items
        .iter()
        .filter_map(|item| {
            let github = provider == Provider::GitHub;
            Some(Review {
                number: item[if github { "number" } else { "iid" }].as_u64()?,
                title: text(&item["title"]),
                author: text(&item["author"][if github { "login" } else { "username" }]),
                branch: text(
                    &item[if github {
                        "headRefName"
                    } else {
                        "source_branch"
                    }],
                ),
                draft: item[if github { "isDraft" } else { "draft" }]
                    .as_bool()
                    .unwrap_or(false),
                own: false,
                head: text(&item["headRefOid"]),
                mergeable: github && mergeable(item),
                status: if github { status(item) } else { String::new() },
            })
        })
        .collect())
}

/// Marca los PR de `login` (vacío si no se pudo averiguar).
pub fn mark_own(reviews: &mut [Review], login: &str) {
    let login = login.trim();
    for r in reviews {
        r.own = !login.is_empty() && r.author.eq_ignore_ascii_case(login);
    }
}

/// `main` puede no exigir revisiones: entonces `reviewDecision` llega vacío y hay que
/// mirar las revisiones una a una.
fn decision(item: &Value) -> &str {
    if let Some(decision) = item["reviewDecision"].as_str().filter(|d| !d.is_empty()) {
        return decision;
    }
    let has = |state: &str| {
        item["latestReviews"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["state"] == state)
    };
    if has("CHANGES_REQUESTED") {
        "CHANGES_REQUESTED"
    } else if has("APPROVED") {
        "APPROVED"
    } else {
        ""
    }
}

fn checks(item: &Value) -> &'static str {
    let all: Vec<&str> = item["statusCheckRollup"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            c["conclusion"]
                .as_str()
                .filter(|v| !v.is_empty())
                .or(c["state"].as_str())
                .unwrap_or("")
        })
        .collect();
    if all.is_empty() {
        "sin checks"
    } else if all
        .iter()
        .any(|c| matches!(*c, "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED"))
    {
        "checks FALLAN"
    } else if all
        .iter()
        .all(|c| matches!(*c, "SUCCESS" | "SKIPPED" | "NEUTRAL"))
    {
        "checks en verde"
    } else {
        "checks pendientes"
    }
}

fn mergeable(item: &Value) -> bool {
    decision(item) == "APPROVED"
        && checks(item) == "checks en verde"
        && item["isDraft"] != Value::Bool(true)
}

fn status(item: &Value) -> String {
    let decision = match decision(item) {
        "APPROVED" => "aprobado",
        "CHANGES_REQUESTED" => "con cambios pedidos",
        "REVIEW_REQUIRED" => "requiere revisión",
        _ => "sin revisión",
    };
    format!("{decision} · {}", checks(item))
}

pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Orden de shell para la acción; `None` si no se puede (falta comentario o no existe).
pub fn command(provider: Provider, action: Action, number: u64, body: &str) -> Option<String> {
    let body = body.trim();
    let needs_body = !matches!(action, Action::Approve | Action::Close | Action::Delete);
    if needs_body && body.is_empty() {
        return None;
    }
    match (provider, action) {
        (Provider::GitHub, Action::Approve) => Some(format!("gh pr review {number} --approve")),
        (Provider::GitHub, Action::RequestChanges) => Some(format!(
            "gh pr review {number} --request-changes --body {}",
            quote(body)
        )),
        (Provider::GitHub, Action::Comment) => Some(format!(
            "gh pr review {number} --comment --body {}",
            quote(body)
        )),
        (Provider::GitLab, Action::Approve) => Some(format!("glab mr approve {number}")),
        (Provider::GitLab, Action::Comment) => {
            Some(format!("glab mr note {number} -m {}", quote(body)))
        }
        (Provider::GitHub, Action::Merge) => Some(format!(
            "gh pr merge {number} --merge --match-head-commit {}",
            quote(body)
        )),
        (Provider::GitHub, Action::Close) => Some(format!("gh pr close {number}")),
        (Provider::GitHub, Action::Delete) => Some(format!("gh pr close {number} --delete-branch")),
        (Provider::GitLab, Action::Close) => Some(format!("glab mr close {number}")),
        (Provider::GitLab, Action::Delete) => Some(format!("glab mr delete {number}")),
        // GitLab no da aquí el estado del pipeline: no se ofrece.
        (Provider::GitLab, Action::RequestChanges | Action::Merge) => None,
    }
}

/// Orden para ver los cambios como un bloque normal.
pub fn diff_command(provider: Provider, number: u64) -> String {
    match provider {
        Provider::GitHub => format!("gh pr diff {number} --color never"),
        Provider::GitLab => format!("glab mr diff {number} --color never"),
    }
}
