# Informe de investigación — Fase 1

Fecha: 2026-12-27

## Alcance y estado

Esta fase fue de investigación, sin cambios de código de producción. Se
agregaron pruebas de reproducción a los tests existentes:

- `crates/risus-core/src/validation.rs`: escenarios de personajes avanzados.
- `app/src/tests.rs`: ruta de guardado del editor y fallo de `flush()`.

No se eligió una regla ni se aplicó una corrección.

La rama y el commit de orientación fueron:

- Rama: `refactor/estructura`
- Commit: `3afefb5ae9c16ff405418b42a0cc54d46ef70042`
- Estado inicial: había cambios y borrados ajenos en el árbol. Se preservaron.

El archivo solicitado `ARQUITECTURA-SRS.md` no existe en el workspace. Se leyó
el archivo disponible `docs/ARQUITECTURA.md`, pero no se tomó como prueba de
comportamiento.

## Baseline de Phase 0

**OBSERVED**

- `cargo test --workspace`: pasó, 56 tests.
- `cargo clippy --workspace --all-targets`: pasó con 17 advertencias existentes
  `needless_borrows_for_generic_args`.
- `cargo fmt --all --check`: pasó.
- APK `x86_64-linux-android`: compiló al fijar
  `ANDROID_NDK_ROOT=C:\Users\david\AppData\Local\Android\Sdk\ndk\30.0.16248370`.
- Emulador disponible: `emulator-5554`, estado `device`.
- No había un dispositivo físico conectado.

## A. Personajes avanzados pueden quedar imposibles de guardar

### Verdict

**CONFIRMADO**

La sospecha es correcta en modo GM desactivado. El avance se persiste sin
validación, pero una edición posterior pasa por `validate_character()` y
aplica los límites de creación al estado actual.

### Evidence

**READ**

- `validate_character()` siempre revisa el límite de cliché y el presupuesto:
  `crates/risus-core/src/validation.rs:66-123`.
- `ClicheAboveCreationLimit` se genera si el dado actual supera
  `settings.max_cliche_dice`: `validation.rs:92-95`.
- `BudgetExceeded` se genera con el presupuesto actual:
  `validation.rs:115-119`.
- El modo GM convierte todos los errores en warnings:
  `validation.rs:55-61`.
- `save_draft()` valida y rechaza cualquier issue con severidad `Error`:
  `app/src/editor.rs:117-131`.
- El avance persiste directamente mediante `repository.save()` y
  `library.save()` sin llamar a `validate_character()`:
  `app/src/advancement.rs:169-188`.
- `apply_advancement()` modifica el cliché y agrega `AdvancementRecord`:
  `crates/risus-core/src/advancement.rs:45-86`.
- `advancement_history` guarda `cliche_name`, dados anteriores/nuevos y modo,
  pero no se usa para eximir validación:
  `crates/risus-core/src/character.rs:93-95`.
- El import no valida reglas: `CharacterLibrary.import()` delega a
  `repository.import_json()` y agrega el personaje al caché:
  `app/src/character_library.rs:50-55`.
- `JsonCharacterRepository.import_json()` guarda el personaje importado:
  `crates/risus-store/src/lib.rs:459-470`.
- La recuperación carga el borrador sin validar:
  `app/src/state.rs:72-78`.
- El duplicado conserva el estado actual y el historial:
  `crates/risus-core/src/character.rs:145-150`.

**OBSERVED**

Se agregó `advanced_characters_reproduce_creation_limit_validation()` en
`crates/risus-core/src/validation.rs:232-340`. El test pasó y cubrió:

- 4→5: errores `ClicheAboveCreationLimit` y `BudgetExceeded`.
- modo GM: ambos errores pasan a warnings.
- avance de cliché nuevo: presupuesto excedido.
- avance doble bomba: límite de creación excedido.
- varios avances consecutivos: 4→5→6 sigue siendo inválido.
- renombrar el cliché avanzado: sigue inválido.
- eliminar el cliché avanzado: deja de estar inválido, pero el historial
  conserva el nombre anterior.
- duplicado: sigue inválido.
- export/import en memoria: sigue inválido.
- personaje nuevo con dado 5: sigue rechazado.

Comando:

```text
cargo test -p risus-core advanced_characters_reproduce_creation_limit_validation
```

Resultado:

```text
test validation::tests::advanced_characters_reproduce_creation_limit_validation ... ok
```

Se agregó una prueba de la ruta real del editor:
`app/src/tests.rs:203-248`. Abrió el editor con un personaje avanzado,
cambió solo el nombre y llamó a `save_draft()`. La prueba pasó y confirmó que
la biblioteca no guarda el personaje.

Comando:

```text
cargo test -p risus-companion-app editor_save_path_rejects_name_only_edit_of_advanced_character
```

Resultado:

```text
test tests::editor_save_path_rejects_name_only_edit_of_advanced_character ... ok
```

### Root cause

Existe una única función de validación que mezcla:

1. reglas estructurales actuales (nombre, clichés, dados válidos);
2. límites de creación (`max_cliche_dice`);
3. presupuesto de creación actual.

No hay estado que indique “este personaje fue creado antes de la regla” ni
separación entre dados de creación y dados actuales. El avance no usa
`validate_character()`, por lo que puede guardar un estado que el editor luego
rechaza.

El modo GM no corrige el modelo: solo cambia la severidad de todos los errores
a warnings. Con GM activo, `save_draft()` permite guardar; con GM desactivado,
rechaza.

### Proposed fix

No elegir una regla todavía. Hay al menos dos diseños posibles.

#### Diseño 1: derivar dados de creación desde el historial

- Calcular dados de creación y presupuesto usado restando los avances
  registrados.
- Validar límites de creación con los dados derivados.
- Mantener el presupuesto actual para reglas de juego.

Ventajas:

- No necesita migración si el historial existente es suficiente.
- Los JSON actuales siguen cargando.

Riesgos:

- `advancement_history` guarda `cliche_name`, no un ID estable.
- Renombrar o eliminar un cliché hace ambiguo el emparejamiento.
- Nombres duplicados, cambios de nombre y registros antiguos hacen la
  reconstrucción frágil.
- El historial no guarda explícitamente si el avance fue de un cliché con
  `double_pump`; hay que inferirlo del estado actual.
- Eliminar un cliché avanzado puede hacer imposible determinar qué costo
  de creación debía quedar.

#### Diseño 2: guardar estado de creación separado

- Agregar a `Character` una instantánea de creación, por ejemplo
  `creation_cliches` y el presupuesto de creación usado.
- Validar límites contra esa instantánea y el estado actual contra reglas
  de juego.

Ventajas:

- Identidad estable y reconstrucción inequívoca.
- Renombrar/eliminar clichés no altera el estado de creación.
- Separación clara entre regla de creación y estado avanzado.

Riesgos:

- Requiere schema v3 y migración.
- Los JSON antiguos necesitan una migración derivada del historial.
- Si el historial no permite reconstruir de forma inequívoca, hay que elegir
  una política de compatibilidad o marcar datos ambiguos.
- Más superficie de datos y pruebas.

### Tests to add in Phase 2

- Mantener el test de reproducción, pero hacerlo fallar antes de la corrección.
- Probar el guardado real del editor con GM desactivado.
- Probar GM activo y desactivado.
- Probar 4→5, 5→6, cliché nuevo y doble bomba.
- Probar renombrar/eliminar un cliché avanzado.
- Probar duplicado e import/export.
- Probar JSON v1/v2 antiguos y JSON nuevo.
- Mantener un personaje nuevo por encima del límite como rechazo.

### Questions for approval

1. ¿Debe la validación de creación usar datos derivados del historial o una
   instantánea separada?
2. ¿Qué hacer con JSON antiguos cuya historia no permite emparejar un cliché
   renombrado/eliminado de forma inequívoca?
3. ¿Debe el modo GM seguir convirtiendo todos los errores a warnings, o solo
   los límites de creación?

## B. Android export puede no escribir el archivo

### Verdict

**CONFIRMADO por código; no reproducido en el dispositivo**

La ruta confirma el problema: Rust descarta los bytes, Java intenta abrir
una ruta que es solo el nombre sugerido y el callback de Rust informa éxito
antes del resultado del picker.

### Evidence

**READ**

- `AndroidFilePicker.save_export()` descarta `contents` y llama a
  `request_export(suggested_name, suggested_name, false)`:
  `app/src/platform/android.rs:16-26`.
- `AndroidFilePicker.share()` hace lo mismo con `share=true`:
  `platform/android.rs:29-39`.
- `request_export()` usa la firma JNI
  `(Ljava/lang/String;Ljava/lang/String;Z)V`:
  `app/src/android_bridge.rs:48-69`.
- Java declara `requestExport(String sourcePath, String fileName, boolean share)`:
  `app/android/src/com/davandr/risuscompanion/RisusActivity.java:39-51`.
- La firma coincide.
- Java guarda `sourcePath` en `pendingExportPath` y luego abre el SAF:
  `RisusActivity.java:39-51`.
- `handleExport()` intenta
  `new FileInputStream(new File(pendingExportPath))`:
  `RisusActivity.java:106-119`.
- El valor pasado por Rust es `suggested_name`, por ejemplo
  `Nombre.json`, no una ruta de archivo.
- No hay otro código que cree el archivo fuente. `AndroidFilePicker` descarta
  los bytes y Java no escribe ningún archivo temporal.
- `AndroidFilePicker` llama a `on_done(Ok(()))` inmediatamente después de
  `request_export()`:
  `platform/android.rs:23-24` y `36-37`.
- `transfer.rs` limpia `io_pending` y muestra estado en ese callback:
  `app/src/transfer.rs:75-102`.
- El evento Java posterior `nativeOnExport()` llega a
  `handle_android_bridge_event()`, que limpia `io_pending` y actualiza el
  estado: `app/src/lib.rs:99-118`.
- `nativeOnExport()` transforma status positivo en `Ok(())`:
  `app/src/android_bridge.rs:174-190`.
- El cancelamiento Java se convierte en `ExportCancelled`; el fallo se
  convierte en `Exported(Err(...))`: `android_bridge.rs:174-190`.
- `handleExport()` limpia el estado pendiente y devuelve éxito solo después
  de copiar y hacer `flush()`:
  `RisusActivity.java:106-119`.
- `shareDocument()` se ejecuta solo después de una copia exitosa:
  `RisusActivity.java:110-125`.

**INFERRED**

El destino SAF elegido termina vacío o inexistente en el caso normal:

- Java intenta abrir `new File("Nombre.json")`.
- Si el archivo no existe, `FileInputStream` falla.
- `handleExport()` captura el error y devuelve `nativeOnExport(-1, ...)`.
- `on_done(Ok(()))` ya informó éxito y limpió `io_pending` antes de ese
  resultado.

### io_pending and status

**READ**

- Export/share success: `AndroidFilePicker` hace `on_done(Ok(()))`
  inmediatamente. `transfer.rs` limpia `io_pending` y muestra “Guardé el
  JSON...” o “Se exportó...”. Después llega `Exported(Ok)` y el bridge vuelve
  a limpiar `io_pending` y muestra “La ficha se exportó correctamente.”.
- Cancel: si el Java picker devuelve cancelación, `ExportCancelled` limpia
  `io_pending` sin mostrar mensaje.
- Failure: `Exported(Err)` limpia `io_pending` y muestra el error.
- JNI request failure: `AndroidFilePicker` hace `on_done(Failure)` y
  `transfer.rs` limpia `io_pending` y muestra el error.

La consecuencia principal es que el éxito visible no implica que la copia
SAF haya terminado.

### Activity recreation

**READ**

`pendingExportPath` y `shareAfterExport` son campos de instancia:
`RisusActivity.java:20-21`. No hay `onSaveInstanceState`,
`onRestoreInstanceState`, `onPause` ni `onStop` en el archivo.

**INFERRED**

Si Android recrea la actividad mientras el picker está abierto:

- Los campos de instancia se pierden.
- `onActivityResult()` del nuevo objeto recibe el resultado.
- `pendingExportPath` es `null` y `shareAfterExport` es `false`.
- `new File(pendingExportPath)` falla y Java devuelve un error.
- El modo share no se conserva.

### Device reproduction

No se ejecutó la interacción SAF en el emulador. Se verificó que el APK
universal release se instala y abre, pero el flujo SAF requiere interacción
manual con el picker.

Pasos manuales exactos:

1. Instalar:
   `adb install -r target\android\risus-companion-universal-release.apk`.
2. Abrir la app y crear/importar una ficha con contenido conocido.
3. Abrir la ficha y tocar **Exportar**.
4. Elegir **Downloads**, aceptar el nombre sugerido y guardar.
5. Capturar:
   `adb logcat -c` y luego `adb logcat -d -t 200`.
6. Revisar el destino:
   `adb shell ls -l /sdcard/Download`.
   `adb shell wc -c /sdcard/Download/<nombre>.json`.
   `adb shell cat /sdcard/Download/<nombre>.json`.
7. Repetir con **Compartir**.
8. Repetir cancelando el SAF.
9. Rotar el emulador mientras el SAF está abierto y volver al resultado.

Resultado esperado del bug: el archivo falta o está vacío, y el log muestra
`FileNotFoundException`/`NullPointerException` al abrir `pendingExportPath`.

### Proposed fix

Archivos a cambiar:

- `app/src/platform/android.rs`
- `app/src/android_bridge.rs`
- `app/android/src/com/davandr/risuscompanion/RisusActivity.java`
- `app/src/transfer.rs`
- `app/src/lib.rs`

#### Opción 1: pasar bytes a Java

- Cambiar `requestExport` a `(byte[] contents, String fileName, boolean share)`.
- Java recibe los bytes y los escribe al destino.
- `AndroidFilePicker` ya no descarta `contents`.
- El callback `on_done` debe ocurrir solo desde `nativeOnExport`.

Ventajas:

- Cambio pequeño y no requiere archivo temporal.
- El flujo no depende de una ruta local.

Riesgos:

- El tamaño está limitado por el límite de importación, pero el array Java
  todavía puede ser costoso.
- La recreación de actividad pierde los bytes si no se persisten.
- `onSaveInstanceState` con byte[] puede exceder límites de Bundle.

#### Opción 2: escribir temporal en cache

- Rust escribe `contents` a un archivo privado de cache.
- Pasa la ruta al Java.
- Java lee ese archivo y lo copia al SAF.
- Borra el temporal después de copiar.

Ventajas:

- La ruta puede sobrevivir recreación si se guarda en estado persistido.
- Evita pasar un array grande por JNI.
- Permite cleanup explícito.

Riesgos:

- Necesita política de cleanup ante proceso muerto o error.
- El archivo temporal puede quedar huérfano si la actividad muere.
- Para share, el temporal se puede borrar después de copiar al destino SAF;
  no antes de que el chooser tenga oportunidad de leer el URI.
- Se necesita persistir el path/estado en `onSaveInstanceState`.

La opción temporal es preferible para recreación, pero requiere una política
de cleanup y persistencia explícitas.

### Tests to add in Phase 2

- Prueba de `AndroidFilePicker` con un puente falso que comprueba que
  `contents` llega al método Java.
- Prueba de firma JNI.
- Prueba de exportación Android real: archivo completo e importable.
- Prueba de share real.
- Cancelación y fallo que limpien `io_pending`.
- Éxito solo después de `nativeOnExport(1)`.
- Rotación/recreación durante el picker.
- Regresión desktop export/share.

### Questions for approval

1. ¿Prefiere pasar bytes por JNI o escribir un temporal de cache?
2. ¿Debe share conservar el URI SAF elegido o usar `FileProvider` con un
   archivo de cache?
3. ¿Qué plazo de cleanup acepta para temporales huérfanos?

## C. Errores de autoguardado pueden ser silenciosos

### Verdict

**CONFIRMADO**

El callback del timer ignora el error. Además, `flush()` elimina el borrador
pendiente antes de guardar; si el guardado falla, el borrador se pierde.

### Evidence

**READ**

- `mark_changed()` inicia un timer de 750 ms y el callback hace
  `let _ = repository.save_draft(&character)`:
  `app/src/draft_saver.rs:15-27`.
- `flush()` hace `pending.take()` antes de guardar:
  `draft_saver.rs:30-35`.
- `cancel()` elimina `pending` y para el timer:
  `draft_saver.rs:38-41`.
- `save_draft()` llama a `flush()` y muestra el error:
  `app/src/editor.rs:103-106`.
- Cancelar edición llama a `flush()` y muestra el error:
  `app/src/callbacks.rs:186-192`.
- Discard/cancelación llama a `cancel()`:
  `callbacks.rs:214`.
- Cerrar la ventana con confirmación llama a `flush()`:
  `callbacks.rs:570-576`.
- Salir llama a `flush()`:
  `callbacks.rs:579-584`.
- `persist_current_draft()` hace `mark_changed()` o `cancel()`:
  `app/src/editor.rs:161-171`.

**OBSERVED**

Se agregó `failed_draft_flush_drops_pending_save()` en `app/src/tests.rs:187-201`.
La prueba usa un repositorio falso que devuelve error en `save_draft()`.

Comando:

```text
cargo test -p risus-companion-app failed_draft_flush_drops_pending_save
```

Resultado:

```text
test tests::failed_draft_flush_drops_pending_save ... FAILED
assertion failed: saver.pending.is_some()
```

Esto reproduce que `flush()` elimina el pendiente antes de conocer el
resultado del guardado.

### Root cause

Hay dos problemas separados:

1. El callback del timer descarta el `Result` con `let _`, por lo que no
   actualiza `error_message`.
2. `flush()` hace `pending.take()` antes de guardar. Un error deja `pending`
   vacío y el borrador no puede reintentarse desde ese estado.

El timer callback no tiene acceso directo a `window` ni a `AppState`, por lo que
el error no se muestra. El callback debe recibir una forma segura de reportar
el error sin hacer un doble borrow de `RefCell`.

### Pending draft retry

**READ/OBSERVED**

- Timer failure: el callback ignora el error, pero `pending` permanece.
  Un `flush()` posterior puede reintentar.
- `flush()` failure: `pending.take()` elimina el pendiente; no queda retry.
- `cancel()` deliberately deletes pending.
- `save_draft()` and close flows propagate `flush()` error to UI, but the
  pending draft was already lost.

### Error message without RefCell double borrow

**INFERRED**

Una opción segura es:

1. Capturar `Weak<MainWindow>` en el timer.
2. Capturar un callback de error separado, no `AppState`.
3. En el timer, guardar primero y, si falla, invocar el callback.
4. El callback debe actualizar `error_message` directamente mediante el
   `Weak<MainWindow>`.
5. Para conservar/reintentar, el timer debe usar un estado pendiente compartido
   o devolver el carácter al `DraftSaver` después del fallo.

No se debe hacer:

```text
state.borrow_mut().draft_saver.flush()
```

desde dentro de un callback que ya mantiene un borrow mutable de `AppState`.
La solución debe bajar el borrow antes de actualizar la ventana, o usar un
callback que no tome `AppState`.

### Android pause/stop

**READ**

`RisusActivity.java` no overridea `onPause()` ni `onStop()`.
`app/src/lib.rs` no registra callbacks de ciclo de vida Android.
No hay ningún llamado a `flush()` al pausar/detener la app.

**INFERRED**

Al pausar o detener Android, el borrador pendiente no se hace flush
explícitamente. Solo puede quedar guardado por el timer de 750 ms o por una
acción de UI que llame a `flush()`.

Este punto se reporta solamente; no se corrige en esta fase.

### Proposed fix

Archivos a cambiar:

- `app/src/draft_saver.rs`
- `app/src/state.rs`
- `app/src/editor.rs`
- `app/src/callbacks.rs`
- `app/src/presentation.rs` o el módulo que centraliza mensajes

Diseño mínimo:

1. `flush()` debe conservar el pending si `save_draft()` falla.
2. El timer debe reportar el error mediante un callback weak a la ventana.
3. El timer debe evitar repetir el mismo mensaje de error en cada tick.
4. Después de un guardado exitoso, limpiar el pending.
5. Un guardado posterior exitoso debe limpiar el estado de error.

La política de retry debe quedar explícita:

- mantener el pending y reintentar en el siguiente cambio o flush;
- o usar un timer de retry con backoff.

No se recomienda un retry infinito sin mostrar el error.

### Tests to add in Phase 2

- Mantener el test que falla: un `flush()` fallido conserva pending.
- Un `flush()` posterior exitoso guarda el pendiente.
- El timer con repositorio falso muestra un único mensaje.
- Dos fallos consecutivos no repiten el mensaje indefinidamente.
- Un éxito posterior limpia el error.
- `cancel()` sigue descartando deliberadamente.
- `save_draft()` y close flows muestran el error sin perder el draft.

### Questions for approval

1. ¿Debe el retry ocurrir en el siguiente cambio/flush o con un timer propio?
2. ¿Debe el error permanecer visible hasta el próximo éxito o hasta que el
   usuario lo descarte?
3. ¿Debe el autoguardado fallido bloquear el cierre de la app?

## Resumen de hallazgos

| Problema | Verdict | Conclusión |
|---|---|---|
| A: personaje avanzado imposible de guardar | Confirmado | El avance se persiste sin validar; el editor sí valida. |
| B: export Android no escribe | Confirmado por código | Rust descarta bytes y Java abre el nombre sugerido como path. |
| C: errores de draft silenciosos | Confirmado | Timer ignora error; `flush()` pierde pending en fallo. |

No se aplicaron correcciones. La siguiente fase debe esperar aprobación
explícita antes de cambiar código de producción.
