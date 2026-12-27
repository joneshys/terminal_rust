## ADDED Requirements

### Requirement: Plan de Terraform en el panel
Tras un `terraform plan` correcto el panel SHALL mostrar totales, riesgos y cambios por recurso, sin valores sensibles.

#### Scenario: Plan con reemplazo y puerto abierto
- **WHEN** el plan reemplaza un recurso y abre `0.0.0.0/0`
- **THEN** ambos aparecen como riesgos
- **AND** un atributo sensible se muestra como `(sensible)`
- **AND** el archivo del plan creado por el terminal se borra

### Requirement: Confirmación antes de aplicar
El terminal SHALL pedir confirmación antes de `terraform apply` si el último plan tiene riesgos o falta `-target`.

#### Scenario: Apply sin target
- **WHEN** se escribe `terraform apply`
- **THEN** no se ejecuta hasta pulsar confirmar

### Requirement: Revisiones de Git
El panel SHALL listar los PR/MR del remoto `origin` y ninguna aprobación SHALL enviarse sin una segunda confirmación.

#### Scenario: Aprobar
- **WHEN** se pulsa Aprobar en un PR
- **THEN** no se envía nada hasta pulsar Confirmar

#### Scenario: Pedir cambios sin comentario
- **WHEN** el campo de entrada está vacío
- **THEN** no se envía y se pide el comentario
