# PLAN — terminal

> ✅ Sprint 0 **aprobado por Jose** ("adelante"). Alcance confirmado: terminal estilo Warp en Rust + Rune (Opción A). No mover ítems del backlog a sprint sin priorización explícita (Regla 2).

## Sprint 0 — Preparación (activo)

- [x] Instalar toolchain Rust (`rustup`, `x86_64-pc-windows-msvc`) + MSVC C++ Build Tools — **BLOQUEANTE RESUELTO** (rustc/cargo 1.101.0, clippy + rustfmt)
- [x] `git init` y `.gitignore` / `.env.example`
- [x] Andamiaje Cargo + pin de `rev` de `dev` de `anomalyco/rune` (`285d8f17119505255758223823419e1d17cfd238`) + base `examples/hello`
- [x] `cargo check --all-targets`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` en verde
- [ ] Cobertura ≥ 90% (🧪 Quinn) y guardrails de 🛡️ Raven / ⚔️ Rex antes de la primera feature — **(EN CURSO: 3 tests de vista en verde; medición de cobertura y CI pendientes)**

## Cambio aprobado por Jose (27-Dic-2026): presupuesto de memoria

- [x] MVP PTY (`openspec/changes/mvp-pty`)
- [x] Lector incremental (40k líneas: 33,4 s → 3,0 s)
- [x] Dibujar solo lo visible (falta medir memoria)
- [x] Panel de Terraform y Git (Git sin probar contra un PR real)
- [x] vim / pantalla completa
- [ ] Tope total de 16 MB de texto

## Backlog (sugerencia de orden, sin comprometer)

1. **MVP terminal**: PTY + parser VT + render en Rune + input básico + resize.
2. **Blocks**: comando + salida como unidad atómica; copiar/re-ejecutar/bookmark.
3. **Editor de comandos**: multilínea, clic, selección, soft wrap, autocompletado de pares, copy-on-select.
4. **Pestañas / split panes** con metadatos git (branch, worktree, PR) + paleta de comandos + `Ctrl+R`.
5. **Temas y personalización**: tema, colores de pestaña, atajos configurables.
6. **Workflows**: comandos reutilizables/compartibles.
7. **Seguridad**: redacción de secretos por regex y permisos de ejecución.
8. **Agente/AI**: sugerencias de comandos en lenguaje natural e integración con `opencode-ai`.

- (Pedido por Jose 27-Dic, sin alcance aún) Aprobaciones de GitHub y GitLab desde el terminal.
- (Pedido por Jose 27-Dic, sin alcance aún) Verificaciones de Terraform al hacer `plan`.

## Bloqueadores

- Toolchain de Rust ausente en el equipo (`cargo`/`rustc` no disponibles) — **(RESUELTO: rustup 1.101.0 instalado el 27-Dic-2026)**.
- Aprobación del Sprint 0 por el usuario — **(RESUELTO: "adelante" 27-Dic-2026)**.

## ✅ Completado

- Creación del directorio `D:\Rust\terminal` y del trío documental inicial (`README.md`, `CHANGELOG.md`, `PLAN.md`).
- Alcance fijado: terminal estilo Warp (PTY + VT + UI Rune).
- Toolchain Rust 1.101.0 + `git init` + `.gitignore` + `.env.example` + `Cargo.lock`.
- Andamiaje Cargo con `rune` fijado a `rev 285d8f17`; separación `src/lib.rs` / `src/main.rs` / `tests/view_tests.rs` (Regla 16).
- Arreglo del test de interacción: `rt.frame(0.0)` tras `pointer_up` (on_press se entrega en el frame siguiente); 3/3 tests en verde.
- `docs/adr/ADR-001-stack-terminal-rune.md` (Regla 24).

## Deuda técnica conocida

- `(Deuda Técnica)` Sin medición de cobertura ni pipeline CI todavía (Reglas 17, 20, 33); pendiente antes de la primera feature.
- `(Deuda Técnica)` `Ciso` no está registrado como subagente nativo en OpenCode v2: su `ciso.md` usa cabecera `tools:` de Claude Code (Regla 38).
