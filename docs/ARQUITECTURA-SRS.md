# Arquitectura y requisitos — Risus Companion

Este documento refleja el código del commit
`f2cde777f9d032d61c51c1f47b391aabc7b1cf0a` de la rama
`refactor/estructura`, con cambios locales pendientes en
`app/src/tests.rs` y `app/src/transfer.rs`. Las afirmaciones de
comportamiento deben verificarse contra los archivos indicados.

## Estado del snapshot

- Rama: `refactor/estructura`
- Commit: `f2cde777f9d032d61c51c1f47b391aabc7b1cf0a`
- Fecha del commit: 2026-12-28
- Estado de pruebas: `cargo test --workspace` pasó con 62 tests.
- Clippy: `cargo clippy --workspace --all-targets` pasó con advertencias existentes.
- Formato: `cargo fmt --all --check` pasó.
- Android: `cargo check -p risus-companion-app --lib --target
  x86_64-linux-android` pasó. El APK universal release y export/share fueron
  verificados en un snapshot anterior; no se reejecutaron en esta actualización.

## Arquitectura

El workspace tiene tres crates:

| Crate | Responsabilidad |
|---|---|
| `crates/risus-core` | Reglas de dominio, presupuesto, validación, dados y avances. |
| `crates/risus-store` | Persistencia JSON, migraciones, importación/exportación. |
| `app` | Estado Slint, callbacks, navegación, plataforma y puente Android. |

Dependencias: `app -> core/store`, `store -> core`, `core -> ninguna`.

### Flujos principales

```text
callback Slint -> app/src/callbacks.rs -> app/src/editor.rs o transfer.rs ->
risus-core / risus-store -> caché/modelos -> UI
```

Android:

```text
Rust -> app/src/android_bridge.rs -> JNI -> RisusActivity.java ->
ACTION_OPEN_DOCUMENT / ACTION_CREATE_DOCUMENT -> nativeOnImport / nativeOnExport
```

## Requisitos funcionales

| ID | Requisito | Estado | Evidencia |
|---|---|---|---|
| REQ-001 | Crear fichas locales con presupuesto inicial. | Implementado | `app/src/callbacks.rs`, `app/src/editor.rs`, `crates/risus-core/src/character.rs` |
| REQ-002 | Consultar fichas y buscarlas por nombre o cliché. | Implementado | `app/src/character_library.rs`, `app/src/callbacks.rs` |
| REQ-003 | Editar nombre, presupuesto, Tale, Hooks, Lucky Shots y clichés. | Implementado | `app/src/editor.rs`, `app/ui/screens/editor.slint` |
| REQ-004 | Validar nombre, clichés, dados, Hooks, Lucky Shots y presupuesto. | Implementado | `crates/risus-core/src/validation.rs` |
| REQ-005 | Permitir un personaje avanzado después de editarlo, sin bajar límites para personajes nuevos. | Implementado | `crates/risus-core/src/character.rs`, `crates/risus-core/src/validation.rs`, `app/src/editor.rs` |
| REQ-006 | Registrar avances de aventura, mitad de sesión, long-haul y cliché nuevo. | Implementado | `crates/risus-core/src/advancement.rs`, `app/src/advancement.rs` |
| REQ-007 | Conservar historial de avances y mostrarlo. | Implementado | `crates/risus-core/src/character.rs`, `app/src/advancement.rs` |
| REQ-008 | Duplicar una ficha con nuevo UUID. | Implementado | `crates/risus-core/src/character.rs`, `app/src/character_library.rs` |
| REQ-009 | Eliminar una ficha con confirmación. | Implementado | `app/src/editor.rs`, `app/src/callbacks.rs`, `app/ui/screens/list.slint` |
| REQ-010 | Recuperar un borrador global. | Implementado | `app/src/state.rs`, `crates/risus-store/src/lib.rs` |
| REQ-011 | Importar y exportar JSON con límite de 5 MiB. | Implementado | `app/src/transfer.rs`, `crates/risus-store/src/lib.rs`, `app/src/android_bridge.rs` |
| REQ-012 | Configurar presupuesto, tope de cliché, Hooks, GM y tema. | Implementado | `app/src/settings.rs`, `app/ui/screens/settings.slint` |
| REQ-013 | Usar almacenamiento local sin servidor ni cuenta. | Implementado | `crates/risus-store/src/lib.rs`, `app/src/state.rs` |

### Transferencia y operación de archivos

| ID | Requisito | Estado | Evidencia |
|---|---|---|---|
| REQ-050 | Importar JSON desde escritorio. | Implementado | `app/src/platform/desktop.rs`, `app/src/transfer.rs` |
| REQ-051 | Exportar JSON desde escritorio. | Implementado | `app/src/platform/desktop.rs`, `app/src/transfer.rs` |
| REQ-052 | Compartir desde escritorio. | Implementado | `app/src/platform/desktop.rs` |
| REQ-053 | Importar JSON mediante SAF en Android. | Implementado | `app/src/platform/android.rs`, `app/src/android_bridge.rs`, `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| REQ-054 | Exportar bytes completos mediante SAF en Android. | Implementado; archivo completo verificado en emulador | `app/src/platform/android.rs`, `app/src/android_bridge.rs`, `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| REQ-055 | Compartir el JSON exportado en Android. | Parcial: el chooser se abrió en emulador, pero no se verificó entrega a una app destino | `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| REQ-056 | Cancelar importación/exportación sin error visible. | Implementado | `app/src/transfer.rs`, `app/src/lib.rs`, `app/src/android_bridge.rs` |
| REQ-057 | Mostrar error de importación/exportación. | Implementado | `app/src/transfer.rs`, `app/src/lib.rs`, `app/src/presentation.rs` |
| REQ-058 | Evitar operaciones de archivo simultáneas. | Implementado | `app/src/state.rs`, `app/src/transfer.rs` |
| REQ-059 | Limpiar `io_pending` en éxito, cancelación y fallo. | Implementado | `app/src/transfer.rs`, `app/src/lib.rs` |
| REQ-060 | Reportar éxito solo después de completar la escritura. | Implementado | `app/src/android_bridge.rs`, `app/src/lib.rs`, `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| REQ-061 | Conservar datos pendientes de exportación al recrear la actividad. | Parcial: implementación presente, recreación no probada en dispositivo | `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| REQ-062 | Reintentar un borrador fallido. | Implementado | `app/src/draft_saver.rs`, `app/src/editor.rs` |
| REQ-063 | Mostrar un error claro de autoguardado. | Implementado | `app/src/draft_saver.rs`, `app/src/editor.rs`, `app/src/presentation.rs` |
| REQ-064 | Limpiar el error tras un autoguardado posterior exitoso. | Implementado | `app/src/editor.rs` |
| REQ-065 | Mantener el borrador tras un fallo de `flush()`. | Implementado | `app/src/draft_saver.rs` |

## Reglas de dominio

### Validación de personajes avanzados

`validate_character()` mantiene las reglas estructurales y el modo GM. Para
limitar la creación, deriva el dado de creación desde `advancement_history`:

- Los registros consecutivos de un cliché permiten restar los avances.
- Un registro `new_cliche` representa un cliché añadido durante el avance.
- Si el historial no permite emparejar de forma inequívoca, se conserva el
  estado actual como dato de compatibilidad.
- Los personajes nuevos siguen usando el dado actual y siguen rechazados si
  exceden `max_cliche_dice` o el presupuesto.

Evidencia:

- `crates/risus-core/src/character.rs`
- `crates/risus-core/src/validation.rs`
- `app/src/editor.rs`

No hay migración de esquema para esta corrección; los JSON v1/v2 siguen
cargando y el historial existente se usa para derivar el estado.

### Presupuesto

`Character::budget()` conserva el presupuesto actual de juego.
`Character::creation_rule_budget()` calcula el presupuesto que debe usarse
para validar creación. Los avances no consumen presupuesto de creación.

## Errores y estados

| ID | Estado actual | Evidencia |
|---|---|---|
| ERR-007 | Resuelto: el timer de borrador reporta errores a la ventana. | `app/src/draft_saver.rs`, `app/src/editor.rs` |
| ERR-008 | Resuelto: el error no se repite por cada tick; un éxito posterior limpia el mensaje. | `app/src/draft_saver.rs`, `app/src/editor.rs`, `app/src/tests.rs` |
| ERR-009 | Resuelto: `flush()` conserva pending si el guardado falla. | `app/src/draft_saver.rs`, `app/src/tests.rs` |

### GAP-009 — ciclo de vida Android

Estado: **parcial**. `RisusActivity` no registra `onPause()`/`onStop()` y no
hay un `flush()` explícito al pausar/detener. El timer de 750 ms sigue siendo
la única ruta de autoguardado hasta una acción de UI. Este gap se reporta,
pero no se corrigió en Phase 2.

## Requisitos no funcionales

| ID | Requisito | Estado | Evidencia |
|---|---|---|---|
| NFR-001 | Código Rust con tipos seguros y sin `unsafe` en `risus-core`. | Implementado | `crates/risus-core/src/lib.rs` |
| NFR-002 | Persistencia atómica con archivo temporal, `sync_all()` y rename. | Implementado | `crates/risus-store/src/lib.rs` |
| NFR-003 | Compatibilidad con JSON v1/v2. | Implementado | `crates/risus-store/src/lib.rs`, `crates/risus-store/tests/compat.rs` |
| NFR-004 | Límite de importación de 5 MiB. | Implementado | `app/src/transfer.rs`, `app/src/android_bridge.rs`, `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| NFR-005 | Operación local sin servidor. | Implementado | `crates/risus-store/src/lib.rs` |
| NFR-006 | Textos visibles en Rioplatense español. | Implementado | `app/src/messages.rs`, `app/translations/es-AR.slint` |
| NFR-007 | Build de escritorio y Android desde el workspace. | Implementado | `Cargo.toml`, `app/Cargo.toml`, `scripts/Build-Android.ps1` |
| NFR-008 | Pruebas de dominio, persistencia y app. | Implementado | `crates/risus-core/src/*`, `crates/risus-store/tests/*`, `app/src/tests.rs` |
| NFR-009 | Android mínimo API 24 y target 37. | Implementado | `app/Cargo.toml`, `scripts/Build-Android.ps1` |
| NFR-010 | Objetivos táctiles accesibles. `theme.slint` define `touch-target: 48px`. | Implementado | `app/ui/theme.slint` |
| NFR-011 | JNI y Java deben usar la misma firma. | Implementado | `app/src/android_bridge.rs`, `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |
| NFR-012 | Android debe conservar datos de exportación al recrear actividad. | Parcial: implementación presente, recreación no probada en dispositivo | `app/android/src/com/davandr/risuscompanion/RisusActivity.java` |

## Build y verificación

| ID | Comando/resultado | Estado |
|---|---|---|
| BUILD-001 | `cargo test --workspace` | Pasó, 62 tests |
| BUILD-002 | `cargo clippy --workspace --all-targets` | Pasó con advertencias existentes |
| BUILD-003 | `cargo fmt --all --check` | Pasó |
| BUILD-004 | `cargo check -p risus-companion-app --lib --target x86_64-linux-android` | Pasó |
| BUILD-005 | `scripts/Build-Android.ps1 -Target universal -Release` | Verificación anterior; no reejecutada en esta actualización |
| BUILD-006 | Exportación SAF en emulador, archivo completo | Verificado en emulador |
| BUILD-007 | Share SAF en emulador, chooser abierto | Verificado parcialmente |
| BUILD-008 | Flush al pausar/detener Android | No verificado; GAP-009 |
| BUILD-009 | Round trip exportar/importar en emulador | No verificado; parcial |

## Fuentes principales

- Workspace: `Cargo.toml`, `app/Cargo.toml`
- Dominio: `crates/risus-core/src/`
- Persistencia: `crates/risus-store/src/lib.rs`
- Estado y callbacks: `app/src/state.rs`, `app/src/callbacks.rs`
- Editor/borrador: `app/src/editor.rs`, `app/src/draft_saver.rs`
- Transferencia: `app/src/transfer.rs`, `app/src/platform/`
- Android: `app/src/android_bridge.rs`,
  `app/android/src/com/davandr/risuscompanion/RisusActivity.java`
- UI: `app/ui/main.slint`, `app/ui/theme.slint`,
  `app/ui/components/cliche_editor.slint`
- Pruebas: `app/src/tests.rs`, `crates/risus-core/src/*`,
  `crates/risus-store/tests/*`
