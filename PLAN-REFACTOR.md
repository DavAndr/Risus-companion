# Plan de actualización: refactor estructural de Risus Companion

> Documento de instrucciones para un agente de código (GitHub Copilot en modo
> agente). Ejecutá los pasos **en orden, de forma autónoma**, sin pedir
> confirmaciones. Cuando una instrucción deje una decisión abierta, aplicá la
> opción conservadora indicada y registrala en `docs/REFACTOR-LOG.md`.

## 1. Objetivo y alcance

Mejorar la estructura, robustez y rendimiento de la aplicación **sin agregar
funciones nuevas** y sin cambiar el comportamiento observable para el usuario.
La base es la rama `main`, commit `4e6e020`, descrita en `docs/DISENO.md`.

**Fuera de alcance (no implementar):** Número Objetivo, combate, clichés
inapropiados, consumo/reinicio de Lucky Shots, traducciones a otros idiomas,
selector de idioma, ciclo de vida Android (rotación/suspensión), múltiples
borradores, campañas, sincronización, cuentas.

## 2. Reglas globales (valen para todos los pasos)

1. **Un paso = un commit** (o una serie de commits con el prefijo del paso).
   Formato: `refactor(paso-NN): descripción corta en español`.
2. **Compatibilidad de datos:** todo JSON existente (fichas v1 y v2, borrador,
   `settings.json`) debe seguir cargando. El JSON que se escribe para fichas
   válidas no cambia de forma (mismos nombres de campo y tipos) salvo que el
   paso lo indique explícitamente.lee 
3. **Comportamiento visual idéntico:** mismos textos en español, mismos
   colores, mismas dimensiones, misma navegación.
4. **Cada paso deja el repositorio en verde:** se ejecutan los comandos de la
   sección 4 al final de cada paso. No pases al siguiente con errores.
5. **Tests:** todo código movido conserva sus tests. Todo comportamiento nuevo
   de infraestructura (por ejemplo, tolerancia a archivos dañados) lleva tests
   nuevos. No borres tests existentes; solo adaptalos a nuevas firmas.
6. **Sin dependencias nuevas** salvo que el paso lo permita. No subas versiones
   de crates.
7. **Premisas marcadas “(verificar)”:** primero inspeccioná el código. Si la
   premisa no se cumple, anotalo en `docs/REFACTOR-LOG.md`, omití la parte
   afectada y continuá.
8. **Si un paso falla tras 3 intentos razonables:** deshacé sus cambios
   (`git restore .` o `git revert`), registrá el motivo en el log y continuá
   solo con los pasos que no dependan de él (ver tabla de dependencias).
9. **No toques** `plan.md`, `README.md` ni `scripts/Build-Android.ps1`, salvo
   lo indicado en el Paso 23.
10. Mantené los nombres públicos de `run`, `run_with_data_dir` y `android_main`.

## 3. Contexto mínimo del repositorio

```text
crates/risus-core/src/    lib.rs, character.rs, settings.rs, validation.rs, game.rs, advancement.rs
crates/risus-store/src/   lib.rs (traits, JsonCharacterRepository, migración, StoreError)
app/src/                  lib.rs (estado, callbacks, flujos), main.rs, android_bridge.rs
app/ui/main.slint         UI completa (pantallas 0..6 como enteros)
app/translations/es-AR.slint
docs/                     DISENO.md, REGLAS-FASE2.md, SUPUESTOS.md
```

Datos en disco: `characters/<uuid>.json`, `drafts/current.json`,
`settings.json`. La UI usa `Rc<dyn CharacterStorage>` y
`Rc<RefCell<AppState>>`. Dependencias: `risus-core` no conoce UI ni disco.

## 4. Comandos de verificación (PowerShell, desde la raíz)

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
# Solo si el target está instalado; si no, anotarlo en el log y seguir:
cargo check -p risus-companion-app --target aarch64-linux-android --lib
```

Criterio: sin errores de compilación, todos los tests pasan y **no aparecen
warnings de clippy nuevos** respecto de la línea base del Paso 0.

## 5. Mapa de pasos y dependencias

| Fase | Pasos | Tema |
|---|---|---|
| Base | 0 | Preparación y red de seguridad |
| A | 1–3 | Robustez y rendimiento |
| B | 4–11 | Dominio y persistencia (core/store) |
| C | 12–21 | Estructura de la app y de la UI |
| D | 22–24 | Detalles, documentación y verificación final |

Dependencias: 5 requiere 4. 7 requiere 0. 9 requiere 7. 10 requiere 9.
11 requiere 8 y 10. 15 requiere 12–14. 16–21 requieren 15. 17 requiere 16.
18 requiere 17. 21 requiere 3 y 15. 23 requiere todos los anteriores que se
hayan completado.

---

## Paso 0 — Preparación y red de seguridad

**Objetivo:** fijar una línea base y proteger la compatibilidad de datos.

1. Verificá `git log -1` = `4e6e020` en `main`. Creá la rama
   `refactor/estructura`.
2. Ejecutá los comandos de la sección 4. Anotá cuántos warnings de clippy
   existen (línea base) y la cantidad de tests por crate.
3. Creá `docs/REFACTOR-LOG.md` con: fecha, línea base, y una sección por paso
   (estado, decisiones, desvíos, pendientes manuales).
4. En `crates/risus-store/tests/fixtures/` creá fixtures JSON:
   `character_v1.json` (sin `advancement_history` ni `creation_budget`),
   `character_v2.json` (completo, con un registro de avance),
   `character_v2_null_budget.json` (`"creation_budget": null`),
   `settings.json` (formato plano actual con las cinco claves) y
   `draft.json`.
5. Creá `crates/risus-store/tests/compat.rs` con tests de caracterización:
   - cargar v1 y v2 produce el `Character` esperado (v1 queda con presupuesto 10 e historial vacío);
   - serializar `character_v2` y comparar como `serde_json::Value` con el fixture (mismas claves y valores);
   - `settings.json` carga y se reescribe con las mismas claves;
   - una versión de esquema desconocida devuelve `StoreError::UnsupportedSchemaVersion`;
   - la importación rechaza un archivo mayor a 5 MiB.
6. Si algún test de caracterización falla contra el código actual, corregí el
   **fixture** (no el código) y anotá la divergencia en el log.

**Aceptación:** tests nuevos en verde sobre el código sin refactor.

---

# Fase A — Robustez y rendimiento

## Paso 1 — Arranque tolerante a archivos dañados

**Problema:** un JSON corrupto (ficha, borrador o ajustes) puede impedir abrir
la app (verificar en `run_with_data_dir` y `JsonCharacterRepository`).

**Acciones:**
1. En `risus-store`, cambiá `CharacterRepository::list` para que devuelva un
   resultado con los personajes válidos y la lista de archivos omitidos:
   `CharacterListing { characters: Vec<Character>, skipped: Vec<SkippedFile> }`
   con `SkippedFile { file_name: String, error: StoreError }`. Solo falla con
   `Err` si no se puede leer el directorio. Los archivos que no son `.json` se
   siguen ignorando en silencio, como hoy. Los archivos omitidos **no se
   borran ni se modifican**.
2. En la app, extraé `load_initial_state(storage) -> (AppState, Vec<String>)`
   (advertencias). Si `load_draft` o `load_settings` fallan: usá `None` /
   `AppSettings::default()` y agregá una advertencia. No sobrescribas el
   archivo dañado hasta el siguiente guardado normal.
3. Mostrá las advertencias al iniciar en el banner global existente, con texto
   en español, p. ej. «Se omitieron N archivos que no se pudieron leer». Si hay
   varias, un solo mensaje resumido.
4. Actualizá todos los llamadores de `list`.

**Tests:** store: directorio con una ficha válida, una corrupta, una con
esquema desconocido y un `.txt` → devuelve 1 válida y 2 omitidas. App:
`load_initial_state` con ajustes corruptos devuelve valores por defecto y una
advertencia, y con borrador corrupto devuelve `None` y una advertencia.

**Aceptación:** la app inicia aunque haya archivos dañados; ninguna ficha
válida se pierde.

## Paso 2 — Autoguardado de borrador con debounce

**Problema:** cada edición escribe el borrador con `write_atomic` + `sync_all`
en el hilo de UI.

**Acciones:**
1. En el store, hacé que `write_atomic` reciba un modo de durabilidad:
   `Durability::Full` (con `sync_all`, para fichas y ajustes) y
   `Durability::Fast` (rename atómico sin `sync_all`, solo para el borrador).
2. En la app creá `DraftSaver` (módulo propio o sección de `lib.rs` si todavía
   no está partido) que:
   - al recibir un cambio marca el borrador como pendiente y reinicia un
     `slint::Timer` de un solo disparo de **750 ms**;
   - expone `flush()`, que escribe de inmediato si hay algo pendiente;
   - expone `cancel()`, que descarta lo pendiente (para cuando se borra el
     borrador).
3. Llamá a `flush()` en: Guardar, Cancelar (antes de mostrar la confirmación),
   salida del editor, `on_close_requested` y cierre de ventana. Llamá a
   `cancel()` antes de `delete_draft` (descartar o guardar con éxito), para que
   un temporizador pendiente no resucite un borrador borrado.
4. `persist_current_draft` se invoca solo desde `DraftSaver`.

**Tests:** con un `FakeStorage` que cuente llamadas a `save_draft`: N ediciones
seguidas no generan escrituras hasta `flush()`; `cancel()` + `flush()` no
escribe; tras `delete_draft` no hay escrituras posteriores. Probá la lógica de
estado de `DraftSaver` sin depender del event loop.

**Aceptación:** una ráfaga de ediciones produce una sola escritura; no hay
pérdida de borrador al navegar o cerrar.

## Paso 3 — Puente Android orientado a eventos (sin polling)

**Problema:** un `slint::Timer` de 200 ms drena una cola permanentemente.

**Acciones (verificar el diseño actual en `android_bridge.rs` y `lib.rs`):**
1. Eliminá el `Timer` de 200 ms y la cola consumida por polling.
2. Desde el hilo JNI, enviá cada `BridgeEvent` con
   `slint::invoke_from_event_loop`. El cierre debe ser `Send`: capturá solo el
   evento y, dentro, accedé al manejador mediante un `thread_local!` que la app
   registra en el hilo de UI (`android_bridge::set_event_sink(handler)`).
3. Para eventos que lleguen antes de registrar el manejador o antes de que el
   event loop esté listo, mantené un buffer mínimo (`Mutex<VecDeque<_>>`) que se
   vacía una vez al registrar el manejador. No debe quedar ningún
   temporizador periódico.
4. Los errores y fallas de SAF siguen llegando al banner global igual que hoy.

**Aceptación:** compila para escritorio y para
`aarch64-linux-android` (`cargo check`); `grep -n "Timer" app/src` no muestra
temporizadores periódicos del puente. Registrá en el log la prueba manual
pendiente en dispositivo (importar, exportar, compartir, error de SAF).

---

# Fase B — Dominio y persistencia

## Paso 4 — Lógica de dados de escena: de la app a `risus-core`

**Problema:** `adjust_game_cliche`, `next_game_dice` y `roll_selected_cliche`
(en `app/src/lib.rs`) contienen reglas de límites; la UI puede llegar a 0 dados
y `roll_d6` falla con `NoDice`.

**Acciones:**
1. En `risus-core/src/game.rs` agregá `pub const MIN_SCENE_DICE: u8 = 0;`,
   `pub const MAX_SCENE_DICE: u8 = u8::MAX;` y
   `pub fn adjust_scene_dice(current: u8, delta: i8) -> u8` con saturación
   dentro de esos límites (mismo comportamiento actual).
2. En la app, reemplazá la lógica local por esas funciones y dejá en la app
   solo la adaptación al estado y a Slint.
3. Deshabilitá el botón «Tirar» cuando los dados de escena sean 0 (propiedad
   booleana Slint en vez de mostrar un error). Mantené el manejo de
   `GameError::NoDice` como defensa.

**Tests:** en core, ajuste en los extremos (0 y 255) y deltas ±1; en la app,
conservá los tests existentes adaptados.

## Paso 5 — Política de importación: de la app al store

**Problema:** la resolución de colisión de UUID y el límite de 5 MiB están en
la app (y duplicados entre escritorio y Android).

**Acciones:**
1. En `risus-store` agregá `pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;`.
2. Hacé que `import_json` (o una función nueva de caso de uso en el store)
   reciba bytes o `&str`, verifique `MAX_IMPORT_BYTES`, migre, valide el
   esquema, asigne un `CharacterId` nuevo si el UUID ya existe y guarde,
   devolviendo el `Character` final.
3. Eliminá `import_character_json` de la app (o dejalo como delegación de una
   línea) y usá la constante en los límites de lectura de escritorio y del
   puente Android.

**Tests:** colisión de UUID asigna otro id; archivo de más de 5 MiB se rechaza;
JSON inválido y esquema desconocido devuelven el error correspondiente.

## Paso 6 — Consolidar reglas de avance y direccionar por índice

**Acciones:**
1. Mové a `advancement.rs` los helpers de avance que estén en
   `risus-core/src/lib.rs` (`advancement_roll_qualifies`, `cliche_advances`,
   etc.). `lib.rs` queda solo con `mod` y `pub use` (misma API pública).
2. (verificar) Si `apply_advancement` identifica el cliché por **nombre**,
   cambiá la frontera a **índice** (`cliche_index: usize`) para evitar
   ambigüedad con clichés de nombre duplicado. `AdvancementRecord.cliche_name`
   sigue guardando el nombre como instantánea; el JSON no cambia. La UI ya
   itera por índice. El error `ClicheNotFound` se conserva para índice fuera
   de rango.
3. La comprobación de nombre duplicado del cliché nuevo (`NewCliche`) no
   cambia.

**Tests:** avanzar el segundo de dos clichés con el mismo nombre modifica
solo ese; índice fuera de rango devuelve `ClicheNotFound`; todos los tests de
avance existentes siguen pasando.

## Paso 7 — Separar reglas y preferencias de UI en los ajustes

**Problema:** `AppSettings` (en `risus-core`) contiene `dark_theme` y repite
campos de `CreationSettings`.

**Acciones:**
1. En `risus-core/settings.rs` dejá solo `CreationSettings` con:
   `base_creation_dice`, `max_cliche_dice`, `max_hooks`, `gm_mode` (agregá
   `base_creation_dice` a esta estructura; mismos defaults 10, 4, 2, false y
   mismos rangos de validación).
2. Mové `AppSettings` a `risus-store` (o a la app si el trait
   `SettingsRepository` ya vive allí; verificar y elegir el crate que no
   introduzca dependencias circulares). Nueva forma:

   ```rust
   #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
   pub struct AppSettings {
       #[serde(flatten)]
       pub creation: CreationSettings,
       #[serde(default = "default_dark_theme")]
       pub dark_theme: bool,
   }
   ```

   El JSON en disco debe seguir siendo **plano** y con las mismas cinco claves.
3. Eliminá `AppSettings::creation_rules()`; los llamadores usan
   `settings.creation`.
4. Actualizá `docs/` solo en el Paso 23.

**Tests:** el test de compatibilidad del Paso 0 para `settings.json` sigue en
verde; los valores por defecto se mantienen; el rechazo de ajustes inválidos
sigue funcionando.

## Paso 8 — Quitar la verificación de esquema duplicada

**Acciones:**
1. Asegurate (verificar) de que todos los puntos de entrada de datos
   (`get`, `list`, `import`, carga del borrador) rechazan versiones
   desconocidas con `StoreError::UnsupportedSchemaVersion`.
2. Eliminá `ValidationCode::UnsupportedSchemaVersion` de `validation.rs`, su
   comprobación y su entrada en `Translations.validation-message`
   (`es-AR.slint`) y en cualquier `match` exhaustivo.

**Tests:** el borrador con esquema desconocido produce advertencia de arranque
(Paso 1) y no entra al editor; los tests de validación se ajustan sin ese
código.

## Paso 9 — Unificar anchos numéricos

**Acciones:**
1. En `risus-core`, pasá a `u32`: `base_creation_dice`, `max_hooks`,
   `lucky_shots_dice`, `creation_budget` (sigue `Option` hasta el Paso 10) y
   cualquier cantidad de presupuesto que aún sea `u16`. **Se mantienen** `u8`:
   `Cliche.dice`, `max_cliche_dice` y los dados de escena. El ensanchamiento es
   compatible hacia atrás con el JSON.
2. En la app, concentrá todas las conversiones hacia/desde `i32` de Slint en
   dos funciones (`to_slint(u32) -> i32` con saturación y
   `from_slint(i32) -> u32` con piso en 0) dentro de un único módulo o sección
   «convert». Reemplazá los helpers de saturación dispersos.
3. No cambies reglas ni rangos de validación.

**Tests:** conversiones en los bordes (negativos, `u32::MAX`); round-trip JSON
con valores mayores que `u16::MAX` en un campo (debe aceptarse, y la validación
decide el resto).

## Paso 10 — `creation_budget` no opcional y normalización de la Tale

**Acciones:**
1. Cambiá `Character.creation_budget` de `Option<u32>` a `u32`.
   `Character::new` pasa a recibir el presupuesto: `Character::new(name,
   creation_budget)`. La app le pasa `settings.creation.base_creation_dice`.
   Actualizá todos los llamadores y tests.
2. La deserialización debe aceptar un campo ausente **o `null`** y usar el valor
   legacy (10, `legacy_creation_budget`), con `deserialize_with` o equivalente.
   Se escribe siempre un número. El `schema_version` sigue en 2 porque el JSON
   válido no cambia de forma.
3. Eliminá `ValidationCode::MissingCreationBudget`, su comprobación y su texto
   en `es-AR.slint`.
4. Creá un único predicado de «vacío» para textos (usá el mismo criterio que ya
   emplea el cálculo de presupuesto; verificar si es `trim().is_empty()`) y
   `Character::normalize(&mut self)` que convierte `Some(vacío)` de `tale` a
   `None`. Llamalo en el store tras cargar/migrar/importar y antes de guardar.
   No elimines Hooks vacíos (siguen siendo advertencia).

**Tests:** fixture `character_v2_null_budget.json` carga con 10; `Tale`
`Some("")` y `Some("   ")` (según el predicado) se normalizan; el presupuesto
resultante no cambia respecto del comportamiento anterior.

## Paso 11 — Migración sobre `serde_json::Value`, versión en ajustes y `delete_draft`

**Acciones:**
1. Reemplazá `migrate_character` por una migración por pasos sobre
   `serde_json::Value`:
   `migrate(value) -> Result<Character, StoreError>` lee `schema_version`,
   aplica `v1_to_v2` (inserta `advancement_history: []` y
   `creation_budget: 10` si faltan o son `null`, fija `schema_version: 2`) y
   luego deserializa. Versión mayor que la actual o inválida →
   `UnsupportedSchemaVersion`. Conservá el comportamiento actual cuando falte
   `schema_version` (verificar y documentar cuál es).
2. Usá la misma migración al cargar el borrador y en la importación.
3. Agregá `schema_version: u32` a `settings.json` con `#[serde(default)]`
   (ausente = 1) y escribilo siempre. Una versión mayor se trata como error de
   ajustes, con el comportamiento tolerante del Paso 1.
4. `delete_draft(id)`: (verificar) si el parámetro `id` no se usa, eliminalo del
   trait; si se usa para no borrar el borrador de otra ficha, conservalo y
   documentalo con un comentario. Dejá un solo archivo `drafts/current.json`.

**Tests:** fixtures v1 y v2 migran igual que antes; un v3 inventado se rechaza;
ajustes sin `schema_version` cargan; el JSON de ajustes escrito incluye la
versión y conserva las cinco claves previas.

---

# Fase C — Estructura de la app y de la UI

## Paso 12 — `enum Screen` y navegación explícita

**Acciones:**
1. En Slint declarará `export enum Screen { list, editor, sheet, about,
   settings, tools, advancement }` y `MainWindow.screen` pasa a ser
   `Screen`. Reemplazá todos los enteros 0–6 en `.slint` y Rust (el código
   generado usa `Screen::List`, etc.). El orden coincide con 0–6 actual.
2. Extraé una función pura `back_target(screen, editor_dirty) -> BackAction`
   (por ejemplo `GoTo(Screen)`, `ConfirmDiscard`, `Exit`) que implemente la
   tabla de navegación de la sección 7.1 de `DISENO.md`, y usala desde
   `on_close_requested` y los botones de volver.

**Tests:** una prueba por cada fila de «atrás» del diagrama de navegación.

**Aceptación:** `grep` de `screen == [0-6]` / `set_screen(\d)` sin resultados.

## Paso 13 — Global `Theme`

**Acciones:**
1. Creá `export global Theme` con propiedades de color (mismos valores
   hexadecimales actuales, variantes oscuro/claro según `dark`), tamaños
   (`touch-target: 48px`, espaciados repetidos) y radios.
2. Reemplazá los colores y tamaños literales de los componentes por tokens de
   `Theme`. Rust actualiza `Theme.dark` y `Palette.color-scheme` en un único
   lugar (`apply_theme`).
3. Nota para el log y la documentación: en Slint, `px` son píxeles lógicos
   (escalados por la densidad) y `phx` son físicos; en Android equivalen a dp.

**Aceptación:** no quedan literales de color fuera de `theme.slint`
(`grep -E "#[0-9a-fA-F]{3,8}"` en `app/ui`, excepto ese archivo). La apariencia
no cambia.

## Paso 14 — Partir `main.slint`

**Acciones:**
1. Estructura: `app/ui/theme.slint`, `app/ui/components/*.slint` (tarjetas,
   ítems de cliché/hook/validación, botones, banner) y `app/ui/screens/*.slint`
   (una por pantalla). `main.slint` conserva `MainWindow`, los `export` de tipos
   y los imports. `build.rs` sigue compilando `ui/main.slint`.
2. Sin cambios de lógica ni de nombres de propiedades en este paso.

**Aceptación:** compila sin warnings de Slint; la app arranca; sin diferencias
visuales.

## Paso 15 — Partir `app/src/lib.rs` en módulos (solo mover código)

**Acciones:** crear módulos y mover, sin alterar la lógica:
`state`, `navigation`, `editor`, `game_tools`, `advancement`, `settings`,
`transfer` (importar/exportar/compartir), `presentation` (dominio → modelos
Slint y `convert`), `draft_saver`. `lib.rs` queda con `run`,
`run_with_data_dir`, `android_main` y `connect_callbacks`, que delega en
`modulo::connect(&ui, &state, &storage)`.

**Aceptación:** misma cantidad de tests y todos en verde; API pública de la
crate sin cambios; `lib.rs` con menos de ~250 líneas.

## Paso 16 — Subestados y detección de cambios real

**Acciones:**
1. Reorganizá `AppState` en sesiones opcionales:
   `editor: Option<EditorSession>`, `game: Option<GameSession>`,
   `advancement: Option<AdvancementSession>`, más `settings` y la selección.
   El estado de una pantalla solo existe mientras está activa.
2. `EditorSession { draft: Character, baseline: Character }` con
   `is_dirty() = draft != baseline`. Derivá `PartialEq` en `Character`,
   `Cliche`, `AdvancementRecord` y `AdvancementMode`. Para ficha nueva, la base
   es la ficha inicial (con presupuesto y cliché vacío). Elimina el booleano
   `dirty`.
3. Revertir un cambio deja el editor sin cambios (sin confirmación de
   descarte).

**Tests:** abrir editor → editar → revertir → no está sucio; editar → descartar
→ borrador borrado; guardar → baseline actualizada.

## Paso 17 — `CharacterLibrary` como único dueño del caché y del store

**Acciones:**
1. Creá `CharacterLibrary { storage: Rc<dyn CharacterStorage>, cache:
   Vec<Character> }` con `all()`, `get(id)`, `save`, `delete`, `duplicate`,
   `import` (usa el Paso 5) y `search(query)` (mueve la lógica de búsqueda por
   nombre o cliché sin cambiar su comportamiento).
2. El caché se vuelve privado. Ninguna otra parte llama a
   `CharacterRepository` directamente ni toca `AppState.characters`.
3. Un fallo del store no debe dejar el caché modificado a medias: actualizá el
   caché solo después de que la operación del store tenga éxito.

**Tests (con `FakeStorage`):** guardar actualiza el caché; fallo de guardado no
lo altera; borrar lo quita; duplicar crea un id nuevo; importar con colisión
asigna otro id; búsqueda por nombre y por cliché, sin distinguir mayúsculas
(si es el comportamiento actual).

## Paso 18 — Globals de Slint por área

**Problema:** `MainWindow` expone decenas de propiedades y callbacks.

**Acciones (un commit por área; compilar tras cada una):**
1. `ListLogic`, `EditorLogic`, `SheetLogic`, `GameLogic`, `AdvancementLogic`,
   `SettingsLogic`, `TransferLogic`. Cada una `export global` con las
   propiedades y callbacks que hoy están en `MainWindow` para esa área.
2. Cada módulo Rust conecta sus callbacks con `ui.global::<X>()` desde su
   `connect`.
3. `MainWindow` conserva solo `screen`, banner/error global, diálogos de
   confirmación compartidos y `close-requested`.

**Aceptación:** conteo de propiedades y callbacks de `MainWindow` antes y después
registrado en el log (debe bajar de forma clara); la app se comporta igual.

## Paso 19 — Modelos Slint actualizados en sitio

**Problema (verificar):** si cada edición reemplaza el `VecModel` completo, el
campo en edición puede perder foco o cursor.

**Acciones:**
1. Mantené un `Rc<VecModel<T>>` por lista (clichés, hooks, validación, lista de
   fichas, resultados de tirada, historial), asignado a la UI **una sola vez**.
2. Implementá `sync_model(&VecModel<T>, Vec<T>)`: si el largo coincide actualiza
   solo las filas distintas con `set_row_data`; si difiere, usa
   `push`/`remove`/`set_vec`.
3. Reemplazá los `set_xxx(ModelRc::new(...))` en los refrescos.

**Tests:** `sync_model` con mismo largo (no cambia filas iguales), con filas
agregadas y con filas quitadas. `VecModel` se prueba sin event loop.

**Pendiente manual (anotar en el log):** escribir en el nombre de un cliché
sin perder foco.

## Paso 20 — Mensajes centralizados

**Acciones:**
1. Creá `messages.rs` con un enum `UiMessage` (o funciones agrupadas) que
   contenga **todos** los textos de error, estado y confirmación hoy escritos
   como literales en Rust, con una sola función de texto en español rioplatense.
2. Mapeá errores de `risus-core`/`risus-store` a `UiMessage`
   (`impl From<&StoreError>`, etc.). La UI nunca muestra el `Display` crudo de
   un error de bajo nivel.
3. No agregues idiomas ni selector.

**Aceptación:** `grep -nE 'set_error\("|format!\("' app/src` sin literales
fuera de `messages.rs` (salvo logs `eprintln!`). Los textos visibles no cambian,
salvo los que hoy mostraban texto técnico de un error de bajo nivel; esos se
anotan en el log.

## Paso 21 — Abstracción de plataforma para archivos

**Acciones:**
1. Definí en `app/src/platform/mod.rs`:

   ```rust
   pub trait FilePicker {
       fn pick_import(&self, on_done: Box<dyn FnOnce(Result<PickedFile, PlatformError>)>);
       fn save_export(&self, suggested_name: &str, contents: Vec<u8>,
                      on_done: Box<dyn FnOnce(Result<(), PlatformError>)>);
       fn share(&self, suggested_name: &str, contents: Vec<u8>,
                on_done: Box<dyn FnOnce(Result<(), PlatformError>)>);
   }
   ```

   Los callbacks se ejecutan siempre en el hilo de UI.
2. `platform/desktop.rs`: implementación con `rfd` (puede ser bloqueante y
   llamar al callback enseguida). `platform/android.rs`: implementación con el
   puente JNI y el manejador de eventos del Paso 3. Mantené el mensaje actual de
   «compartir» en escritorio.
3. `transfer` usa `Rc<dyn FilePicker>` y no contiene `#[cfg]`. Las únicas
   bifurcaciones de plataforma quedan en `platform/` y en los puntos de entrada.

**Tests:** `FakePicker` que simula éxito, cancelación y error para importar y
exportar.

**Aceptación:** `grep -rn "cfg(target_os" app/src` solo muestra `platform/` y
los puntos de entrada.

---

# Fase D — Detalles, documentación y verificación

## Paso 22 — RNG inyectable y helper de pump

**Acciones:**
1. En `game.rs` agregá `roll_d6_with<R: Rng + ?Sized>(rng: &mut R, count)` y
   hacé que `roll_d6` la invoque con el RNG por defecto (respetando la API de
   la versión de `rand` instalada). Misma firma pública de `roll_d6`.
2. Documentá con un comentario que `Cliche::dice_lost_after_pump` está probado
   pero no lo usa ningún flujo actual. **No lo borres.**

**Tests:** con un RNG semilla fija, resultados reproducibles entre 1 y 6 y
cantidad correcta; cero dados devuelve `NoDice`.

## Paso 23 — Documentación

**Acciones en `docs/DISENO.md` (y archivos nuevos indicados):**
1. Actualizá: árbol de directorios (módulos, `ui/` partido, `platform/`),
   arquitectura (`CharacterLibrary`, sesiones de estado, globals Slint,
   `Theme`), ajustes (`CreationSettings` + `AppSettings` con versión),
   persistencia (arranque tolerante, debounce y `Durability`, migración sobre
   `Value`), Android (puente por eventos, sin polling), mensajes (`messages.rs`)
   y la referencia al commit.
2. Eliminá la repetición de ARM64/`targetSdk` 37 en las secciones 10.1 y 10.2
   (dejá la matriz una sola vez).
3. En la sección 14 corregí la etiqueta: los ítems de Lucky Shots sin flujo y
   de pump sin resolución van marcados como pendientes, no como implementados.
4. Mové la sección 16 (pendientes y preguntas abiertas) a
   `docs/PENDIENTES.md` y dejá un enlace desde `DISENO.md`.
5. En la pregunta abierta #6 anotá que, según la documentación de Slint, `px`
   son píxeles lógicos y equivalen a dp en Android; «pendiente de confirmar en
   dispositivo».
6. Mantené la tabla de ADR; agregá filas para: sesiones de estado,
   `CharacterLibrary`, `FilePicker`, debounce de borrador y puente por eventos.

## Paso 24 — Verificación final e informe

1. Ejecutá la sección 4 completa. Con el target Android disponible, ejecutá
   también `scripts/Build-Android.ps1` sin `-Install`; si el entorno no lo
   permite, anotalo.
2. Intentá `cargo clippy --workspace --all-targets -- -D warnings` si la línea
   base estaba limpia; si no, verificá que no haya warnings nuevos.
3. Completá `docs/REFACTOR-LOG.md` con: estado por paso (hecho / omitido /
   parcial), decisiones tomadas, comparación de métricas (líneas de
   `app/src/lib.rs`, propiedades/callbacks de `MainWindow`, cantidad de tests)
   y la lista de pendientes manuales.
4. Copiá al log esta **lista de pruebas manuales** para quien revise:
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
5. Hacé un último commit `docs: informe final del refactor` y no hagas merge a
   `main`: dejá la rama `refactor/estructura` lista para revisión.
