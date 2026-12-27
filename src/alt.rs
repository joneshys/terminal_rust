//! Pantalla alternativa (vim, less, htop) y codificación de teclas para el PTY.

use rune::{Key, KeyEvent};
use vte::Params;

use crate::screen::{COLS, ROWS};

/// Foto de la pantalla completa que dibuja la vista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FullScreen {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    /// El programa pidió flechas en modo aplicación.
    pub app_cursor: bool,
}

/// Rejilla sin historial.
pub(crate) struct Alt {
    grid: Vec<Vec<char>>,
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// Región de desplazamiento, ambas filas incluidas.
    top: usize,
    bottom: usize,
}

impl Default for Alt {
    fn default() -> Self {
        Self {
            grid: vec![vec![' '; COLS]; ROWS],
            row: 0,
            col: 0,
            top: 0,
            bottom: ROWS - 1,
        }
    }
}

impl Alt {
    pub(crate) fn lines(&self) -> Vec<String> {
        self.grid.iter().map(|l| l.iter().collect()).collect()
    }

    /// Desplaza `n` filas hacia arriba desde `from` dentro de la región.
    fn scroll_up(&mut self, from: usize, n: usize) {
        for _ in 0..n.min(ROWS) {
            self.grid.remove(from);
            self.grid.insert(self.bottom, vec![' '; COLS]);
        }
    }

    fn scroll_down(&mut self, from: usize, n: usize) {
        for _ in 0..n.min(ROWS) {
            self.grid.remove(self.bottom);
            self.grid.insert(from, vec![' '; COLS]);
        }
    }

    pub(crate) fn line_feed(&mut self) {
        if self.row == self.bottom {
            self.scroll_up(self.top, 1);
        } else {
            self.row = (self.row + 1).min(ROWS - 1);
        }
    }

    /// `ESC M`: sube una fila, desplazando si está en el borde.
    pub(crate) fn reverse_index(&mut self) {
        if self.row == self.top {
            self.scroll_down(self.top, 1);
        } else {
            self.row = self.row.saturating_sub(1);
        }
    }

    pub(crate) fn print(&mut self, c: char) {
        if self.col >= COLS {
            self.col = 0;
            self.line_feed();
        }
        self.grid[self.row][self.col] = c;
        self.col += 1;
    }

    pub(crate) fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => self.line_feed(),
            b'\r' => self.col = 0,
            0x08 => self.col = self.col.saturating_sub(1),
            b'\t' => self.col = ((self.col / 8 + 1) * 8).min(COLS - 1),
            _ => {}
        }
    }

    pub(crate) fn csi(&mut self, params: &Params, action: char) {
        let mut it = params.iter().map(|p| usize::from(p[0]));
        let first = it.next().unwrap_or(0);
        let second = it.next().unwrap_or(0);
        let n = first.max(1);
        let col = self.col.min(COLS - 1);
        let in_region = (self.top..=self.bottom).contains(&self.row);
        match action {
            'H' | 'f' => {
                self.row = (n - 1).min(ROWS - 1);
                self.col = (second.max(1) - 1).min(COLS - 1);
            }
            'A' => self.row = self.row.saturating_sub(n),
            'B' => self.row = (self.row + n).min(ROWS - 1),
            'C' => self.col = (col + n).min(COLS - 1),
            'D' => self.col = col.saturating_sub(n),
            'G' => self.col = (n - 1).min(COLS - 1),
            'd' => self.row = (n - 1).min(ROWS - 1),
            'K' => {
                let range = match first {
                    0 => col..COLS,
                    1 => 0..col + 1,
                    _ => 0..COLS,
                };
                self.grid[self.row][range].fill(' ');
            }
            'J' => match first {
                0 => {
                    self.grid[self.row][col..].fill(' ');
                    self.grid[self.row + 1..]
                        .iter_mut()
                        .for_each(|l| l.fill(' '));
                }
                1 => {
                    self.grid[..self.row].iter_mut().for_each(|l| l.fill(' '));
                    self.grid[self.row][..=col].fill(' ');
                }
                _ => self.grid.iter_mut().for_each(|l| l.fill(' ')),
            },
            'X' => self.grid[self.row][col..(col + n).min(COLS)].fill(' '),
            'P' => {
                let line = &mut self.grid[self.row];
                line.drain(col..(col + n).min(COLS));
                line.resize(COLS, ' ');
            }
            '@' => {
                let line = &mut self.grid[self.row];
                for _ in 0..n.min(COLS) {
                    line.insert(col, ' ');
                }
                line.truncate(COLS);
            }
            'L' if in_region => self.scroll_down(self.row, n),
            'M' if in_region => self.scroll_up(self.row, n),
            'S' => self.scroll_up(self.top, n),
            'T' => self.scroll_down(self.top, n),
            'r' => {
                let bottom = if second == 0 { ROWS } else { second.min(ROWS) };
                if n < bottom {
                    (self.top, self.bottom) = (n - 1, bottom - 1);
                    (self.row, self.col) = (0, 0);
                }
            }
            _ => {}
        }
    }
}

/// Bytes que un terminal VT envía por la tecla; `None` si no produce nada.
pub fn encode(ev: &KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let arrow = |c: char| format!("\x1b{}{c}", if app_cursor { 'O' } else { '[' });
    let control = |c: char| {
        let c = c.to_ascii_lowercase();
        (c.is_ascii_lowercase() || "[\\]^_".contains(c)).then(|| vec![c as u8 & 0x1f])
    };
    let text = match &ev.key {
        Key::Text(s) => {
            let mut chars = s.chars();
            return match (ev.mods.ctrl && !ev.mods.alt, chars.next(), chars.next()) {
                (true, Some(c), None) => control(c),
                _ => Some(s.clone().into_bytes()),
            };
        }
        Key::Command(c) => return control(*c),
        Key::Enter => "\r".to_owned(),
        Key::Backspace => "\x7f".to_owned(),
        Key::Escape => "\x1b".to_owned(),
        Key::Tab => "\t".to_owned(),
        Key::Up => arrow('A'),
        Key::Down => arrow('B'),
        Key::Right => arrow('C'),
        Key::Left => arrow('D'),
        Key::Home => arrow('H'),
        Key::End => arrow('F'),
        Key::Insert => "\x1b[2~".to_owned(),
        Key::Delete => "\x1b[3~".to_owned(),
        Key::PageUp => "\x1b[5~".to_owned(),
        Key::PageDown => "\x1b[6~".to_owned(),
        _ => return None,
    };
    Some(text.into_bytes())
}
