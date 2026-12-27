# Revisión UX/UI · 5 ciclos · terminal estilo Warp

Equipo: 🎨 Maya (lead UX/UI), 🎨 Sally (UX Designer), 🧪 Quinn (QA), 📊 Luna (coordinación), 📝 Paige (documentación).
Fecha: 27 dic 2026. Alcance: capa visual de `D:\Rust\terminal` sobre Rune (`src/view.rs`, `src/state.rs`, `src/theme.rs`). Sin PTY todavía.

## Referencias consultadas (fuentes oficiales)

| Referencia | Fuente | Patrones adoptados |
|---|---|---|
| Warp | `https://docs.warp.dev/terminal/blocks/`, `https://docs.warp.dev/terminal/editor/` | Block = comando + salida como unidad atómica; editor de entrada tipo IDE, `Ctrl+R` historial, `Ctrl+P` paleta, `Ctrl+Shift+D` split |
| Ghostty | `https://ghostty.org/docs/config/reference`, `https://ghostty.org/docs/features` | `window-padding-x/y`, `minimum-contrast`, `split-divider-color`, `gtk-titlebar-style = tabs`, `window-padding-color` |
| WezTerm | `https://wezterm.org/` | Pestañas y panes multiplexados, scrollback, ligaduras, esquemas de color dinámicos |
| Kitty | `https://sw.kovidgoyal.net/kitty/` | Densidad tipográfica, rendimiento de render, aspecto minimalista |

El buscador web de OpenCode devolvió HTTP 402 (créditos agotados); las fuentes se leyeron directamente con `webfetch` desde los sitios oficiales.

## Métricas por ciclo (render headless 1120×700, escala 2)

| Ciclo | Archivo | Instances | Nodos layout | Glifos | Tests | Cambio principal |
|---|---|---:|---:|---:|---:|---|
| 1 · Línea base | `tests/output/ux-cycle-1.png` | 355 | 81 | 376 | 8/8 | Panel lateral 224 px + tarjetas + contadores duplicados |
| 2 · Lienzo continuo | `tests/output/ux-cycle-2.png` | 265 | 49 | 260 | 8/8 | Sin sidebar ni tarjetas; bloques sobre el fondo, padding generoso |
| 3 · Ritmo y jerarquía | `tests/output/ux-cycle-3.png` | 238 | 65 | 226 | 8/8 | Gutter con índice + estado, divisores hairline, escala 14/12.5/10.5 pt |
| 4 · Pestañas + editor | `tests/output/ux-cycle-4.png` | 228 | 75 | 215 | 9/9 | Pestañas `main`/`ciso` clicables, cursor y atajos `Ctrl+R`/`Ctrl+P` |
| 5 · Economía final | `tests/output/ux-cycle-5.png` | 224 | 62 | 215 | 9/9 | Sin punto de estado redundante ni chips; divisor omitido en el último bloque; estado `demo visual` |

Contraste WCAG AA ≥ 4.5 verificado por `tests/theme_tests.rs` sobre `bg`, `sidebar`, `surface` y `accent`, incluyendo `faint` en superficies elevadas.

## Veredicto por ciclo

**Ciclo 1 — Rechazado por Maya.** Se parecía más a un dashboard que a una terminal: tres contenedores anidados, 224 px permanentes de lateral, "ESPACIO DE TRABAJO" y "BLOQUES" como decoración, contador `N bloques` duplicado en cabecera y barra de estado, e insignias `OK` en cada tarjeta. Ninguna de las referencias usa un sidebar fijo para el flujo de comandos.

**Ciclo 2 — Aprobado en dirección, insuficiente en jerarquía.** Eliminar el lateral y las tarjetas sigue el modelo de Bloques de Warp y el `window-padding` de Ghostty: el lienzo respira y el texto vuelve a ser el protagonista (355→265 instances). Pero sin gutter ni separadores, los tres bloques se leen como un párrafo continuo y el bloque activo no se distingue con claridad.

**Ciclo 3 — Aprobado en estructura.** El gutter `01/02/03` con punto de estado y el riel de 2 px en el bloque activo resuelven la jerarquía sin cajas; los divisores hairline dan ritmo sin ruido; la escala 14 / 12.5 / 10.5 pt con peso 600 para el comando y 420 para la salida separa entrada de resultado. Quinn detectó que el texto `sin salida` inventaba un estado que el modelo no tiene; se eliminó en el ciclo siguiente.

**Ciclo 4 — Aprobado en interacción.** Pestañas reales y clicables (`tab-0`, `tab-1`) con subrayado de acento, más un campo de entrada con cursor de barra y atajos visibles. La barra de estado refleja la pestaña activa. Maya señaló dos excesos: el punto de estado en el gutter repetía información ya dada por el riel, y los chips de atajos ocupaban espacio que en Warp/Ghostty vive en la paleta de comandos.

**Ciclo 5 — Aprobado (versión actual).** Se retiraron el punto duplicado y los chips, se omitió el divisor bajo el último bloque para evitar una línea colgando y se añadió `demo visual` en la barra de estado para no simular una PTY inexistente. Resultado: 224 instances, 62 nodos, un solo acento teal (`#86bfb7` aprox. en OKLCH), cero cajas sobre el lienzo, 9/9 tests en verde.

## Comparación con los mejores

| Criterio | Warp | Ghostty | WezTerm | Kitty | Nuestro diseño (ciclo 5) |
|---|---|---|---|---|---|
| Unidad de trabajo | Blocks (comando + salida) | Stream VT + shell integration | Panes + scrollback | Grid VT | Blocks con gutter, riel activo y duración |
| Chrome alrededor del texto | Mínimo, input editor integrado | `window-padding-x/y`, título configurable | Tab bar + librería Lua | Casi nulo | 44 pt pestañas + 72 pt entrada + 26 pt estado |
| Pestañas / splits | Sí, nativos | Tabs estilo `gtk-titlebar-style` | Multiplexación completa | Tabs + layouts | Pestañas funcionales; splits en backlog |
| Editor de comando | IDE: multilinea, autocompletado, historia | Línea + shell integration | Línea + key tables | Línea + hints | Cursor de barra y placeholder; editor real en backlog |
| Identidad visual | Color + marca propia | Temas, `minimum-contrast`, blur | Esquemas dinámicos | Minimalismo | `sereno`: carbón neutro + un acento, AA ≥ 4.5 |
| Honestidad del estado | PTY real | PTY real | PTY real | PTY real | `demo visual`; PTY es el siguiente hito |

## Decisiones y siguiente paso

1. **Se adopta el ciclo 5** como base de la UI. Los renders 1→5 quedan en `tests/output/ux-cycle-*.png` como evidencia comparable.
2. **Fuera de alcance hasta el MVP:** splits, editor multilínea real, autocompletado, paleta de comandos y búsqueda en bloques. Se añaden cuando exista PTY + parser VT.
3. **Gate de Maya + Quinn:** cualquier cambio de `src/view.rs` o `src/theme.rs` debe conservar AA ≥ 4.5, un solo acento y tests de interacción en verde.
4. **Siguiente hito:** MVP (`portable-pty` → `vte` → grid → render Rune), sustituyendo los bloques sembrados por salida real.

Nota de Paige: registro de estos 5 ciclos añadido a `CHANGELOG.md` y `memoria_terminal.md`.
