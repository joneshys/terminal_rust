# terminal

Terminal estilo Warp para Windows, en Rust + [Rune](https://github.com/anomalyco/rune), sobre Git Bash. Su objetivo es gestionar mejor la memoria.

> Estado: en desarrollo temprano.

## Qué hace

- Cada comando es un bloque con su salida, hora y duración.
- `Tab` completa comandos y archivos; ↑/↓ recorren el historial.
- vim y otros programas de pantalla completa (sin colores, rejilla fija de 32×128).
- Panel con el resumen de `terraform plan` y confirmación antes de `apply`.
- Panel «Carpetas» para navegar con clic.
- Panel de PR/MR con `gh` o `glab`, siempre con confirmación.

## Panel de Git

1. Inicia sesión una vez con `gh auth login` (GitHub) o `glab auth login` (GitLab).
2. Entra en un repositorio con remoto `origin` y pulsa **Git**.
3. Para *Pedir cambios* o *Comentar*, escribe antes el texto en la barra de comandos.

## Lo que queremos agregar

Nada de esta lista está implementado todavía. El orden puede cambiar.

### Memoria y rendimiento
- [ ] Tope total de 16 MB de salida, en lugar de 1.000 líneas por bloque.
- [ ] Medir la memoria tras virtualizar la vista y pasar la sonda de medición al repositorio.

Objetivos en el equipo de referencia:

| Métrica | Objetivo |
|---|---|
| Memoria privada en reposo | 160 MB o menos |
| Memoria privada tras 300 comandos de 200 líneas | 190 MB o menos |
| 40.000 líneas de salida | 5 s o menos (medido: 3,0 s) |

### Terminal
- [ ] Colores ANSI.
- [ ] Ajustar la rejilla al tamaño de la ventana y soporte de ratón.
- [ ] `Tab` para subcomandos y opciones (`git`, `terraform`).
- [ ] Buscar en el historial con `Ctrl+R` y conservarlo entre sesiones.

### Bloques y editor
- [ ] Copiar, repetir y marcar bloques; buscar en la salida.
- [ ] Editor de comandos multilínea.

### Organización
- [ ] Pestañas y paneles divididos con rama y estado de Git.
- [ ] Paleta de comandos.
- [ ] Temas y atajos configurables.
- [ ] Flujos de comandos reutilizables.

### Seguridad y revisiones
- [ ] Ocultar secretos en la salida de los comandos.
- [ ] Más reglas para el plan de Terraform.
- [ ] Estado del pipeline en GitLab y ver los cambios dentro del panel.

### Asistente
- [ ] Sugerir comandos a partir de lenguaje natural.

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
