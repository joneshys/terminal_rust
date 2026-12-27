## ADDED Requirements

### Requirement: Programas de pantalla completa
El terminal SHALL mostrar la pantalla del programa y reenviarle las teclas mientras use la pantalla alternativa.

#### Scenario: Editar con vim
- **WHEN** se abre `vim`, se escribe `ihola`, `Esc`, `:wq` y Enter
- **THEN** el archivo contiene `hola`
- **AND** vuelve la vista de bloques
