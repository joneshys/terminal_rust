//! Resumen legible de `terraform show -json`, sin valores sensibles.

use serde_json::Value;

const MAX_ATTRS: usize = 12;
const MAX_VALUE: usize = 60;
/// Tipos de recurso que guardan datos: borrarlos se marca como riesgo.
/// Atributos que se ocultan aunque Terraform no los marque.
const SECRET_NAMES: [&str; 4] = ["password", "secret", "token", "private_key"];
const STATEFUL: [&str; 8] = [
    "db_",
    "database",
    "volume",
    "bucket",
    "disk",
    "file_system",
    "vault",
    "efs",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Create,
    Update,
    Delete,
    Replace,
}

#[derive(Debug)]
pub struct Resource {
    pub address: String,
    pub kind: Kind,
    /// Líneas `atributo: antes → después`.
    pub attrs: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub add: usize,
    pub change: usize,
    pub destroy: usize,
    pub replace: usize,
    pub risks: Vec<String>,
    pub resources: Vec<Resource>,
}

/// `(-chdir, subcomando)` si la línea es un `terraform plan|apply` sin tuberías ni encadenados.
pub fn subcommand(command: &str) -> Option<(&str, &str)> {
    if command.contains(['|', ';', '&', '>', '<', '`', '$']) {
        return None;
    }
    let mut words = command.split_whitespace();
    if words.next()? != "terraform" {
        return None;
    }
    let mut word = words.next()?;
    let mut chdir = "";
    if word.starts_with("-chdir=") {
        chdir = word;
        word = words.next()?;
    }
    matches!(word, "plan" | "apply").then_some((chdir, word))
}

/// Convierte la salida de `terraform show -json` en un resumen.
pub fn parse(json: &str) -> Result<Plan, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("plan ilegible: {e}"))?;
    if !root.is_object() {
        return Err("plan ilegible: no es un objeto".to_owned());
    }
    // Terraform no siempre marca las copias (p. ej. `terraform_data.output`): se ocultan
    // por contenido.
    let mut secrets = Vec::new();
    for item in root["resource_changes"].as_array().into_iter().flatten() {
        let change = &item["change"];
        collect(&change["before"], &change["before_sensitive"], &mut secrets);
        collect(&change["after"], &change["after_sensitive"], &mut secrets);
    }
    let mut plan = Plan::default();
    for item in root["resource_changes"].as_array().into_iter().flatten() {
        let change = &item["change"];
        let actions: Vec<&str> = change["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let kind = match actions.as_slice() {
            ["create"] => Kind::Create,
            ["update"] => Kind::Update,
            ["delete"] => Kind::Delete,
            [_, _] => Kind::Replace,
            _ => continue,
        };
        match kind {
            Kind::Create => plan.add += 1,
            Kind::Update => plan.change += 1,
            Kind::Delete => plan.destroy += 1,
            Kind::Replace => plan.replace += 1,
        }
        let address = item["address"].as_str().unwrap_or("?").to_owned();
        let type_name = item["type"].as_str().unwrap_or("");
        if matches!(kind, Kind::Delete | Kind::Replace) {
            let verb = if kind == Kind::Delete {
                "se DESTRUYE"
            } else {
                "se REEMPLAZA (se destruye y se crea)"
            };
            let data = if STATEFUL.iter().any(|s| type_name.contains(s)) {
                " · guarda datos"
            } else {
                ""
            };
            plan.risks.push(format!("{address}: {verb}{data}"));
        }
        let after = &change["after"];
        for open in ["0.0.0.0/0", "::/0"] {
            if opens(after, open) {
                plan.risks.push(format!("{address}: abierto a {open}"));
            }
        }
        plan.resources.push(Resource {
            address,
            kind,
            attrs: attrs(kind, change, &secrets),
        });
    }
    Ok(plan)
}

/// Reúne los textos marcados como sensibles (o con nombre de secreto).
fn collect<'a>(value: &'a Value, sensitive: &Value, out: &mut Vec<&'a str>) {
    let all = sensitive == &Value::Bool(true);
    match value {
        // Los textos muy cortos ocultarían coincidencias casuales.
        Value::String(s) if all && s.len() >= 4 => out.push(s),
        Value::Object(map) => {
            for (k, v) in map {
                let marked = all || secret_name(k);
                let inner = if marked {
                    &Value::Bool(true)
                } else {
                    &sensitive[k]
                };
                collect(v, inner, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let inner = if all { sensitive } else { &sensitive[i] };
                collect(v, inner, out);
            }
        }
        _ => {}
    }
}

fn secret_name(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    SECRET_NAMES.iter().any(|s| key.contains(s))
}

/// Busca el rango abierto fuera de las reglas de salida.
fn opens(value: &Value, cidr: &str) -> bool {
    match value {
        Value::String(s) => s == cidr,
        Value::Array(items) => items.iter().any(|v| opens(v, cidr)),
        Value::Object(map) => {
            let egress = ["type", "direction"].iter().any(|k| {
                map.get(*k)
                    .and_then(Value::as_str)
                    .is_some_and(|v| v.eq_ignore_ascii_case("egress"))
            });
            !egress
                && map
                    .iter()
                    .any(|(k, v)| !k.contains("egress") && opens(v, cidr))
        }
        _ => false,
    }
}

/// Texto de un valor, ocultando lo sensible y lo que aún no se conoce.
fn show(value: &Value, sensitive: &Value, unknown: &Value, secrets: &[&str]) -> String {
    if sensitive == &Value::Bool(true) {
        return "(sensible)".to_owned();
    }
    if unknown == &Value::Bool(true) {
        return "(se conoce al aplicar)".to_owned();
    }
    match value {
        Value::Object(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| {
                    let v = if secret_name(k) {
                        "(sensible)".to_owned()
                    } else {
                        show(v, &sensitive[k], &unknown[k], secrets)
                    };
                    format!("{k}={v}")
                })
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        Value::Array(items) => {
            let inner: Vec<String> = items
                .iter()
                .enumerate()
                .map(|(i, v)| show(v, &sensitive[i], &unknown[i], secrets))
                .collect();
            format!("[{}]", inner.join(", "))
        }
        Value::String(s) if secrets.iter().any(|x| s.contains(x)) => "(sensible)".to_owned(),
        other => other.to_string(),
    }
}

fn short(text: String) -> String {
    if text.chars().count() <= MAX_VALUE {
        return text;
    }
    text.chars().take(MAX_VALUE).chain(['…']).collect()
}

fn attrs(kind: Kind, change: &Value, secrets: &[&str]) -> Vec<String> {
    if kind == Kind::Delete {
        return Vec::new();
    }
    let (before, after) = (&change["before"], &change["after"]);
    let unknown = &change["after_unknown"];
    let mut keys: Vec<&String> = [before, after, unknown]
        .iter()
        .filter_map(|v| v.as_object())
        .flat_map(serde_json::Map::keys)
        .collect();
    keys.sort_unstable();
    keys.dedup();

    let mut lines = Vec::new();
    for key in keys {
        let (old, new) = (&before[key], &after[key]);
        let pending = unknown[key] == Value::Bool(true);
        if (old == new && !pending) || (kind == Kind::Create && new.is_null() && !pending) {
            continue;
        }
        let hide = Value::Bool(true);
        let marked = |side: &str| {
            if secret_name(key) {
                hide.clone()
            } else {
                change[side][key].clone()
            }
        };
        let new = short(show(
            new,
            &marked("after_sensitive"),
            &unknown[key],
            secrets,
        ));
        lines.push(if kind == Kind::Create {
            format!("{key}: {new}")
        } else {
            let old = short(show(
                old,
                &marked("before_sensitive"),
                &Value::Null,
                secrets,
            ));
            format!("{key}: {old} → {new}")
        });
    }
    if lines.len() > MAX_ATTRS {
        let rest = lines.len() - MAX_ATTRS;
        lines.truncate(MAX_ATTRS);
        lines.push(format!("… y {rest} atributos más"));
    }
    lines
}
