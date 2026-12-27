# presupuesto-memoria

## Why
El objetivo del producto es gestionar mejor la memoria. La línea base (27-Dic-2026, `memoria_terminal.md`) muestra que crece con las líneas retenidas y que el lector de salida domina el tiempo.

## What Changes
1. Lector: revisar solo las líneas nuevas y enviar solo lo que cambió.
2. Vista: dibujar solo lo visible.
3. Retención: tope total de 16 MB de texto en lugar de 1.000 líneas por bloque.

## Impact
`src/screen.rs`, `src/shell.rs`, `src/state.rs`, `src/view.rs` y sus pruebas.
