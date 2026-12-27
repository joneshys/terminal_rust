//! Modelo mínimo de pantalla VT: texto plano con cursor y scrollback.
//! ConPTY redibuja con posicionamiento absoluto, así que no basta leer líneas.

use std::collections::VecDeque;

use vte::{Params, Perform};

use crate::alt::{Alt, FullScreen};

pub const ROWS: usize = 32;
pub const COLS: usize = 128;
const SCROLLBACK: usize = 5000;

/// Pantalla de `ROWS` filas más el historial que ha salido por arriba.
pub struct Screen {
    lines: VecDeque<Vec<char>>,
    touched: Vec<usize>,
    alt: Option<Alt>,
    /// La pantalla completa cambió, apareció o se cerró.
    alt_changed: bool,
    app_cursor: bool,
    /// Líneas descartadas del principio (los índices absolutos no cambian).
    dropped: usize,
    /// Índice en `lines` de la primera fila visible.
    top: usize,
    row: usize,
    col: usize,
    replies: Vec<u8>,
    converted: std::cell::Cell<usize>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            lines: VecDeque::from([Vec::new()]),
            touched: Vec::new(),
            alt: None,
            alt_changed: false,
            app_cursor: false,
            dropped: 0,
            top: 0,
            row: 0,
            col: 0,
            replies: Vec::new(),
            converted: std::cell::Cell::new(0),
        }
    }
}

impl Screen {
    /// Índice absoluto de la línea donde está el cursor.
    pub fn cursor_line(&self) -> usize {
        self.dropped + self.top + self.row
    }

    /// Índice absoluto de la primera línea que se conserva.
    pub fn first_line(&self) -> usize {
        self.dropped
    }

    /// Texto de las líneas `[from, to)` (índices absolutos), sin espacios finales.
    pub fn text_range(&self, from: usize, to: usize) -> Vec<String> {
        let end = to.saturating_sub(self.dropped).min(self.lines.len());
        let start = from.saturating_sub(self.dropped).min(end);
        self.converted.set(self.converted.get() + end - start);
        self.lines
            .range(start..end)
            .map(|l| l.iter().collect::<String>().trim_end().to_owned())
            .collect()
    }

    /// Texto de las líneas desde el índice absoluto `from`.
    pub fn text_from(&self, from: usize) -> Vec<String> {
        self.text_range(from, self.dropped + self.lines.len())
    }

    /// Fin (exclusivo) del contenido desde `from`, sin contar líneas vacías finales.
    pub fn content_end(&self, from: usize) -> usize {
        let from = from.max(self.dropped);
        let mut end = self.dropped + self.lines.len();
        while end > from && self.lines[end - 1 - self.dropped].iter().all(|c| *c == ' ') {
            end -= 1;
        }
        end.max(from)
    }

    /// `true` si la línea puede llevar una marca (acaba en `@@`), sin convertirla a texto.
    pub fn ends_like_mark(&self, line: usize) -> bool {
        line.checked_sub(self.dropped)
            .and_then(|i| self.lines.get(i))
            .is_some_and(|l| {
                let mut tail = l.iter().rev().skip_while(|c| **c == ' ');
                tail.next() == Some(&'@') && tail.next() == Some(&'@')
            })
    }

    /// Líneas modificadas desde la última llamada (índices absolutos).
    pub fn take_touched(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.touched)
    }

    fn touch(&mut self, line: usize) {
        if self.touched.last() != Some(&line) {
            self.touched.push(line);
        }
    }

    /// Líneas convertidas a texto desde el arranque (medida de trabajo del lector).
    pub fn converted(&self) -> usize {
        self.converted.get()
    }

    /// `Some` si la pantalla completa cambió; el interior es `None` al cerrarse.
    pub fn take_full(&mut self) -> Option<Option<FullScreen>> {
        if !std::mem::take(&mut self.alt_changed) {
            return None;
        }
        Some(self.alt.as_ref().map(|a| FullScreen {
            lines: a.lines(),
            row: a.row,
            col: a.col,
            app_cursor: self.app_cursor,
        }))
    }

    /// Modos privados (`CSI ? n h|l`).
    fn private_mode(&mut self, params: &Params, on: bool) {
        for p in params.iter() {
            match p[0] {
                1 => self.app_cursor = on,
                47 | 1047 | 1049 => {
                    self.alt = on.then(Alt::default);
                    self.alt_changed = true;
                }
                _ => {}
            }
        }
    }

    /// Respuestas pendientes para el PTY (consultas de posición del cursor).
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    fn line(&mut self) -> &mut Vec<char> {
        let i = self.top + self.row;
        if i >= self.lines.len() {
            self.lines.resize(i + 1, Vec::new());
        }
        &mut self.lines[i]
    }

    /// Vacía las filas desde `from` (índice en `lines`).
    fn clear_from(&mut self, from: usize) {
        for i in from..self.lines.len() {
            if !self.lines[i].is_empty() {
                self.lines[i].clear();
                self.touch(self.dropped + i);
            }
        }
    }

    fn line_feed(&mut self) {
        if self.row + 1 < ROWS {
            self.row += 1;
        } else {
            self.top += 1;
            if self.top > SCROLLBACK {
                self.lines.pop_front();
                self.top -= 1;
                self.dropped += 1;
            }
        }
        self.line();
    }
}

impl Perform for Screen {
    fn esc_dispatch(&mut self, intermediates: &[u8], _: bool, byte: u8) {
        if let Some(alt) = &mut self.alt
            && intermediates.is_empty()
            && byte == b'M'
        {
            alt.reverse_index();
            self.alt_changed = true;
        }
    }

    fn print(&mut self, c: char) {
        if let Some(alt) = &mut self.alt {
            alt.print(c);
            self.alt_changed = true;
            return;
        }
        if self.col >= COLS {
            self.col = 0;
            self.line_feed();
        }
        let col = self.col;
        let line = self.line();
        if col >= line.len() {
            line.resize(col + 1, ' ');
        }
        line[col] = c;
        self.col += 1;
        self.touch(self.cursor_line());
    }

    fn execute(&mut self, byte: u8) {
        if let Some(alt) = &mut self.alt {
            alt.execute(byte);
            self.alt_changed = true;
            return;
        }
        match byte {
            b'\n' => self.line_feed(),
            b'\r' => self.col = 0,
            0x08 => self.col = self.col.saturating_sub(1),
            b'\t' => self.col = ((self.col / 8 + 1) * 8).min(COLS - 1),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _: bool, action: char) {
        if intermediates == b"?" && matches!(action, 'h' | 'l') {
            self.private_mode(params, action == 'h');
            return;
        }
        if !intermediates.is_empty() {
            return;
        }
        if let Some(alt) = &mut self.alt {
            if action == 'n' && params.iter().next().is_some_and(|p| p[0] == 6) {
                let reply = format!("\x1b[{};{}R", alt.row + 1, alt.col + 1);
                self.replies.extend_from_slice(reply.as_bytes());
            } else {
                alt.csi(params, action);
                self.alt_changed = true;
            }
            return;
        }
        let mut it = params.iter().map(|p| usize::from(p[0]));
        let first = it.next().unwrap_or(0);
        let second = it.next().unwrap_or(0);
        let n = first.max(1);
        match action {
            'H' | 'f' => {
                self.row = (n - 1).min(ROWS - 1);
                self.col = (second.max(1) - 1).min(COLS - 1);
            }
            'A' => self.row = self.row.saturating_sub(n),
            'B' => self.row = (self.row + n).min(ROWS - 1),
            'C' => self.col = (self.col + n).min(COLS - 1),
            'D' => self.col = self.col.saturating_sub(n),
            'G' => self.col = (n - 1).min(COLS - 1),
            'd' => self.row = (n - 1).min(ROWS - 1),
            'K' => {
                let col = self.col;
                let line = self.line();
                match first {
                    0 => line.truncate(col),
                    1 => line.iter_mut().take(col + 1).for_each(|c| *c = ' '),
                    _ => line.clear(),
                }
            }
            'X' => {
                let col = self.col;
                self.line()
                    .iter_mut()
                    .skip(col)
                    .take(n)
                    .for_each(|c| *c = ' ');
            }
            'J' => {
                let col = self.col;
                if first >= 2 {
                    self.clear_from(self.top);
                } else if first == 0 {
                    self.line().truncate(col);
                    self.touch(self.cursor_line());
                    self.clear_from(self.top + self.row + 1);
                }
            }
            'n' if first == 6 => {
                let reply = format!("\x1b[{};{}R", self.row + 1, self.col + 1);
                self.replies.extend_from_slice(reply.as_bytes());
            }
            _ => {}
        }
        if matches!(action, 'K' | 'X') {
            self.touch(self.cursor_line());
        }
        self.line();
    }
}
