# terminal

Terminal estilo Warp para Windows, en Rust + [Rune](https://github.com/anomalyco/rune), sobre Git Bash. Su objetivo es gestionar mejor la memoria.

> Estado: en desarrollo temprano.

## Qué hace

- Cada comando es un bloque con su salida, hora y duración.
- `Tab` completa comandos y archivos; ↑/↓ recorren el historial.
- vim y otros programas de pantalla completa (sin colores, rejilla fija de 32×128).
- Panel con el resumen de `terraform plan` y confirmación antes de `apply`.
- Panel de PR/MR con `gh` o `glab`, siempre con confirmación.

## Quick start

Requisitos: Rust (`x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools y Git for Windows.

```bash
cargo run --release
cargo test
cargo test --test e2e_terraform -- --ignored   # necesita terraform
```

## Variables de entorno

- `TERMINAL_SHELL`: ruta alternativa del shell.

## Estructura

`src/` código · `tests/` pruebas · `openspec/` especificaciones · `docs/` decisiones y UX.
