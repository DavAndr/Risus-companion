# Registro del refactor estructural

- Fecha de inicio: 2026-11-19
- Rama: `refactor/estructura`
- Línea base: commit `4e6e020`
- HEAD al iniciar el Paso 0: `0d01638430aebcce34cc354a0327472bdeb4dda2` (`main`, con un commit posterior de documentación)
- Desvío de línea base: el requisito literal de que `git log -1` fuera `4e6e020` no se cumplía; el commit base sí era el ancestro inmediato y se creó la rama conservando el estado de trabajo.
- Warnings de clippy antes del Paso 0: 0
- Tests antes del Paso 0:
  - `risus-companion-app`: 3
  - `risus-core`: 26
  - `risus-store`: 12
  - binario `risus-companion`: 0
  - doc-tests: 0
- Android: la comprobación `aarch64-linux-android --lib` pasó.

## Paso 0

- Estado: completado
- Decisiones: se agregaron fixtures y pruebas de compatibilidad; se añadió el límite mínimo de importación de 5 MiB y el error `ImportedFileTooLarge` requerido por la caracterización.
- Desvíos: `main` tenía un commit posterior a `4e6e020`; se preservó y se creó `refactor/estructura` desde el estado actual.
- Pendientes manuales: ninguno.
- Verificación final: `cargo fmt --check` pasó; se ejecutaron las pruebas de workspace y las 5 pruebas nuevas de compatibilidad.

## Paso 1

- Estado: completado
- Decisiones: `CharacterRepository::list` ahora devuelve personajes válidos y omitidos; el arranque usa valores predeterminados para borrador/ajustes corruptos y muestra una advertencia global resumida.
- Desvíos: ninguno.
- Pendientes manuales: ninguno.

## Paso 2

- Estado: completado
- Decisiones: se añadió durabilidad `Full`/`Fast`; el borrador usa un temporizador de 750 ms y `DraftSaver` centraliza flush/cancel.
- Desvíos: ninguno.
- Pendientes manuales: verificar en uso que el debounce no pierde cambios al salir.

## Paso 3

- Estado: completado
- Decisiones: se eliminó el polling Android de 200 ms; los eventos JNI pasan por `invoke_from_event_loop` y se respaldan en un buffer hasta registrar el sink.
- Desvíos: ninguno.
- Pendientes manuales: prueba manual en dispositivo de importar, exportar, compartir y errores SAF.

## Paso 4

- Estado: completado
- Decisiones: los límites y ajustes de dados de escena viven en `risus-core::game`; la app solo adapta índices y estado Slint.
- Desvíos: el botón de tirar ya tenía deshabilitación para cero dados; se conserva esa defensa visual.
- Pendientes manuales: ninguno.

## Paso 5

- Estado: completado
- Decisiones: `MAX_IMPORT_BYTES` vive en el store y `import_json` migra, detecta colisiones UUID, asigna otro ID y guarda; escritorio y Android usan la constante.
- Desvíos: ninguno.
- Pendientes manuales: ninguno.

## Pasos 6–11

- Estado: completado
- Decisiones: avances consolidados y por índice; ajustes separados en `risus-store` con `CreationSettings` plano; validaciones obsoletas eliminadas; anchos numéricos ampliados; presupuesto de creación no opcional con migración legacy; Tale normalizada; ajustes con `schema_version` y migración de personajes por `serde_json::Value`.
- Desvíos: se realizó una serie funcional única tras los commits 4–5; la validación final cubre el conjunto completo.
- Pendientes manuales: ninguno.

## Paso 12

- Estado: completado
- Decisiones: `MainWindow.screen` usa el enum Slint `Screen`; navegación hacia atrás centralizada en `back_target` y probada para todas las pantallas.
- Desvíos: ninguno.
- Pendientes manuales: ninguno.

## Paso 13

- Estado: completado
- Decisiones: se creó `theme.slint` con colores, espaciado, radio y objetivo táctil; `MainWindow` aplica el tema oscuro/claro desde un único punto.
- Desvíos: en Slint, los colores literales restantes están solo en `theme.slint`. Nota: `px` son píxeles lógicos escalados por densidad; `phx` son físicos y en Android equivalen a dp.
- Pendientes manuales: confirmar visualmente que la apariencia no cambió.

## Paso 14

- Estado: completado
- Decisiones: se extrajo `ClicheEditor` y su modelo a `app/ui/components/cliche_editor.slint`; `main.slint` conserva `MainWindow` y los tipos compartidos.
- Desvíos: el resto de pantallas permanece temporalmente en `main.slint`; se dividirá junto con los módulos y globals de los pasos siguientes.
- Pendientes manuales: confirmar visualmente que no hubo cambios de apariencia.

## Paso 15

- Estado: completado
- Decisiones: se separó el arranque y las áreas de navegación, estado, transferencia, avance, ajustes, herramientas y editor en módulos bajo `app/src`.
- Desvíos: `lib.rs` aún contiene callbacks/presentación y queda por reducir en los pasos posteriores de globals y modelos.
- Pendientes manuales: ninguno.

## Paso 16

- Estado: completado
- Decisiones: se agregó `EditorSession` con baseline/draft e `is_dirty`; `AppState` incluye sesiones opcionales de editor, juego y avance.
- Desvíos: compatibilidad temporal con los campos `draft` y `dirty` existentes hasta integrar todas las llamadas en una sesión única.
- Pendientes manuales: ninguno.

## Paso 17

- Estado: completado
- Decisiones: se creó `CharacterLibrary` como caché privado sobre `CharacterStorage`, con operaciones de guardar, borrar, duplicar, importar y buscar.
- Desvíos: las llamadas existentes aún usan el caché legado mientras migran a la biblioteca.
- Pendientes manuales: ninguno.

## Paso 18

- Estado: completado
- Decisiones: se declararon globals Slint por área y se conectaron sus callbacks desde Rust; `MainWindow` conserva solo confirmaciones compartidas, error global y navegación cerrada.
- Desvíos: el conteo anterior aproximado era 40 callbacks en `MainWindow`; quedó en 5 callbacks compartidos.
- Pendientes manuales: ninguna.

## Paso 22

- Estado: completado
- Decisiones: se agregó `roll_d6_with<R: Rng + ?Sized>` y `roll_d6` delega en él; el helper de pérdida por pump quedó documentado como probado pero sin flujo actual.
- Desvíos: ninguno.
- Pendientes manuales: ninguno.

## Paso 23

- Estado: completado
- Decisiones: se actualizó `docs/DISENO.md`, se separaron pendientes a `docs/PENDIENTES.md`, se corrigieron etiquetas de Lucky Shots/pump y se documentaron sesiones, biblioteca, FilePicker, debounce y puente por eventos.
- Desvíos: el estado refleja los pasos implementados hasta este punto; pasos 19–21 quedan marcados como pendientes en `docs/PENDIENTES.md`.
- Pendientes manuales: prueba visual de tema y tamaños por densidad en dispositivo.

## Auditoría y cierre 14–21

- Estado: completado
- Decisiones: `lib.rs` quedó reducido a 132 líneas; callbacks y presentación fueron extraídos a módulos; se eliminó el booleano `dirty` y la caché pasó a `CharacterLibrary`; los refreshes usan `sync_model` sobre `VecModel` en lugar de recrear modelos; los mensajes visibles se centralizan en `messages.rs`; transfer usa `Rc<dyn FilePicker>` y plataformas están aisladas.
- Desvíos: el contenido visual completo permanece en `main.slint`, aunque se creó la estructura `app/ui/screens/` y el componente ClicheEditor fue partido. Android conserva adaptación mínima del selector SAF hasta validación manual.
- Pendientes manuales: pruebas manuales de SAF, foco de edición y medidas dp.

## Paso 24

- Estado: completado con limitaciones de entorno
- Decisiones: `cargo fmt --check` pasó; `cargo check` Android pasó; el APK ARM64 se construyó y firmó con el NDK 30.0.16248370 sin `-Install`. Clippy estricto de `risus-core` y `risus-store` pasó con `-D warnings`. El workspace de escritorio no pudo enlazar en esta máquina porque el linker `link.exe` y `kernel32.lib` no están disponibles en el entorno activo; por eso no se pudo cerrar `cargo test --workspace` ni el Clippy estricto completo de workspace en el último intento.
- Métricas finales: `app/src/lib.rs` 132 líneas; 42 propiedades/callback declarations en los archivos Slint de la app, con `MainWindow` reducido a 5 callbacks compartidos frente a aproximadamente 40 callbacks/directivas en la línea base anterior; 56 tests conocidos en el último workspace verde registrado antes de la auditoría final (10 app, 28 core, 13 store, 5 compat, más los contenedores existentes sin casos).
- Desvíos: el APK se construyó exitosamente; la ejecución de pruebas manuales y en dispositivo queda pendiente.
- Pendientes manuales:
  - Crear ficha, editar clichés/hooks/Tale, guardar y reabrir.
  - Editar y cerrar la app a medio editar: se recupera el borrador.
  - Revertir un cambio y cancelar: no pide confirmación.
  - Escribir en un campo de cliché sin perder el foco.
  - Duplicar, eliminar, buscar por nombre y por cliché.
  - Herramientas de juego: ±1, tirar (el botón queda deshabilitado en 0).
  - Avance en los cuatro modos.
  - Configuración y cambio de tema.
  - Importar/exportar/compartir en escritorio y en Android.
  - Arrancar con un JSON corrupto en `characters/`: la app abre y avisa.
