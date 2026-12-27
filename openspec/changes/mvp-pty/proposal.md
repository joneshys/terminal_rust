# mvp-pty: terminal que ejecuta comandos

## Por qué
La app era solo una demo visual: no se podía escribir.

## Qué
- Shell persistente (Git Bash) por PTY (`portable-pty`), lectura VT (`vte`).
- Entrada real: Enter ejecuta, cada comando es un bloque con salida, código y duración.
- Ctrl+C / botón detener, historial con flechas, `clear`.

## Fuera de alcance
Programas de pantalla completa (vim, htop), colores ANSI, redimensionado del PTY, varias sesiones.

## Criterios
- WHEN se envía `echo hola` THEN el bloque muestra `hola` y éxito.
- WHEN se envía `cd` y luego `pwd` THEN el directorio persiste.
- WHEN un comando falla THEN el bloque muestra el código de salida.
- WHEN se interrumpe `sleep 30` THEN el shell sigue usable.
