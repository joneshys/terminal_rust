//! Sesión de Git Bash persistente sobre un PTY.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use vte::Parser;

use crate::alt::FullScreen;
use crate::screen::{COLS, ROWS, Screen};

const MARK: &str = "@@T:";
/// Sin eco ni prompt; cada prompt imprime una marca con el código de salida y el directorio.
const INIT: &str = "stty -echo; bind 'set enable-bracketed-paste off' 2>/dev/null; PS1= PS2=; \
export PAGER=cat GIT_PAGER=cat TERM=xterm-256color; \
PROMPT_COMMAND='printf \"@@T:%s:%s@@\\n\" \"$?\" \"$PWD\"'\r";

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// El shell terminó de arrancar.
    Ready { cwd: String },
    /// Cambios en la salida del comando en curso: desde la línea `from`, queda `lines`.
    Output { from: usize, lines: Vec<String> },
    /// Un programa de pantalla completa dibujó (`Some`) o se cerró (`None`).
    Full(Option<FullScreen>),
    /// El comando terminó.
    Done {
        output: Vec<String>,
        code: i32,
        cwd: String,
    },
    /// El proceso del shell murió.
    Exit,
}

/// Divide una línea con marca en `(texto previo, código, directorio)`.
pub fn parse_mark(line: &str) -> Option<(&str, i32, &str)> {
    let at = line.find(MARK)?;
    let rest = line[at + MARK.len()..].strip_suffix("@@")?;
    let (code, cwd) = rest.split_once(':')?;
    Some((&line[..at], code.parse().ok()?, cwd))
}

/// Convierte bytes del PTY en eventos.
#[derive(Default)]
pub struct Decoder {
    parser: Parser,
    pub screen: Screen,
    start: usize,
    ready: bool,
    /// Líneas del comando ya enviadas.
    sent: usize,
    /// Primera línea modificada desde el último envío.
    changed: Option<usize>,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        // Línea a línea: así ninguna marca se pierde al desplazarse la pantalla.
        for chunk in bytes.split_inclusive(|b| *b == b'\n' || *b == b'H') {
            self.parser.advance(&mut self.screen, chunk);
            let mut touched = self.screen.take_touched();
            touched.retain(|line| *line >= self.start);
            touched.sort_unstable();
            if let Some(&first) = touched.first() {
                self.changed = Some(self.changed.map_or(first, |c| c.min(first)));
            }
            self.scan(&touched, &mut events);
        }
        if self.ready {
            self.flush(&mut events);
        }
        // Antes que `Done`, para que la vista completa se cierre con su comando.
        if let Some(full) = self.screen.take_full() {
            events.insert(0, Event::Full(full));
        }
        events
    }

    /// Envía solo las líneas nuevas o modificadas.
    fn flush(&mut self, events: &mut Vec<Event>) {
        let end = self.screen.content_end(self.start);
        let sent = self.start + self.sent;
        let from = self
            .changed
            .take()
            .map_or(sent, |c| c.min(sent))
            .min(end)
            .max(self.start)
            .max(self.screen.first_line());
        if from < sent || end > sent {
            events.push(Event::Output {
                from: from - self.start,
                lines: self.screen.text_range(from, end),
            });
        }
        self.sent = end.saturating_sub(self.start);
    }

    fn scan(&mut self, touched: &[usize], events: &mut Vec<Event>) {
        for &line in touched {
            if line < self.start || !self.screen.ends_like_mark(line) {
                continue;
            }
            let text = self.screen.text_range(line, line + 1).concat();
            let Some((before, code, cwd)) = parse_mark(&text) else {
                continue;
            };
            let cwd = cwd.to_owned();
            if self.ready {
                let mut output = self.screen.text_range(self.start, line);
                output.push(before.to_owned());
                events.push(Event::Done {
                    output: trimmed(output),
                    code,
                    cwd,
                });
            } else {
                self.ready = true;
                events.push(Event::Ready { cwd });
            }
            // El siguiente comando empieza en la línea posterior a la marca.
            self.start = line + 1;
            self.sent = 0;
            self.changed = None;
        }
    }
}

fn trimmed(mut lines: Vec<String>) -> Vec<String> {
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Ruta de Git Bash (`TERMINAL_SHELL` la sustituye).
pub fn shell_path() -> PathBuf {
    if let Some(path) = std::env::var_os("TERMINAL_SHELL") {
        return path.into();
    }
    let git = PathBuf::from(r"C:\Program Files\Git\bin\bash.exe");
    if git.exists() { git } else { "bash".into() }
}

pub struct Shell {
    input: Sender<Vec<u8>>,
    pub events: Receiver<Event>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
}

impl Shell {
    /// Arranca el shell; `wake` se llama cada vez que hay eventos nuevos.
    pub fn spawn(wake: impl Fn() + Send + Clone + 'static) -> std::io::Result<Self> {
        let fail = |e: &dyn std::fmt::Display| std::io::Error::other(e.to_string());
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: ROWS as u16,
                cols: COLS as u16,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| fail(&e))?;
        let mut command = CommandBuilder::new(shell_path());
        command.args(["--login", "-i"]);
        command.env("CHERE_INVOKING", "1");
        if let Ok(dir) = std::env::current_dir() {
            command.cwd(dir);
        }
        let mut child = pair.slave.spawn_command(command).map_err(|e| fail(&e))?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(|e| fail(&e))?;
        let mut writer = pair.master.take_writer().map_err(|e| fail(&e))?;

        let (input, input_rx) = channel::<Vec<u8>>();
        let (event_tx, events) = channel();
        thread::spawn(move || {
            for bytes in input_rx {
                if writer
                    .write_all(&bytes)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let replies = input.clone();
        let (tx, waker) = (event_tx.clone(), wake.clone());
        thread::spawn(move || {
            let mut decoder = Decoder::default();
            let mut buf = [0u8; 8192];
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                let events = decoder.feed(&buf[..n]);
                let reply = decoder.screen.take_replies();
                if !reply.is_empty() && replies.send(reply).is_err() {
                    break;
                }
                if !events.is_empty() {
                    for event in events {
                        if tx.send(event).is_err() {
                            return;
                        }
                    }
                    waker();
                }
            }
        });
        thread::spawn(move || {
            let _ = child.wait();
            if event_tx.send(Event::Exit).is_ok() {
                wake();
            }
        });
        let shell = Self {
            input,
            events,
            killer,
            _master: pair.master,
        };
        shell.write(INIT.as_bytes());
        Ok(shell)
    }

    pub fn write(&self, bytes: &[u8]) {
        // Si el hilo escritor murió, llegará `Event::Exit`.
        let _ = self.input.send(bytes.to_vec());
    }

    pub fn send_line(&self, line: &str) {
        self.write(format!("{line}\r").as_bytes());
    }

    pub fn interrupt(&self) {
        self.write(b"\x03");
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}
