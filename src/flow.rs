//! De una rama a la principal: subir cambios, abrir el PR/MR y actualizar.

use crate::review::{Provider, quote};

/// Estado del repositorio de la carpeta actual.
#[derive(Clone, Debug, Default)]
pub struct Repo {
    pub branch: String,
    /// Rama principal del remoto.
    pub base: String,
    /// Líneas de `git status --porcelain`.
    pub changes: Vec<String>,
    /// Commits que la rama tiene de más y de menos respecto a `origin/<base>`.
    pub ahead: usize,
    pub behind: usize,
    /// Commits sin subir.
    pub unpushed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Publish,
    OpenRequest,
    UpdateBase,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Self::Publish => "Subir cambios",
            Self::OpenRequest => "Abrir PR/MR",
            Self::UpdateBase => "Actualizar la principal",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Publish => "step-publish",
            Self::OpenRequest => "step-open",
            Self::UpdateBase => "step-update",
        }
    }
}

/// Pasos que tienen sentido ahora; `open` indica que la rama ya tiene un PR/MR abierto.
pub fn steps(repo: &Repo, open: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    let clean = repo.changes.is_empty();
    let on_base = repo.branch == repo.base;
    if !clean || repo.unpushed > 0 {
        steps.push(Step::Publish);
    }
    if clean && !on_base {
        if repo.unpushed == 0 && repo.ahead > 0 && !open {
            steps.push(Step::OpenRequest);
        }
        steps.push(Step::UpdateBase);
    } else if clean && repo.behind > 0 {
        steps.push(Step::UpdateBase);
    }
    steps
}

/// Partes de la ruta, cada una con la carpeta a la que lleva.
pub fn crumbs(path: &str) -> Vec<(String, String)> {
    let mut crumbs = vec![("/".to_owned(), "/".to_owned())];
    let mut full = String::new();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        full.push('/');
        full.push_str(part);
        crumbs.push((part.to_owned(), full.clone()));
    }
    crumbs
}

/// Nombre de rama a partir del mensaje: `feature/<palabras>`.
pub fn branch_name(message: &str) -> String {
    let mut slug = String::new();
    for c in message.to_lowercase().chars() {
        let c = match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        };
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    format!("feature/{}", if slug.is_empty() { "cambios" } else { slug })
}

/// Orden de shell del paso; `None` si `Publish` no tiene mensaje.
pub fn command(step: Step, repo: &Repo, gitlab: bool, message: &str) -> Option<String> {
    let base = quote(&repo.base);
    Some(match step {
        Step::Publish => {
            let message = message.trim();
            if message.is_empty() {
                return None;
            }
            // Nunca se sube directo a la principal.
            let branch = if repo.branch == repo.base {
                format!("git switch -c {} && ", quote(&branch_name(message)))
            } else {
                String::new()
            };
            format!(
                "{branch}git add -A && {{ git diff --cached --quiet || git commit -m {}; }} \
                 && git push -u origin HEAD",
                quote(message)
            )
        }
        Step::OpenRequest if gitlab => {
            format!("glab mr create --target-branch {base} --fill --yes")
        }
        Step::OpenRequest => {
            let base = if repo.base.chars().all(|c| c.is_ascii_alphanumeric()) {
                repo.base.clone()
            } else {
                base
            };
            format!("gh pr create --base {base} --fill")
        }
        Step::UpdateBase => format!("git switch {base} && git pull --ff-only"),
    })
}

/// Lee lo que dejó la consulta: rama, estado y contadores.
pub(crate) fn read(branch: &str, status: &str, info: &str) -> Option<Repo> {
    let branch = branch.trim();
    let mut info = info.lines();
    let base = info.next()?.trim();
    if branch.is_empty() || base.is_empty() {
        return None;
    }
    let mut number = || info.next().and_then(|l| l.trim().parse::<usize>().ok());
    let ahead = number().unwrap_or(0);
    let behind = number().unwrap_or(0);
    Some(Repo {
        branch: branch.to_owned(),
        base: base.to_owned(),
        changes: status.lines().map(str::to_owned).collect(),
        ahead,
        behind,
        // Sin rama remota todavía: todo lo propio está sin subir.
        unpushed: number().unwrap_or(ahead),
    })
}

/// Parte de la consulta que describe el repositorio y la deja en `<file>.*`.
pub(crate) fn query(file: &str) -> String {
    format!(
        "git branch --show-current > \"{file}.branch\" 2>/dev/null; \
         git status --porcelain --untracked-files=all > \"{file}.status\" 2>/dev/null; \
         git fetch -q origin 2>/dev/null; \
         b=$(git symbolic-ref --short refs/remotes/origin/HEAD 2>/dev/null); b=${{b#origin/}}; b=${{b:-main}}; \
         {{ echo \"$b\"; git rev-list --count \"origin/$b..HEAD\" || echo 0; \
         git rev-list --count \"HEAD..origin/$b\" || echo 0; \
         git rev-list --count '@{{u}}..HEAD' || echo new; }} > \"{file}.info\" 2>/dev/null; "
    )
}

impl Provider {
    pub(crate) fn is_gitlab(self) -> bool {
        self == Self::GitLab
    }
}
