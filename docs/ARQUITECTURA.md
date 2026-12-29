# Arquitectura y estado actual

Este documento describe el comportamiento observado en el código actual. No
es un plan de desarrollo ni una promesa de futuras funciones.

## Sistema

Risus Companion es una aplicación local de escritorio y Android para crear,
consultar, editar, duplicar, eliminar, importar y exportar fichas de
personajes de *Risus: The Anything RPG*. Usa Rust, Slint y archivos JSON
locales; no tiene servidor, cuentas ni sincronización.

El workspace contiene tres crates:

| Crate | Responsabilidad |
|---|---|
| `risus-core` | Dominio, presupuestos, validación, tiradas d6 y avances. No conoce UI ni archivos. |
| `risus-store` | Contratos de persistencia, JSON, migraciones e importación/exportación. |
| `risus-companion-app` | Estado, callbacks Slint, navegación, edición, modelos, plataforma y puente Android. |

La dependencia principal es `app -> core/store`, `store -> core`, y
`core ->` ninguna de las otras capas.

## Organización de la app

Los módulos principales están en `app/src/`:

- `lib.rs`: arranque, ventana principal y despacho de eventos Android.
- `state.rs`: estado compartido y carga inicial.
- `callbacks.rs`: conexión de eventos Slint con funciones Rust.
- `navigation.rs`: tabla de navegación y comportamiento de Atrás.
- `editor.rs`: sesión de edición, validación y guardado.
- `draft_saver.rs`: debounce de 750 ms, flush y cancelación.
- `character_library.rs`: caché y operaciones CRUD sobre el store.
- `game_tools.rs`: dados temporales de escena.
- `advancement.rs`: tiradas y persistencia de avances.
- `settings.rs`: configuración global.
- `transfer.rs`: importación/exportación y nombres de archivo.
- `presentation.rs` y `messages.rs`: modelos y mensajes visibles.
- `platform/*`: selector de archivos de escritorio o Android.
- `android_bridge.rs`: JNI, cola de eventos y despacho al bucle Slint.

La UI se define en `app/ui/`; `main.slint` contiene la ventana y pantallas,
`theme.slint` contiene colores y tokens, y `components/cliche_editor.slint`
contiene el editor reutilizable.

## Estado y flujos

`AppState` vive en `Rc<RefCell<AppState>>` porque Slint usa callbacks en un
hilo de eventos. Conserva el repositorio, picker, borrador, caché, ficha
seleccionada, sesiones de editor/juego/avance, ajustes y `io_pending`.

`EditorSession` guarda `draft` y `baseline`; `is_dirty()` compara ambos.
Los cambios de edición actualizan el borrador en memoria y `DraftSaver`
programa una escritura diferida. El timer reporta errores a la ventana;
`flush()` conserva el pendiente si falla y permite reintentar. `cancel()`
descarta el pendiente.

El flujo típico es:

```text
callback Slint -> módulo de app -> AppState/core/store ->
actualización de caché/modelos -> pantalla
```

Las reglas de dominio no se implementan en Slint. Los callbacks usan
`risus-core`; el almacenamiento se delega a `risus-store`.

## Datos y persistencia

Las fichas se guardan como un JSON por UUID en `characters/<uuid>.json`.
El borrador está en `drafts/current.json` y los ajustes en `settings.json`.
En escritorio, el directorio viene de `directories::ProjectDirs`; en Android,
de `AndroidApp::internal_data_path()`.

`Character` incluye nombre, presupuesto de creación, clichés, Hooks, Tale,
Lucky Shots e historial de avances. `Character.schema_version` actual es 2.
La migración 1 -> 2 agrega `creation_budget` y `advancement_history` cuando
faltan. Versiones desconocidas se rechazan.

La validación de creación deriva los dados de creación desde el historial de
avances. Así, una ficha avanzada puede editarse y guardarse, pero un personaje
nuevo sigue sujeto al tope de cliché y al presupuesto. No se requiere una
migración adicional.

Las fichas y ajustes usan escritura temporal, `sync_all()` y rename. El
borrador usa la misma escritura atómica con durabilidad rápida.

## Funciones implementadas

- CRUD local, búsqueda por nombre o cliché, duplicación y confirmación de
  eliminación.
- Editor con presupuesto, validación, Hooks, Tale, clichés y Lucky Shots.
- Recuperación de un borrador global.
- Tiradas d6 y ajustes temporales de dados sin modificar la ficha guardada.
- Avances en cuatro modos: aventura, mitad de sesión, long-haul y cliché nuevo.
- Importación/exportación JSON, límite de 5 MiB y colisión de UUID.
- Configuración de presupuesto, tope de cliché, Hooks, modo GM y tema.
- Selector SAF en Android y diálogos nativos en escritorio.

Los detalles de reglas adoptadas están en `docs/SUPUESTOS.md` y las brechas
abiertas en `docs/PENDIENTES.md`.

## Errores y estados conocidos

- El timer de autoguardado muestra un error claro. Si `flush()` falla, el
  borrador pendiente se conserva para un reintento; un éxito posterior limpia
  el mensaje.
- El arranque continúa con datos disponibles si falla la lista, el borrador
  o los ajustes. Los errores se convierten en advertencias.
- `io_pending` evita operaciones de archivos simultáneas. Las rutas de
  escritorio limpian el estado en éxito, cancelación y error.
- Android exporta y comparte mediante SAF. Rust pasa los bytes completos a
  Java por JNI; Java escribe esos bytes al URI elegido y conserva el estado
  pendiente al recrear la actividad.
- La exportación SAF fue verificada en emulador: el destino quedó completo.
  El round trip import/export no se verificó. Share abrió el chooser de Android,
  pero no se verificó la entrega a una app destino.
- La conservación al recrear la actividad está implementada, pero no se probó
  en dispositivo.
- No hay prueba automatizada de interacción SAF ni de ciclo de vida Android.
- No hay consumo/reinicio de Lucky Shots conectado a una acción de juego.
- No hay resolución completa de combate, Número Objetivo ni aplicación de
  pérdidas de dados a la ficha.

## Android

`RisusActivity` extiende `NativeActivity`, usa `ACTION_OPEN_DOCUMENT` para
importar y `ACTION_CREATE_DOCUMENT` para exportar. Rust llama a Java mediante
JNI y recibe resultados por callbacks nativos.

La firma de exportación es `([BLjava/lang/String;Z)V`: bytes, nombre sugerido
y modo share. Java escribe los bytes al URI de SAF y devuelve éxito solo
después de `flush()`. `onSaveInstanceState()` conserva los bytes pendientes
y el modo share.

El puente mantiene una cola de eventos si el sink Slint todavía no está
conectado. El límite de 5 MiB se aplica tanto en Java como en Rust.

El manifiesto declara `minSdk = 24`, `targetSdk = 37`, orientación portrait
y `hasCode = true`. `scripts/Build-Android.ps1` compila ARM64, x86_64 o
universal, integra Java y puede firmar el APK.

## Build y verificación

Comandos desde la raíz:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
```

La app de escritorio se ejecuta con:

```powershell
cargo run -p risus-companion-app
```

Android requiere Android SDK, NDK, Java, `cargo-apk` y los targets
`aarch64-linux-android`/`x86_64-linux-android`. Los comandos completos están
en `README.md`.

El snapshot de código observado es el commit
`f2cde777f9d032d61c51c1f47b391aabc7b1cf0a` de la rama
`refactor/estructura`, con cambios locales pendientes en
`app/src/tests.rs` y `app/src/transfer.rs`. La documentación de este
directorio se actualizó contra ese estado.

## Fuentes principales

- Workspace y versiones: `Cargo.toml`, `app/Cargo.toml`.
- Dominio: `crates/risus-core/src/`.
- Persistencia: `crates/risus-store/src/lib.rs`.
- Estado y callbacks: `app/src/state.rs`, `app/src/callbacks.rs`.
- Editor/borrador: `app/src/editor.rs`, `app/src/draft_saver.rs`.
- Transferencia: `app/src/transfer.rs`, `app/src/platform/`.
- Android: `app/src/android_bridge.rs`,
  `app/android/src/com/davandr/risuscompanion/RisusActivity.java`.
- UI: `app/ui/main.slint`, `app/ui/theme.slint`,
  `app/ui/components/cliche_editor.slint`.
- Pruebas: `app/src/tests.rs`, `crates/*/src/*`, `crates/risus-store/tests/`.
