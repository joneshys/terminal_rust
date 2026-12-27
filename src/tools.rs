//! Acciones del panel: órdenes ocultas en el mismo shell, confirmaciones y resultados.

use std::path::PathBuf;
use std::time::Instant;

use crate::complete::Menu;
use crate::diff;
use crate::flow::{self, Step};
use crate::review::{self, Action, Provider};
use crate::{State, plan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Closed,
    Terraform,
    Git,
    Files,
}

/// Algo que no se ejecuta hasta que el usuario lo confirme.
#[derive(Debug)]
pub enum Confirm {
    Apply {
        command: String,
        reasons: Vec<String>,
    },
    Step {
        step: Step,
        message: String,
    },
    Review {
        action: Action,
        number: u64,
        body: String,
    },
}

/// Qué hacer cuando termine la orden en curso.
#[derive(Debug)]
pub(crate) enum Task {
    /// `plan` visible; después se lee su JSON.
    Plan {
        chdir: String,
        file: String,
        temp: bool,
    },
    Show {
        json: String,
        plan: Option<String>,
    },
    List {
        file: String,
    },
    Act {
        file: String,
    },
    Apply,
    /// Diff que se abre en su propia vista.
    Diff {
        file: String,
        title: String,
    },
    /// Paso de rama visible; al terminar se vuelve a consultar.
    Flow,
    /// Listado de la carpeta actual.
    Files {
        file: String,
    },
    /// Tab: coincidencias para `line`.
    Complete {
        file: String,
        line: String,
    },
}

impl Task {
    /// Las órdenes ocultas no tienen bloque.
    pub(crate) fn hidden(&self) -> bool {
        matches!(
            self,
            Self::Show { .. }
                | Self::List { .. }
                | Self::Act { .. }
                | Self::Complete { .. }
                | Self::Files { .. }
                | Self::Diff { .. }
        )
    }
}

/// Archivo temporal propio, con barras que entienden Git Bash y los `.exe`.
fn temp_file(kind: &str) -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path: PathBuf =
        std::env::temp_dir().join(format!("terminal-{}-{n}.{kind}", std::process::id()));
    path.to_string_lossy().replace('\\', "/")
}

/// Lee y borra un archivo temporal.
fn take(file: &str) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    text
}

impl State {
    /// Razones para frenar un `apply`; vacío si puede ejecutarse.
    pub(crate) fn apply_risks(&self, command: &str) -> Vec<String> {
        let mut reasons = Vec::new();
        if !command.split_whitespace().any(|w| w.starts_with("-target")) {
            reasons.push("apply sin -target: afecta a todo el estado".to_owned());
        }
        if let Some(plan) = &self.plan {
            reasons.extend(plan.risks.iter().cloned());
        }
        reasons
    }

    /// Orden que se envía de verdad y la tarea asociada a un comando del usuario.
    pub(crate) fn prepare(&mut self, command: &str) -> (String, Option<Task>) {
        match plan::subcommand(command) {
            Some((chdir, "plan")) => {
                self.plan = None;
                let mut words = command.split_whitespace();
                let own = words.by_ref().find_map(|w| w.strip_prefix("-out="));
                let (line, file, temp) = match own {
                    Some(file) => (command.to_owned(), file.to_owned(), false),
                    None => {
                        let file = temp_file("tfplan");
                        (format!("{command} -out=\"{file}\""), file, true)
                    }
                };
                let chdir = chdir.to_owned();
                (line, Some(Task::Plan { chdir, file, temp }))
            }
            Some(_) => (command.to_owned(), Some(Task::Apply)),
            None => (command.to_owned(), None),
        }
    }

    fn run_hidden(&mut self, line: &str, task: Task) {
        let Some(shell) = &self.shell else {
            "no hay shell activo".clone_into(&mut self.panel_note);
            return;
        };
        shell.send_line(line);
        self.task = Some(task);
        self.running = Some(Instant::now());
    }

    /// Continúa la tarea al terminar su orden con código `code`.
    pub(crate) fn finish(&mut self, task: Task, code: i32) {
        match task {
            Task::Plan { chdir, file, temp } => {
                // 2 = hay cambios, con `-detailed-exitcode`.
                if code == 0 || code == 2 {
                    let json = temp_file("json");
                    let line = format!("terraform {chdir} show -json \"{file}\" > \"{json}\"");
                    let plan = temp.then_some(file);
                    self.panel = Panel::Terraform;
                    "leyendo el plan…".clone_into(&mut self.panel_note);
                    self.run_hidden(&line, Task::Show { json, plan });
                } else if temp {
                    let _ = std::fs::remove_file(file);
                }
            }
            Task::Show { json, plan } => {
                let text = take(&json);
                if let Some(plan) = plan {
                    let _ = std::fs::remove_file(plan);
                }
                match plan::parse(&text) {
                    Ok(plan) => {
                        self.plan = Some(plan);
                        self.panel_note.clear();
                    }
                    Err(e) => self.panel_note = e,
                }
            }
            Task::List { file } => {
                self.repo = flow::read(
                    &take(&format!("{file}.branch")),
                    &take(&format!("{file}.status")),
                    &take(&format!("{file}.info")),
                );
                let url = take(&format!("{file}.url"));
                let me = take(&format!("{file}.me"));
                self.provider = if url.to_lowercase().contains("gitlab") {
                    Provider::GitLab
                } else {
                    Provider::GitHub
                };
                match review::parse(self.provider, &take(&file)) {
                    Ok(mut reviews) => {
                        review::mark_own(&mut reviews, &me);
                        if reviews.is_empty() {
                            "no hay PR/MR abiertos".clone_into(&mut self.panel_note);
                        } else {
                            self.panel_note.clear();
                        }
                        self.reviews = reviews;
                    }
                    Err(e) => {
                        self.reviews.clear();
                        self.panel_note = e;
                    }
                }
            }
            Task::Act { file } => {
                let output = take(&file);
                let note = if code == 0 {
                    format!("enviado. {}", output.trim())
                } else {
                    format!("NO se envió (código {code}): {}", output.trim())
                };
                // Aprobar o fusionar cambia la lista.
                if code == 0 {
                    self.refresh_reviews();
                }
                self.panel_note = note;
            }
            Task::Complete { file, line } => {
                let matches: Vec<String> = take(&file).lines().map(str::to_owned).collect();
                // Si el usuario siguió escribiendo, no se pisa lo escrito.
                if self.input.text == line {
                    let (new, note) = crate::complete::apply(&line, &matches);
                    self.set_input(&new);
                    if matches.len() > 1 {
                        self.open_menu(matches);
                    } else {
                        self.notice = note;
                    }
                }
            }
            Task::Files { file } => {
                let mut entries: Vec<String> = take(&file).lines().map(str::to_owned).collect();
                // Carpetas primero.
                entries.sort_by_key(|e| (!e.ends_with('/'), e.to_lowercase()));
                self.files = entries;
                if code != 0 {
                    "no se pudo abrir la carpeta".clone_into(&mut self.panel_note);
                }
            }
            Task::Diff { file, title } => {
                let raw = take(&file);
                let view = diff::parse(title, raw);
                if code != 0 {
                    self.panel_note = format!("no se pudo leer: {}", view.raw.trim());
                } else if view.files.is_empty() {
                    "no hay cambios".clone_into(&mut self.panel_note);
                } else {
                    self.panel_note.clear();
                    self.diff = Some(view);
                }
            }
            Task::Flow => {
                self.refresh_reviews();
                if code != 0 {
                    "el paso falló: revisa el bloque".clone_into(&mut self.panel_note);
                }
            }
            Task::Apply => {
                // El plan mostrado ya no describe el estado.
                self.plan = None;
            }
        }
    }

    /// Tab: completa la última palabra con lo que diga Bash.
    pub fn complete(&mut self) {
        if self.is_running() {
            return;
        }
        let line = self.input.text.clone();
        let Some(command) = crate::complete::command(&line) else {
            return;
        };
        let file = temp_file("tab");
        let order = format!("{command} > \"{file}\"");
        self.run_hidden(&order, Task::Complete { file, line });
    }

    pub(crate) fn set_input(&mut self, text: &str) {
        self.input.clear();
        self.input.insert(text);
    }

    /// Abre la lista de coincidencias para la línea actual.
    pub fn open_menu(&mut self, mut options: Vec<String>) {
        options.sort_unstable();
        options.dedup();
        self.menu = (options.len() > 1).then(|| Menu {
            line: self.input.text.clone(),
            options,
            selected: None,
        });
    }

    /// Recorre la lista (`1` baja, `-1` sube) y escribe la opción en la entrada.
    pub fn menu_step(&mut self, step: isize) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        let len = menu.options.len();
        let next = match menu.selected {
            Some(i) => (i + len).saturating_add_signed(step) % len,
            None if step > 0 => 0,
            None => len - 1,
        };
        menu.selected = Some(next);
        let line = crate::complete::replace(&menu.line, &menu.options[next], false);
        self.set_input(&line);
    }

    /// Acepta la opción `index` y cierra la lista.
    pub fn menu_pick(&mut self, index: usize) {
        let Some(menu) = self.menu.take() else {
            return;
        };
        if let Some(choice) = menu.options.get(index) {
            let line = crate::complete::replace(&menu.line, choice, true);
            self.set_input(&line);
        }
    }

    /// Cierra la lista y recupera lo que se había escrito.
    pub fn menu_cancel(&mut self) {
        if let Some(menu) = self.menu.take() {
            self.set_input(&menu.line);
        }
    }

    /// Teclas de la lista abierta; `false` si la tecla sigue su curso (y la cierra).
    pub(crate) fn menu_key(&mut self, key: &rune::KeyEvent) -> bool {
        use rune::Key;
        let Some(menu) = &self.menu else {
            return false;
        };
        match (&key.key, menu.selected) {
            (Key::Tab, _) => self.menu_step(if key.mods.shift { -1 } else { 1 }),
            (Key::Down, _) => self.menu_step(1),
            (Key::Up, _) => self.menu_step(-1),
            (Key::Enter, Some(i)) => self.menu_pick(i),
            (Key::Escape, _) => self.menu_cancel(),
            (Key::Modifier { .. }, _) => return false,
            _ => {
                self.menu = None;
                return false;
            }
        }
        true
    }

    /// Abre o cierra el panel; al abrir Git se recarga la lista.
    pub fn toggle_panel(&mut self, panel: Panel) {
        if self.panel == panel {
            self.panel = Panel::Closed;
            return;
        }
        self.panel = panel;
        self.panel_note.clear();
        match panel {
            Panel::Git => self.refresh_reviews(),
            Panel::Files => self.list_files(None),
            Panel::Terraform | Panel::Closed => {}
        }
    }

    /// Lista la carpeta actual; con `dir`, entra antes en ella.
    pub fn list_files(&mut self, dir: Option<&str>) {
        if self.is_running() {
            return;
        }
        let file = temp_file("ls");
        let cd = dir.map_or_else(String::new, |d| format!("cd -- {} && ", review::quote(d)));
        let line = format!("{cd}ls -1Ap > \"{file}\"");
        self.panel_note.clear();
        self.run_hidden(&line, Task::Files { file });
    }

    /// Clic en una entrada: entra en la carpeta o escribe el archivo en la entrada.
    pub fn open_entry(&mut self, index: usize) {
        let Some(entry) = self.files.get(index).cloned() else {
            return;
        };
        if entry.ends_with('/') {
            self.list_files(Some(&entry));
        } else {
            let before = self.input.text.trim_end();
            let space = if before.is_empty() { "" } else { " " };
            let line = format!("{before}{space}{} ", review::quote(&entry));
            self.set_input(&line);
        }
    }

    pub fn refresh_reviews(&mut self) {
        if self.is_running() {
            "espera a que termine el comando en curso".clone_into(&mut self.panel_note);
            return;
        }
        let file = temp_file("reviews");
        let repo = flow::query(&file);
        let line = format!(
            "{repo}git remote get-url origin > \"{file}.url\" 2>/dev/null; \
             if grep -qi gitlab \"{file}.url\"; then glab mr list -F json > \"{file}\" 2>&1; \
             else gh api user --jq .login > \"{file}.me\" 2>/dev/null; GH_PROMPT_DISABLED=1 gh pr list --json \
             number,title,author,headRefName,reviewDecision,isDraft,statusCheckRollup,latestReviews,headRefOid \
             > \"{file}\" 2>&1; fi"
        );
        "consultando…".clone_into(&mut self.panel_note);
        self.run_hidden(&line, Task::List { file });
    }

    /// Primer paso de una acción sobre un PR/MR: solo pide confirmación.
    pub fn ask(&mut self, action: Action, number: u64) {
        self.awaiting = None;
        let body = match action {
            Action::Merge => {
                let Some(r) = self
                    .reviews
                    .iter()
                    .find(|r| r.number == number && r.mergeable)
                else {
                    "solo se fusiona un PR aprobado y con checks en verde"
                        .clone_into(&mut self.panel_note);
                    return;
                };
                r.head.clone()
            }
            Action::RequestChanges | Action::Comment => {
                if self.input.text.trim().is_empty() {
                    self.awaiting = Some((action, number));
                    "escribe el comentario abajo y pulsa Enter (Esc cancela)"
                        .clone_into(&mut self.panel_note);
                    return;
                }
                self.input.text.clone()
            }
            Action::Approve | Action::Close | Action::Delete => String::new(),
        };
        self.panel_note.clear();
        self.confirm = Some(Confirm::Review {
            action,
            number,
            body,
        });
    }

    /// Segundo paso: el usuario confirmó.
    pub fn accept(&mut self) {
        if self.is_running() {
            "espera a que termine el comando en curso".clone_into(&mut self.panel_note);
            return;
        }
        match self.confirm.take() {
            Some(Confirm::Apply { command, .. }) => self.start(&command),
            Some(Confirm::Step { step, message }) => {
                let Some(line) = self
                    .repo
                    .as_ref()
                    .and_then(|r| flow::command(step, r, self.provider.is_gitlab(), &message))
                else {
                    return;
                };
                if step == Step::Publish {
                    self.input.clear();
                }
                self.start(&line);
                self.task = Some(Task::Flow);
            }
            Some(Confirm::Review {
                action,
                number,
                body,
            }) => {
                let Some(line) = review::command(self.provider, action, number, &body) else {
                    return;
                };
                if matches!(action, Action::RequestChanges | Action::Comment) {
                    self.input.clear();
                }
                let file = temp_file("out");
                let line = format!("{line} > \"{file}\" 2>&1");
                "enviando…".clone_into(&mut self.panel_note);
                self.run_hidden(&line, Task::Act { file });
            }
            None => {}
        }
    }

    pub fn cancel(&mut self) {
        self.awaiting_message = false;
        self.awaiting = None;
        self.confirm = None;
    }

    /// Primer paso de una acción de rama: pide el mensaje si falta y confirma.
    pub fn ask_step(&mut self, step: Step) {
        self.awaiting = None;
        self.awaiting_message = false;
        let message = if step == Step::Publish {
            if self.input.text.trim().is_empty() {
                self.awaiting_message = true;
                "escribe el mensaje del commit abajo y pulsa Enter (Esc cancela)"
                    .clone_into(&mut self.panel_note);
                return;
            }
            self.input.text.clone()
        } else {
            String::new()
        };
        self.panel_note.clear();
        self.confirm = Some(Confirm::Step { step, message });
    }

    /// Muestra los cambios de un PR/MR como un bloque.
    pub fn show_diff(&mut self, number: u64) {
        let line = review::diff_command(self.provider, number);
        self.open_diff(&line, format!("Cambios del #{number}"));
    }

    /// Lo que todavía no tiene commit.
    pub fn show_local_diff(&mut self) {
        self.open_diff(diff::local_command(), "Cambios sin commit".to_owned());
    }

    /// Se escribe en un archivo: la rejilla del PTY partiría las líneas largas.
    fn open_diff(&mut self, command: &str, title: String) {
        if self.is_running() {
            "espera a que termine el comando en curso".clone_into(&mut self.panel_note);
            return;
        }
        let file = temp_file("diff");
        let line = format!("{command} > \"{file}\" 2>&1");
        "leyendo los cambios…".clone_into(&mut self.panel_note);
        self.run_hidden(&line, Task::Diff { file, title });
    }
}
