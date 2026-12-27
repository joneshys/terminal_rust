//! Estado de la sesión: bloques comando + salida, entrada y shell.

use std::time::Instant;

use rune::TextEdit;

use crate::alt::{self, FullScreen};
use crate::complete::Menu;
use crate::diff::DiffView;
use crate::flow::{Repo, Step};
use crate::plan::{self, Plan};
use crate::review::{Action, Provider, Review};
use crate::shell::{Event, Shell};
use crate::tools::{Confirm, Panel, Task};

const MAX_LINES: usize = 1000;

fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub command: String,
    /// Hora local en que se envió (`HH:MM:SS`).
    pub time: String,
    pub output: Vec<String>,
    pub status: String,
    pub duration: String,
    pub ok: bool,
}

pub struct State {
    pub blocks: Vec<Block>,
    pub selected: usize,
    pub tabs: Vec<String>,
    pub active_tab: usize,
    /// `false` en la demo (pruebas y capturas), `true` en la app real.
    pub live: bool,
    pub input: TextEdit,
    pub cwd: String,
    pub notice: String,
    pub focus_requested: bool,
    pub shell: Option<Shell>,
    /// Pantalla completa de vim y similares; mientras exista, las teclas van al PTY.
    pub full: Option<FullScreen>,
    /// Coincidencias de `Tab` pendientes de elegir.
    pub menu: Option<Menu>,
    /// Entradas de la carpeta actual; las carpetas acaban en `/`.
    pub files: Vec<String>,
    pub panel: Panel,
    pub panel_note: String,
    pub plan: Option<Plan>,
    pub provider: Provider,
    pub reviews: Vec<Review>,
    pub confirm: Option<Confirm>,
    /// Acción que espera su comentario: el siguiente Enter lo entrega.
    pub awaiting: Option<(Action, u64)>,
    /// El siguiente Enter es el mensaje del commit.
    pub awaiting_message: bool,
    /// Repositorio de la carpeta actual, si la hay.
    pub repo: Option<Repo>,
    /// Cambios abiertos en lugar del historial.
    pub diff: Option<DiffView>,
    pub(crate) task: Option<Task>,
    pub(crate) running: Option<Instant>,
    history: Vec<String>,
    history_at: usize,
    /// Líneas del bloque en curso descartadas por el tope.
    skipped: usize,
}

impl Default for State {
    /// Demo determinista, sin shell.
    fn default() -> Self {
        let demo = |command: &str, output: &str| Block {
            command: command.to_owned(),
            time: "09:00:00".to_owned(),
            output: vec![output.to_owned()],
            status: "ok".to_owned(),
            duration: "0.10 s".to_owned(),
            ok: true,
        };
        Self {
            blocks: vec![
                demo("git status", "nothing to commit, working tree clean"),
                demo("cargo test", "test result: ok"),
                demo("ls", "Cargo.toml  src  tests"),
            ],
            selected: 0,
            tabs: vec!["main".to_owned(), "ciso".to_owned()],
            active_tab: 0,
            live: false,
            input: TextEdit::default(),
            cwd: String::new(),
            notice: String::new(),
            focus_requested: false,
            shell: None,
            full: None,
            menu: None,
            files: Vec::new(),
            panel: Panel::Closed,
            panel_note: String::new(),
            plan: None,
            provider: Provider::GitHub,
            reviews: Vec::new(),
            confirm: None,
            awaiting: None,
            awaiting_message: false,
            repo: None,
            diff: None,
            task: None,
            running: None,
            history: Vec::new(),
            history_at: 0,
            skipped: 0,
        }
    }
}

impl State {
    /// Estado de la app real: sin bloques de ejemplo.
    pub fn live() -> Self {
        Self {
            blocks: Vec::new(),
            tabs: vec!["bash".to_owned()],
            live: true,
            notice: "arrancando shell…".to_owned(),
            ..Self::default()
        }
    }

    pub fn start_shell(&mut self, wake: impl Fn() + Send + Clone + 'static) {
        match Shell::spawn(wake) {
            Ok(shell) => self.shell = Some(shell),
            Err(e) => self.notice = format!("no se pudo abrir el shell: {e}"),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Enter: ejecuta la entrada, o la entrega al programa en curso.
    pub fn submit(&mut self) {
        // Durante una orden oculta no hay programa que reciba la entrada.
        if self.task.as_ref().is_some_and(Task::hidden) {
            return;
        }
        let line = self.input.text.clone();
        self.input.clear();
        if self.running.is_some() {
            if let Some(shell) = &self.shell {
                shell.send_line(&line);
            }
            return;
        }
        let command = line.trim();
        if command.is_empty() {
            return;
        }
        if self.awaiting_message {
            self.set_input(&line);
            self.ask_step(Step::Publish);
            return;
        }
        // Al ejecutar algo se vuelve al historial para ver la salida.
        if self.awaiting.is_none() {
            self.diff = None;
        }
        if let Some((action, number)) = self.awaiting {
            // El texto vuelve al campo: cancelar la confirmación no lo pierde.
            self.set_input(&line);
            self.ask(action, number);
            return;
        }
        self.history.push(command.to_owned());
        self.history_at = self.history.len();
        self.notice.clear();
        if command == "clear" || command == "cls" {
            self.clear_blocks();
            return;
        }
        if matches!(plan::subcommand(command), Some((_, "apply"))) {
            let reasons = self.apply_risks(command);
            if !reasons.is_empty() {
                self.panel = Panel::Terraform;
                self.confirm = Some(Confirm::Apply {
                    command: command.to_owned(),
                    reasons,
                });
                return;
            }
        }
        self.start(command);
    }

    /// Ejecuta `command` como un bloque nuevo.
    pub(crate) fn start(&mut self, command: &str) {
        if self.shell.is_none() {
            "no hay shell activo".clone_into(&mut self.notice);
            return;
        }
        let (line, task) = self.prepare(command);
        if let Some(shell) = &self.shell {
            shell.send_line(&line);
        }
        self.task = task;
        self.running = Some(Instant::now());
        self.skipped = 0;
        self.blocks.push(Block {
            command: command.to_owned(),
            time: now(),
            output: Vec::new(),
            status: "en ejecución".to_owned(),
            duration: "…".to_owned(),
            ok: true,
        });
        self.selected = self.blocks.len() - 1;
    }

    /// Reenvía una tecla al programa de pantalla completa; `false` si no hay ninguno.
    pub fn send_key(&mut self, key: &rune::KeyEvent) -> bool {
        let Some(full) = &self.full else {
            return false;
        };
        if let (Some(shell), Some(bytes)) = (&self.shell, alt::encode(key, full.app_cursor)) {
            shell.write(&bytes);
        }
        true
    }

    /// Texto que llegó al campo (IME, pegar) con un programa de pantalla completa abierto.
    pub fn forward_typed(&mut self) {
        if self.full.is_none() || self.input.text.is_empty() {
            return;
        }
        if let Some(shell) = &self.shell {
            shell.write(self.input.text.as_bytes());
        }
        self.input.clear();
    }

    pub fn interrupt(&mut self) {
        if let Some(shell) = &self.shell {
            shell.interrupt();
        }
    }

    /// Flechas arriba (`-1`) y abajo (`1`).
    pub fn recall(&mut self, step: isize) {
        if self.history.is_empty() {
            return;
        }
        self.history_at = self
            .history_at
            .saturating_add_signed(step)
            .min(self.history.len());
        let text = self
            .history
            .get(self.history_at)
            .cloned()
            .unwrap_or_default();
        self.input.clear();
        self.input.insert(&text);
    }

    pub fn clear_blocks(&mut self) {
        self.blocks.clear();
        self.selected = 0;
    }

    /// Aplica los eventos pendientes; `true` si algo cambió.
    pub fn drain(&mut self) -> bool {
        let events: Vec<Event> = match &self.shell {
            Some(shell) => shell.events.try_iter().collect(),
            None => return false,
        };
        let changed = !events.is_empty();
        for event in events {
            self.apply(event);
        }
        changed
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Ready { cwd } => {
                self.cwd = cwd;
                self.notice.clear();
            }
            Event::Output { from, lines } => self.patch_output(from, lines),
            Event::Full(full) => {
                if self.full.is_none() && full.is_some() {
                    // La vista pide de nuevo el foco del teclado.
                    self.focus_requested = false;
                }
                self.full = full;
            }
            Event::Done { output, code, cwd } => {
                self.full = None;
                let task = self.task.take();
                self.cwd = cwd;
                if !task.as_ref().is_some_and(Task::hidden) {
                    self.close_block(output, code);
                }
                self.running = None;
                let user_command = !task.as_ref().is_some_and(Task::hidden);
                if let Some(task) = task {
                    self.finish(task, code);
                }
                // El comando pudo cambiar de carpeta o crear archivos.
                if user_command && self.panel == Panel::Files {
                    self.list_files(None);
                }
            }
            Event::Exit => {
                self.shell = None;
                self.running = None;
                self.task = None;
                self.full = None;
                "el shell terminó; cierra y abre la app".clone_into(&mut self.notice);
            }
        }
    }

    fn close_block(&mut self, output: Vec<String>, code: i32) {
        self.skipped = 0;
        self.patch_output(0, output);
        let Some(started) = self.running else {
            return;
        };
        if let Some(block) = self.blocks.last_mut() {
            block.ok = code == 0;
            block.status = format!("código {code}");
            let secs = started.elapsed().as_secs_f32();
            block.duration = if code == 0 {
                format!("{secs:.2} s")
            } else {
                format!("código {code} · {secs:.2} s")
            };
        }
    }

    /// Sustituye la salida del bloque en curso a partir de la línea `from`.
    fn patch_output(&mut self, from: usize, lines: Vec<String>) {
        if self.running.is_none() || self.task.as_ref().is_some_and(Task::hidden) {
            return;
        }
        let Some(block) = self.blocks.last_mut() else {
            return;
        };
        let output = &mut block.output;
        let keep = from.saturating_sub(self.skipped);
        if keep > output.len() {
            // El lector ya descartó las líneas intermedias.
            output.clear();
            self.skipped = from;
        } else {
            output.truncate(keep);
        }
        output.extend(lines.into_iter().skip(self.skipped.saturating_sub(from)));
        if output.len() > MAX_LINES {
            let extra = output.len() - MAX_LINES;
            output.drain(..extra);
            self.skipped += extra;
        }
    }

    pub fn select_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active_tab = index;
        }
    }

    pub fn add_block(&mut self) {
        self.blocks.push(Block {
            command: "cargo run".to_owned(),
            time: now(),
            output: vec!["(bloque de ejemplo)".to_owned()],
            status: "sin ejecutar".to_owned(),
            duration: "--".to_owned(),
            ok: false,
        });
        self.selected = self.blocks.len() - 1;
    }

    /// Comando y salida de un bloque, para el portapapeles.
    pub fn block_text(&self, index: usize) -> String {
        self.blocks.get(index).map_or_else(String::new, |b| {
            let mut text = format!("$ {}", b.command);
            for line in &b.output {
                text.push('\n');
                text.push_str(line);
            }
            text
        })
    }

    pub fn select(&mut self, index: usize) {
        if index < self.blocks.len() {
            self.selected = index;
        }
    }
}
