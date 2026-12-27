//! Autocompletado con Tab: se le pregunta al propio Bash.

const MAX_SHOWN: usize = 15;

/// Separa la línea en `(antes, última palabra)`; un espacio escapado no separa.
fn split(line: &str) -> (&str, &str) {
    let bytes = line.as_bytes();
    let start = (0..bytes.len())
        .rev()
        .find(|&i| bytes[i] == b' ' && (i == 0 || bytes[i - 1] != b'\\'))
        .map_or(0, |i| i + 1);
    line.split_at(start)
}

/// Orden que lista las coincidencias, una por línea; `None` si no hay nada que completar.
pub fn command(line: &str) -> Option<String> {
    let (before, word) = split(line);
    if line.is_empty() || (before.is_empty() && word.is_empty()) {
        return None;
    }
    let word = word.replace("\\ ", " ");
    let quoted = format!("'{}'", word.replace('\'', r"'\''"));
    Some(if before.trim().is_empty() && !word.contains('/') {
        format!("compgen -c -- {quoted}")
    } else {
        format!(
            "compgen -f -- {quoted} | while IFS= read -r p; do \
             if [ -d \"$p\" ]; then printf '%s/\\n' \"$p\"; else printf '%s\\n' \"$p\"; fi; done"
        )
    })
}

/// `(línea completada, aviso)` a partir de las coincidencias.
pub fn apply(line: &str, matches: &[String]) -> (String, String) {
    let (before, word) = split(line);
    let mut found: Vec<&str> = matches.iter().map(String::as_str).collect();
    found.sort_unstable();
    found.dedup();
    let Some(first) = found.first() else {
        return (line.to_owned(), "sin coincidencias".to_owned());
    };
    let escape = |s: &str| s.replace(' ', "\\ ");
    if found.len() == 1 {
        let end = if first.ends_with('/') { "" } else { " " };
        return (format!("{before}{}{end}", escape(first)), String::new());
    }
    let mut common = *first;
    for other in &found[1..] {
        let len = common
            .char_indices()
            .zip(other.chars())
            .take_while(|((_, a), b)| a == b)
            .last()
            .map_or(0, |((i, c), _)| i + c.len_utf8());
        common = &common[..len];
    }
    let completed = escape(common);
    let new = if completed.len() > word.len() {
        format!("{before}{completed}")
    } else {
        line.to_owned()
    };
    let mut note = found[..found.len().min(MAX_SHOWN)].join("  ");
    if found.len() > MAX_SHOWN {
        note = format!("{note}  … ({} en total)", found.len());
    }
    (new, note)
}

/// Coincidencias abiertas para elegir.
#[derive(Debug)]
pub struct Menu {
    /// Línea tal como estaba al abrirse (`Esc` la recupera).
    pub line: String,
    pub options: Vec<String>,
    pub selected: Option<usize>,
}

/// `line` con la última palabra sustituida por `choice`; `done` añade el espacio final.
pub fn replace(line: &str, choice: &str, done: bool) -> String {
    let (before, _) = split(line);
    let end = if done && !choice.ends_with('/') {
        " "
    } else {
        ""
    };
    format!("{before}{}{end}", choice.replace(' ', "\\ "))
}
