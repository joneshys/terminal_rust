# ADR-001 — Stack Rust + Rune para terminal estilo Warp

- Fecha: 2026-12-27
- Estado: Aprobado (Sprint 0)
- Autor: 🏗️ Atlas · Registrado por 📚 Paige

## Contexto

Jose quiere construir en `D:\Rust\terminal` una terminal propia con las funcionalidades de Warp (Blocks, editor moderno, pestañas/splits, workflows, asistencia AI), en Rust y con Rune como motor de UI. El equipo necesita fijar boundaries antes de escribir la primera feature.

## Decisión

```text
[ shell: PowerShell / bash / git-bash ]
        ↕  PTY (portable-pty, ConPTY en Windows)
[ bytes VT: vte / libghostty-vt → grid de celdas ]
        ↕  estado inmutable (Arc<RwLock<Grid>> + canal de eventos)
[ Rune: view(&State) -> El | Bloques = 1 nodo por comando+salida ]
        ↕
[ editor de input Rune (TextEdit) + paleta + workflows ]
```

- Rust 1.101.0 (`x86_64-pc-windows-msvc`), edición 2024, `#![forbid(unsafe_code)]`.
- `rune` fijado a `rev = 285d8f17119505255758223823419e1d17cfd238` (`dev`), no `main` flotante.
- Estructura: `src/lib.rs` (estado + vista), `src/main.rs` (entry point), `tests/` en raíz (Regla 16), `tests/output/` centralizado (Regla 20).

## Opciones consideradas

1. **Opción A — Emulador de terminal**: PTY + parser VT + UI en Rune. **Elegida.**
2. **Opción B — App tipo agente/TUI** sobre `opencode-ai` (Rust), sin PTY propio.
3. **Tauri / Electron** con frontend web.
4. **`ratatui`** (TUI dentro de una terminal).

## Opciones descartadas y por qué

- **B**: el usuario pidió explícitamente una terminal con las opciones de Warp, no un cliente de agente. La integración con `opencode-ai` queda en el backlog (ítem 8).
- **Tauri/Electron**: peso y doble capa de render; Rune ya ofrece ventana nativa GPU.
- **`ratatui`**: renderiza dentro de un terminal existente; no da ventana GPU propia ni el modelo de Blocks.
- **Copiar código de Warp**: licencia AGPL v3; solo se reutiliza `warpui_core` (MIT) si se decide en su momento, nunca el código propietario.
- **Reimplementar el parser VT**: se usará `vte` o `libghostty-vt`.

## Consecuencias

- Positivas: separación limpia input/salida que hace posibles los Blocks; render GPU propio; base para editor tipo IDE y workflows.
- Negativas / riesgos: Rune es pre-release (pin obligatorio y revisión de `rev` al actualizar); hay que gestionar PTY, VT, resize y segmentación por comando; Windows ConPTY añade complejidad.
- Pendientes de Sprint 0: cobertura ≥ 90%, guardrails de Raven/Rex y pipeline CI.
