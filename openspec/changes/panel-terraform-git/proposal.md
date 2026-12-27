# panel-terraform-git

## Why
Jose quiere revisar el plan de Terraform y aprobar PR/MR sin salir del terminal.

## What Changes
Panel a la derecha con dos vistas: plan de Terraform y revisiones de Git (GitHub con `gh`, GitLab con `glab`).

## Impact
`src/plan.rs`, `src/review.rs`, `src/panel.rs` (nuevos), `src/state.rs`, `src/view.rs`. Dependencia `serde_json`.

## Límites
Los avisos solo cubren lo que se escribe en este terminal; no sustituyen la protección de ramas ni el pipeline.
