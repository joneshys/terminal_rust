//! Ciclo 5 — Refinamiento final (Maya + Quinn + Paige): economía máxima de
//! tinta, un solo acento, sin adornos redundantes y estado honesto.
//! Comparado con Warp (Blocks + IDE input), Ghostty (padding/tabs/contraste),
//! WezTerm (multiplexación) y Kitty (densidad tipográfica).

use std::borrow::Cow;
use std::rc::Rc;

use rune::tok::{self, type_};
use rune::{Cx, El, Key, ScrollSpec, col, el, row, text, text_input};

use crate::alt::FullScreen;
use crate::complete::Menu;
use crate::diff::{DiffView, Kind};
use crate::panel;
use crate::state::{Block, State};
use crate::theme::{Palette, dark};
use crate::tools::Panel;

const CMD: tok::TextStyle = tok::TextStyle::new(14.0, 600.0).mono();
const OUT: tok::TextStyle = tok::TextStyle::new(12.5, 420.0).mono();
const META: tok::TextStyle = tok::TextStyle::new(10.5, 450.0).mono();
const TIME: tok::TextStyle = tok::TextStyle::new(10.5, 650.0).mono();
/// Ancho de la columna de la hora.
const GUTTER: f32 = 56.0;
const GRID: tok::TextStyle = tok::TextStyle::new(12.0, 420.0).mono();
const PROMPT: tok::TextStyle = tok::TextStyle::new(14.0, 700.0).mono();

const BOTTOM: [f32; 4] = [0.0, 0.0, 1.0, 0.0];
const TOP: [f32; 4] = [1.0, 0.0, 0.0, 0.0];
const NONE: [f32; 4] = [0.0; 4];

fn dot(size: f32, color: rune::Color) -> El {
    el().size(size, size).radius(size / 2.0).fill(color)
}

fn button(key: &'static str, label: &'static str, p: Palette) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(26.0)
        .padding(8.0)
        .radius(6.0)
        .fill(p.accent_soft)
        .child(text(label).font(type_::LABEL).color(p.accent))
}

fn top_bar(s: &State, p: Palette) -> El {
    let mut tabs = row().gap(4.0).items_center();
    for (i, name) in s.tabs.iter().enumerate() {
        let active = i == s.active_tab;
        tabs = tabs.child(
            el().key(format!("tab-{i}"))
                .role("tab")
                .label(format!("Pestaña {name}"))
                .focusable(true)
                .h(44.0)
                .gap(8.0)
                .items_center()
                .padding(14.0)
                .border_sides(if active { BOTTOM } else { NONE }, p.accent)
                .on_press(move |s: &mut State| s.select_tab(i))
                .child(dot(6.0, if active { p.accent } else { p.faint }))
                .child(
                    text(name)
                        .font(type_::TITLE)
                        .color(if active { p.text } else { p.muted }),
                ),
        );
    }

    let action = if !s.live {
        button("add-block", "+ bloque", p).on_press(|s: &mut State| s.add_block())
    } else if s.is_running() {
        button("stop", "detener (Ctrl+C)", p).on_press(|s: &mut State| s.interrupt())
    } else {
        button("clear", "limpiar", p).on_press(|s: &mut State| s.clear_blocks())
    };

    row()
        .w_full()
        .h(44.0)
        .items_center()
        .justify_between()
        .padding(14.0)
        .fill(p.sidebar)
        .border_sides(BOTTOM, p.border)
        .child(tabs)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    panel::button("panel-files".to_owned(), "Carpetas", p.text, p)
                        .on_press(|s: &mut State| s.toggle_panel(Panel::Files)),
                )
                .child(
                    panel::button("panel-terraform".to_owned(), "Terraform", p.text, p)
                        .on_press(|s: &mut State| s.toggle_panel(Panel::Terraform)),
                )
                .child(
                    panel::button("panel-git".to_owned(), "Git", p.text, p)
                        .on_press(|s: &mut State| s.toggle_panel(Panel::Git)),
                )
                .child(action),
        )
}

/// Fila de un bloque: la cabecera (`line == 0`) o la línea de salida `line - 1`.
/// `starts[i]` es la primera fila del bloque `i`.
fn locate(starts: &[usize], row: usize) -> (usize, usize) {
    let block = starts.partition_point(|&s| s <= row).saturating_sub(1);
    (block, row - starts[block])
}

fn block_row(s: &State, index: usize, line: usize, p: Palette) -> El {
    let b: &Block = &s.blocks[index];
    let active = index == s.selected;
    let end = line == b.output.len();
    let rule = end && index + 1 < s.blocks.len();
    let sides = [
        0.0,
        0.0,
        if rule { 1.0 } else { 0.0 },
        if active { 2.0 } else { 0.0 },
    ];

    let base = row()
        .w_full()
        .gap(16.0)
        .border_sides([0.0, 0.0, 0.0, sides[3]], p.accent)
        .on_press(move |s: &mut State| s.select(index));

    let content = if line == 0 {
        let time = el()
            .w(GUTTER)
            .child(
                text(&b.time)
                    .font(TIME)
                    .color(if active { p.accent } else { p.faint }),
            );
        let command = row()
            .gap(10.0)
            .items_center()
            .child(
                text("❯")
                    .font(PROMPT)
                    .color(if active { p.accent } else { p.faint }),
            )
            .child(text(&b.command).font(CMD).color(p.text));
        base.key(format!("block-{index}"))
            .role("button")
            .label(format!("Bloque {}", index + 1))
            .focusable(true)
            .h(40.0)
            .items_center()
            .child(el().w(0.0))
            .child(time)
            .child(
                row()
                    .grow(1.0)
                    .items_center()
                    .justify_between()
                    .child(command)
                    .child(
                        row()
                            .gap(10.0)
                            .items_center()
                            .child(text(&b.duration).font(META).color(p.faint))
                            .child(
                                panel::button(format!("copy-{index}"), "Copiar", p.muted, p)
                                    .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                                        tx.copy(s.block_text(index));
                                    }),
                            ),
                    ),
            )
            .child(el().w(0.0))
    } else {
        base.h(20.0)
            .items_center()
            .child(el().w(0.0))
            .child(el().w(GUTTER))
            .child(el().w(10.0))
            .child(text(&b.output[line - 1]).font(OUT).color(p.muted))
    };

    // El margen inferior del bloque va en su última fila.
    if end {
        col().w_full().child(content).child(
            el().w_full()
                .h(12.0)
                .border_sides(sides, if active { p.accent } else { p.border }),
        )
    } else {
        col().w_full().child(content)
    }
}

/// Lista de todos los bloques que solo construye las filas visibles.
fn history(s: &State, p: Palette) -> El {
    let mut total = 0;
    let starts: Rc<[usize]> = s
        .blocks
        .iter()
        .map(|b| {
            let start = total;
            total += 1 + b.output.len();
            start
        })
        .collect();
    let keys = Rc::clone(&starts);

    col().key("rows").w_full().virtual_rows(
        total,
        20.0,
        move |_: &State, i| {
            let (block, line) = locate(&keys, i);
            Cow::Owned(format!("r{block}-{line}"))
        },
        move |s: &State, i| {
            let (block, line) = locate(&starts, i);
            block_row(s, block, line, p)
        },
    )
}

/// Una fila de la vista de cambios: cabecera de archivo o línea.
fn diff_row(d: &DiffView, starts: &[usize], i: usize, p: Palette) -> El {
    let (index, line) = locate(starts, i);
    let file = &d.files[index];
    if line == 0 {
        // La clave va en un hijo: la fila virtual usa la suya en la raíz.
        let header = row()
            .key(format!("file-{index}"))
            .w_full()
            .h(30.0)
            .gap(14.0)
            .padding(12.0)
            .items_center()
            .fill(p.surface_hi)
            .child(text(&file.path).font(CMD).color(p.text))
            .child(text(format!("+{}", file.added)).font(META).color(p.ok))
            .child(
                text(format!("−{}", file.removed))
                    .font(META)
                    .color(p.danger),
            );
        return col().w_full().child(header);
    }
    let (kind, content) = &file.lines[line - 1];
    let (sign, color, fill) = match kind {
        Kind::Added => ("+", p.ok, Some(p.ok_soft)),
        Kind::Removed => ("−", p.danger, Some(p.danger_soft)),
        Kind::Context => (" ", p.text, None),
        Kind::Note => (" ", p.faint, None),
    };
    // Espacios duros: la sangría del código no debe colapsar.
    let shown = format!("{sign} {content}")
        .replace('\t', "    ")
        .replace(' ', "\u{a0}");
    let item = row()
        .w_full()
        .h(18.0)
        .padding(12.0)
        .items_center()
        .child(text(shown).font(GRID).color(color));
    match fill {
        Some(fill) => item.fill(fill),
        None => item,
    }
}

/// Cambios por archivo, en el lugar del historial.
fn changes(d: &DiffView, p: Palette) -> El {
    let added: usize = d.files.iter().map(|f| f.added).sum();
    let removed: usize = d.files.iter().map(|f| f.removed).sum();
    let mut summary = format!(
        "{} · {} archivos · +{added} −{removed}",
        d.title,
        d.files.len()
    );
    if d.omitted > 0 {
        summary = format!("{summary} · {} líneas sin mostrar", d.omitted);
    }
    let bar = row()
        .w_full()
        .h(40.0)
        .padding(12.0)
        .gap(10.0)
        .items_center()
        .justify_between()
        .fill(p.surface)
        .border_sides(BOTTOM, p.border_strong)
        .child(text(summary).font(META).color(p.muted))
        .child(
            row()
                .gap(8.0)
                .child(
                    panel::button("copy-diff".to_owned(), "Copiar", p.muted, p).on_press(
                        |s: &mut State, tx: &mut rune::Tx| {
                            if let Some(d) = &s.diff {
                                tx.copy(d.raw.clone());
                            }
                        },
                    ),
                )
                .child(
                    panel::button("close-diff".to_owned(), "Cerrar cambios", p.accent, p)
                        .on_press(|s: &mut State| s.diff = None),
                ),
        );

    let mut total = 0;
    let starts: Rc<[usize]> = d
        .files
        .iter()
        .map(|f| {
            let start = total;
            total += 1 + f.lines.len();
            start
        })
        .collect();
    let keys = Rc::clone(&starts);
    let rows = col().key("diff-rows").w_full().virtual_rows(
        total,
        18.0,
        move |_: &State, i| {
            let (file, line) = locate(&keys, i);
            Cow::Owned(format!("d{file}-{line}"))
        },
        move |s: &State, i| match &s.diff {
            Some(d) => diff_row(d, &starts, i, p),
            None => el(),
        },
    );
    col()
        .w_full()
        .flex_basis_frac(1.0)
        .shrink()
        .min_h(0.0)
        .fill(p.bg)
        .child(bar)
        .child(
            col()
                .key("diff")
                .w_full()
                .flex_basis_frac(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
}

fn input_bar(s: &State, p: Palette) -> El {
    let hint = if s.full.is_some() {
        "Las teclas van al programa (en vim: Esc, :wq, Enter)"
    } else if s.awaiting_message {
        "Mensaje del commit y Enter…"
    } else if s.awaiting.is_some() {
        "Escribe el comentario y pulsa Enter…"
    } else if s.is_running() {
        "Entrada para el programa en ejecución…"
    } else {
        "Escribe un comando…"
    };
    let field = text_input(&s.input, OUT)
        .key("cmd")
        .label("Comando")
        .placeholder(hint, p.faint)
        .color(p.text)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .on_edit(|s: &mut State| &mut s.input)
        .on_submit(|s: &mut State, _| s.submit())
        .on_input_key(|s: &mut State, k, _| {
            if s.send_key(k) || s.menu_key(k) {
                true
            } else if k.key == Key::Escape {
                s.diff = None;
                if s.awaiting.is_some() || s.awaiting_message {
                    s.cancel();
                    s.panel_note.clear();
                }
                // Sin esto, Esc quita el foco de la entrada.
                true
            } else if k.key == Key::Tab {
                // Siempre se consume: Tab no debe sacar el teclado de la entrada.
                s.complete();
                true
            } else if k.is_command('c') && s.is_running() {
                s.interrupt();
                true
            } else if k.key == Key::Up {
                s.recall(-1);
                true
            } else if k.key == Key::Down {
                s.recall(1);
                true
            } else {
                false
            }
        });

    let frame = row()
        .w_full()
        .h(44.0)
        .gap(12.0)
        .items_center()
        .padding(12.0)
        .fill(p.surface)
        .border_sides(BOTTOM, p.accent)
        .child(field)
        .child(text("Enter ↵").font(META).color(p.faint));

    row()
        .w_full()
        .h(72.0)
        .items_center()
        .padding(18.0)
        .fill(p.sidebar)
        .border_sides(TOP, p.border)
        .child(frame)
}

/// Lista de coincidencias de `Tab`, con la elegida resaltada.
fn menu(m: &Menu, p: Palette) -> El {
    const SHOWN: usize = 8;
    let at = m.selected.unwrap_or(0);
    let first = at
        .saturating_sub(SHOWN - 1)
        .min(m.options.len().saturating_sub(SHOWN));
    let mut list = col()
        .w_full()
        .padding(8.0)
        .gap(2.0)
        .fill(p.surface)
        .border_sides(TOP, p.border_strong);
    for (i, option) in m.options.iter().enumerate().skip(first).take(SHOWN) {
        let active = m.selected == Some(i);
        let mut item = row()
            .key(format!("option-{i}"))
            .role("button")
            .label(option.clone())
            .w_full()
            .h(22.0)
            .padding(10.0)
            .radius(5.0)
            .items_center()
            .on_press(move |s: &mut State| s.menu_pick(i))
            .child(
                text(option)
                    .font(OUT)
                    .color(if active { p.accent } else { p.text }),
            );
        if active {
            item = item.fill(p.accent_soft);
        }
        list = list.child(item);
    }
    list.child(
        text(format!(
            "{} opciones · Tab/↑↓ recorrer · Enter o clic elegir · Esc cerrar",
            m.options.len()
        ))
        .font(META)
        .color(p.faint),
    )
}

fn status_bar(s: &State, p: Palette) -> El {
    let left = if !s.notice.is_empty() {
        s.notice.clone()
    } else if s.live {
        format!("bash · {}", s.cwd)
    } else {
        format!("bash · {}", s.tabs[s.active_tab])
    };
    let right = if s.live {
        format!("{} bloques", s.blocks.len())
    } else {
        format!("demo visual · {} bloques", s.blocks.len())
    };
    row()
        .w_full()
        .h(26.0)
        .items_center()
        .justify_between()
        .padding(18.0)
        .fill(p.bg)
        .child(text(left).font(META).color(p.faint))
        .child(text(right).font(META).color(p.faint))
}

/// Rejilla de un programa de pantalla completa, con su cursor.
fn full_screen(full: &FullScreen, p: Palette) -> El {
    // Espacios duros: el texto no debe colapsar ni recortar columnas.
    let cells = |s: &[char]| -> String {
        s.iter()
            .map(|&c| if c == ' ' { '\u{a0}' } else { c })
            .collect()
    };
    let mut grid = col().key("full").w_full().padding(8.0);
    for (i, line) in full.lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut r = row().h(16.0);
        if i == full.row && full.col < chars.len() {
            r = r
                .child(text(cells(&chars[..full.col])).font(GRID).color(p.text))
                .child(
                    el().fill(p.accent).child(
                        text(cells(&chars[full.col..=full.col]))
                            .font(GRID)
                            .color(p.accent_text),
                    ),
                )
                .child(text(cells(&chars[full.col + 1..])).font(GRID).color(p.text));
        } else {
            r = r.child(text(cells(&chars)).font(GRID).color(p.text));
        }
        grid = grid.child(r);
    }
    grid
}

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let p = dark();
    let canvas = col()
        .key("history")
        .w_full()
        .flex_basis_frac(1.0)
        .shrink()
        .min_h(0.0)
        .padding(24.0)
        .fill(p.bg)
        .scroll(ScrollSpec::stick_bottom())
        .child(history(s, p));

    let mut body = row()
        .w_full()
        .flex_basis_frac(1.0)
        .shrink()
        .min_h(0.0)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h_full()
                .child(match (&s.full, &s.diff) {
                    (Some(full), _) => full_screen(full, p),
                    (None, Some(d)) => changes(d, p),
                    (None, None) => canvas,
                }),
        );
    // Un programa de pantalla completa necesita todo el ancho.
    if s.panel != Panel::Closed && s.full.is_none() {
        body = body.child(panel::side(s, p));
    }

    let mut root = col()
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(top_bar(s, p))
        .child(body);
    if let Some(m) = &s.menu {
        root = root.child(menu(m, p));
    }
    root.child(input_bar(s, p)).child(status_bar(s, p))
}
