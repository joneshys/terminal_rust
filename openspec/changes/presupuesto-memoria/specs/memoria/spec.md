## ADDED Requirements

### Requirement: Lectura incremental de la salida
El lector SHALL trabajar en proporción a las líneas nuevas o modificadas, no al tamaño del historial.

#### Scenario: Salida larga
- **WHEN** un comando emite 10.000 líneas, una por lectura
- **THEN** el lector convierte a texto como máximo 3 veces ese número de líneas
- **AND** el bloque conserva la salida correcta

#### Scenario: 40.000 líneas en la app
- **WHEN** se ejecuta `printf '%d\n' {1..40000}`
- **THEN** termina en 5 s o menos (mediana de 10)

### Requirement: Presupuesto de memoria
La app en release SHALL cumplir estas medianas de 10 corridas en el equipo de referencia.

#### Scenario: Reposo
- **WHEN** el shell está listo y sin comandos
- **THEN** la memoria privada es de 160 MB o menos

#### Scenario: 300 comandos de 200 líneas de 80 columnas
- **WHEN** terminan todos
- **THEN** la memoria privada es de 190 MB o menos
- **AND** el heap propio retenido es de 20 MB o menos y su pico de 40 MB o menos

### Requirement: Retención por tamaño
La app SHALL conservar hasta 16 MB de texto de salida en total y descartar primero lo más antiguo.

#### Scenario: Se supera el tope
- **WHEN** la salida acumulada pasa de 16 MB
- **THEN** se descartan las líneas más antiguas y el bloque afectado lo indica

### Requirement: Dibujo de lo visible
La vista SHALL construir elementos solo para las filas visibles y su margen.

#### Scenario: Historial largo
- **WHEN** hay 100 bloques de 200 líneas
- **THEN** la vista construye menos de 2.000 elementos
