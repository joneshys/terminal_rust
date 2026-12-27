# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Vista de cambios por archivo (rojo lo eliminado, verde lo agregado) para los PR/MR y para lo que aún no tiene commit.
- Botón **Copiar** en cada bloque y **Copiar mensaje** en el panel.
- Carpetas: ruta por niveles con clic, iconos de carpeta y archivo, resaltado y recuento.
- Tarjeta **Mi rama** en el panel de Git: subir cambios (crea `feature/…` si estás en la principal), abrir PR/MR y actualizar la principal, con confirmación y lista de archivos.
- Botones **Cerrar** y **Cerrar y borrar rama** (GitLab: **Eliminar**), con confirmación.
- Botón **Fusionar** en el panel de GitHub: solo en PR aprobados, con checks en verde y sin borrador; pide confirmación y fusiona únicamente el commit listado.
- Sección «Carpetas» en el panel derecho: navegar con clic y escribir archivos en la entrada.
- Panel derecho con el plan de Terraform (totales, riesgos, cambios por recurso, sin valores sensibles) y confirmación antes de `apply` sin `-target` o con riesgos.
- Panel de PR/MR (`gh`/`glab`) con ver cambios, aprobar, pedir cambios y comentar, siempre con confirmación.
- Programas de pantalla completa (vim): rejilla 32×128 con cursor y reenvío de teclas; `TERM=xterm-256color`.
- Hora de ejecución en cada bloque (dependencia `chrono`); dependencia `serde_json`.
- Estructura inicial del proyecto `terminal/` (README, CHANGELOG, PLAN).
- `src/theme.rs`: paleta `sereno` (carbón neutro + un solo acento teal apagado, AA ≥ 4.5 verificado en tests de contraste).
- `src/state.rs` y `src/view.rs`: interfaz estilo Warp con barra de pestañas, panel lateral de navegación de bloques, tarjetas comando+salida, barra de comandos y barra de estado; selección por clic y botón `+ bloque`.
- Revisión UX/UI de 🎨 Maya: divisores de 1 px en lugar de cajas, riel de acento solo en el bloque activo, sin controles falsos ni insignias repetidas.
- 5 ciclos de verificación UX/UI documentados en `docs/ux/ux-review-5-ciclos.md` con renders `tests/output/ux-cycle-1.png` … `ux-cycle-5.png` y comparativa frente a Warp, Ghostty, WezTerm y Kitty: se adopta el ciclo 5 (lienzo continuo, gutter de bloques, pestañas funcionales `main`/`ciso`, editor de entrada, AA ≥ 4.5, 9/9 tests).
- Tema `sereno` para OpenCode v2 en `~/.config/opencode/themes/sereno.json` (negrita blanca en vez de naranja, un solo acento, sin colores por agente).
- Toolchain Rust 1.101.0 (`rustup`, `x86_64-pc-windows-msvc`) + `clippy` + `rustfmt`; `git init`, `.gitignore`, `.env.example`.
- Andamiaje Cargo con `rune` fijado a `rev = 285d8f17119505255758223823419e1d17cfd238`; `src/lib.rs`, `src/main.rs`, `tests/view_tests.rs` (3 tests).
- ADR-001: stack Rust + Rune para terminal estilo Warp.

### Fixed
- Pedir cambios o comentar sin texto previo: el siguiente Enter entrega el comentario en vez de ejecutarlo. La confirmación ya no se pierde al desplazar la lista.
- En los PR propios ya no se ofrecen *Aprobar* ni *Pedir cambios* (GitHub los rechaza); se avisa en la tarjeta.
- Las coincidencias de `Tab` se pueden elegir: lista sobre la entrada (Tab/↑↓, Enter, clic, Esc). `Esc` ya no quita el foco.
- `Tab` movía el foco; ahora autocompleta comandos, archivos y carpetas.
- `Tab` movía el foco; ahora autocompleta comandos, archivos y carpetas.
- La vista construye solo las filas visibles (20.000 líneas: de 21.120 elementos a menos de 2.000).
- El texto «Enter ↵» ya no se corta a la derecha.
- Lector de salida: revisa solo las líneas modificadas y envía solo los cambios (`Event::Output { from, lines }`). Lector aislado, 40.000 líneas: de 27–78 s a menos de 0,02 s.
- Las flechas ↑/↓ no recuperaban el historial: el campo de texto las consumía antes; `view.rs` usa `on_input_key`. 14/14 pruebas en verde.
- Test de interacción Rune: añadir `rt.frame(0.0)` después de `pointer_up` para entregar `on_press` (antes fallaba `0 != 1`).

### Security
- `#![forbid(unsafe_code)]` en `src/lib.rs` y `src/main.rs`; sin secretos en el repositorio (`.env.example`, `.env` ignorado).
