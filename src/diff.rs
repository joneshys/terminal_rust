//! Cambios separados por archivo, a partir de un diff unificado.

/// Líneas de diff que se conservan como máximo.
const MAX_LINES: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Removed,
    Context,
    /// Cabecera de fragmento o nota (renombrado, binario).
    Note,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<(Kind, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct DiffView {
    pub title: String,
    pub files: Vec<FileDiff>,
    /// Líneas que no caben en el tope.
    pub omitted: usize,
    /// Texto completo, para copiarlo.
    pub raw: String,
}

pub fn parse(title: String, raw: String) -> DiffView {
    let mut files: Vec<FileDiff> = Vec::new();
    let (mut in_hunk, mut kept, mut omitted) = (false, 0, 0);
    for line in raw.lines() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            let path = names.rsplit_once(" b/").map_or(names, |(_, b)| b);
            files.push(FileDiff {
                path: path.trim_end_matches('"').to_owned(),
                ..FileDiff::default()
            });
            in_hunk = false;
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        let (kind, text) = if line.starts_with("@@") {
            in_hunk = true;
            (Kind::Note, line)
        } else if !in_hunk {
            let note = ["new file", "deleted file", "rename ", "Binary files"];
            if !note.iter().any(|n| line.starts_with(n)) {
                continue;
            }
            (Kind::Note, line)
        } else if let Some(text) = line.strip_prefix('+') {
            file.added += 1;
            (Kind::Added, text)
        } else if let Some(text) = line.strip_prefix('-') {
            file.removed += 1;
            (Kind::Removed, text)
        } else if let Some(text) = line.strip_prefix(' ') {
            (Kind::Context, text)
        } else {
            (Kind::Note, line)
        };
        if kept < MAX_LINES {
            file.lines.push((kind, text.to_owned()));
            kept += 1;
        } else {
            omitted += 1;
        }
    }
    DiffView {
        title,
        files,
        omitted,
        raw,
    }
}

/// Cambios sin commit de todo el repositorio, incluidos los archivos nuevos.
pub(crate) fn local_command() -> &'static str {
    "(cd \"$(git rev-parse --show-toplevel)\" && git diff --no-color HEAD && \
     git ls-files --others --exclude-standard -z | \
     while IFS= read -r -d '' f; do git diff --no-color --no-index -- /dev/null \"$f\"; done; true)"
}
