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
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Approve => "Aprobar",
            Self::RequestChanges => "Pedir cambios",
            Self::Comment => "Comentar",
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
                status: if github { status(item) } else { String::new() },
            })
        })
        .collect())
}

fn status(item: &Value) -> String {
    let decision = match item["reviewDecision"].as_str() {
        Some("APPROVED") => "aprobado",
        Some("CHANGES_REQUESTED") => "con cambios pedidos",
        Some("REVIEW_REQUIRED") => "requiere revisión",
        _ => "sin revisión",
    };
    let checks: Vec<&str> = item["statusCheckRollup"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            c["conclusion"]
                .as_str()
                .or(c["state"].as_str())
                .unwrap_or("")
        })
        .collect();
    let checks = if checks.is_empty() {
        "sin checks"
    } else if checks
        .iter()
        .any(|c| matches!(*c, "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED"))
    {
        "checks FALLAN"
    } else if checks
        .iter()
        .all(|c| matches!(*c, "SUCCESS" | "SKIPPED" | "NEUTRAL"))
    {
        "checks en verde"
    } else {
        "checks pendientes"
    };
    format!("{decision} · {checks}")
}

pub(crate) fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Orden de shell para la acción; `None` si no se puede (falta comentario o no existe).
pub fn command(provider: Provider, action: Action, number: u64, body: &str) -> Option<String> {
    let body = body.trim();
    if action != Action::Approve && body.is_empty() {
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
        (Provider::GitLab, Action::RequestChanges) => None,
    }
}

/// Orden para ver los cambios como un bloque normal.
pub fn diff_command(provider: Provider, number: u64) -> String {
    match provider {
        Provider::GitHub => format!("gh pr diff {number}"),
        Provider::GitLab => format!("glab mr diff {number}"),
    }
}
