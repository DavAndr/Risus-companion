# Diseño de Risus Companion

> Referencia técnica del estado del código en la rama `main`, commit `4e6e020`.
> Las etiquetas describen la implementación observada en ese commit, no una
> promesa de comportamiento futuro.

## Tabla de contenidos

1. [Visión general](#1-visión-general)
2. [Estado actual por fase](#2-estado-actual-por-fase)
3. [Arquitectura](#3-arquitectura)
4. [Modelo de dominio](#4-modelo-de-dominio)
5. [Reglas de Risus](#5-reglas-de-risus)
6. [Persistencia](#6-persistencia)
7. [Interfaz de usuario](#7-interfaz-de-usuario)
8. [Flujo de datos y estado](#8-flujo-de-datos-y-estado)
9. [Manejo de errores](#9-manejo-de-errores)
10. [Android](#10-android)
11. [Build, ejecución y herramientas](#11-build-ejecución-y-herramientas)
12. [Estrategia de pruebas](#12-estrategia-de-pruebas)
13. [Decisiones de diseño (ADR resumidas)](#13-decisiones-de-diseño-adr-resumidas)
14. [Supuestos y reglas ambiguas](#14-supuestos-y-reglas-ambiguas)
15. [Licencia y atribución](#15-licencia-y-atribución)
16. [Pendientes y preguntas abiertas](#16-pendientes-y-preguntas-abiertas)
17. [Glosario](#17-glosario)

## 1. Visión general

**[IMPLEMENTADO]** Risus Companion es una aplicación en Rust con interfaz
Slint, orientada a Android y ejecutable también en escritorio. Sirve para crear,
consultar, editar, duplicar y eliminar fichas de personajes de *Risus: The
Anything RPG*. Incluye herramientas sencillas para tirar dados, registrar
avances y transferir fichas JSON. La interfaz actual está en español
rioplatense. El crédito visible identifica *Risus: The Anything RPG © S. John
Ross*.

El público previsto son jugadores y directores de juego que quieren mantener
fichas portables sin depender de un servicio o una cuenta en línea. Las fichas
se guardan localmente; la integración Android de documentos permite importar,
exportar y compartir JSON.

**[IMPLEMENTADO]** El alcance verificable en el código comprende:

- Datos de personaje, clichés, herramientas, Hooks, Tale y Lucky Shots.
- Validación de creación, cálculo del presupuesto y configuración de reglas.
- CRUD local, duplicación, búsqueda por nombre de personaje o de cliché y
  recuperación de un borrador de edición.
- Tiradas aleatorias de d6 y ajustes temporales de dados por cliché.
- Registro de avances exitosos, importación/exportación JSON y selector SAF en
  Android.

**[PLANIFICADO]** No hay servicios remotos, sincronización entre dispositivos,
cuentas, multijugador, combate automatizado ni un motor integral de reglas de
Risus. Tampoco hay una pantalla o modelo separado para administrar campañas.
La edición de fichas no incluye un campo de descripción general.

## 2. Estado actual por fase

**[IMPLEMENTADO]** La rama actual es `main`. La secuencia de commits permite
inferir el cierre de las cuatro fases; no se encontró una marca formal de
release o tag.

| Fase | Descripción | Estado observado | Commit/rama inferidos |
|---|---|---|---|
| 0 | Workspace, esqueleto Slint y ejecución inicial | Implementada | `8184f79` (`Add Fase 0 Rust workspace and Slint app`) |
| 1 | Dominio, validación, persistencia y CRUD de fichas | Implementada; luego recibió correcciones | `0ff8bfd` (`Complete Phase 1 character management MVP`), `c73a858` (`arreglos fase 1`) |
| 2 | Herramientas de juego y configuración | Implementada | `ab548d6` (`Complete Phase 2 game tools and settings`) |
| 3 | Avance de personaje e importación/exportación JSON | Implementada | `4e6e020` (`Complete Phase 3 advancement and JSON import/export`), `main` |

**[PLANIFICADO]** El plan original describe estas fases como pasos de
desarrollo; en el HEAD observado no queda una fase completa pendiente. Las
funciones señaladas como ausentes en las secciones siguientes son brechas
concretas del alcance, no una afirmación de que haya un commit futuro para
resolverlas.

## 3. Arquitectura

### 3.1 Capas y dependencias

**[IMPLEMENTADO]** El workspace Cargo está compuesto por `risus-core`,
`risus-store` y `risus-companion-app`. El dominio no depende de la interfaz ni
del almacenamiento. La aplicación depende del dominio y del store; el store
depende del dominio para serializar y devolver `Character`.

```mermaid
flowchart TD
    UI["Slint UI<br/>app/ui/main.slint"]
    APP["risus-companion-app<br/>app/src/lib.rs"]
    STORE["risus-store<br/>JsonCharacterRepository"]
    CORE["risus-core<br/>dominio, reglas y validación"]
    FS["Archivos locales<br/>JSON"]
    ANDROID["Android<br/>android_main + SAF"]
    DESKTOP["Escritorio<br/>winit + diálogos nativos"]

    UI <--> APP
    APP --> CORE
    APP --> STORE
    STORE --> CORE
    STORE --> FS
    APP --> ANDROID
    APP --> DESKTOP
```

La regla arquitectónica es que la UI presenta y recoge datos, pero no define
reglas de dominio. El cálculo y validación están en `risus-core`. La UI invoca
esas funciones desde callbacks Rust; la persistencia se delega a traits
implementados por `risus-store`.

### 3.2 Responsabilidad de cada crate

| Crate | Responsabilidad implementada |
|---|---|
| `risus-core` | Tipos serializables de dominio, presupuestos, ajustes, validación, tiradas d6 y aplicación de avances. No tiene dependencias de UI o filesystem. |
| `risus-store` | Traits de almacenamiento e implementación `JsonCharacterRepository`; persistencia de fichas, borrador y configuración, migración de esquema, importación/exportación y errores de I/O. |
| `risus-companion-app` | `MainWindow`, estado de presentación, wiring de callbacks, navegación, adaptación de modelos Slint, diálogos de escritorio y puente Android. |

**[IMPLEMENTADO]** El manifiesto de workspace fija edition `2024`,
`resolver = "3"`, Rust mínimo `1.92`, versión `0.1.0` y
`LicenseRef-Proprietary`. `risus-core` usa `serde`, `rand`, `thiserror` y
`uuid`; `risus-store` usa `serde_json`, `thiserror` y `uuid`; la app usa
`slint`, `directories` y, según target, `rfd` o `jni`.

### 3.3 Árbol de directorios

**[IMPLEMENTADO]** Árbol de fuentes relevante (se omiten `target/`, archivos
generados y `Cargo.lock`):

```text
.
├── Cargo.toml                         # Workspace y metadatos comunes
├── README.md                          # Requisitos y comandos operativos
├── plan.md                            # Plan original por fases
├── app/
│   ├── Cargo.toml                     # Binario/lib, Slint y metadata Android
│   ├── build.rs                       # Compila ui/main.slint
│   ├── android/src/com/davandr/risuscompanion/
│   │   └── RisusActivity.java         # NativeActivity y selector SAF
│   ├── src/
│   │   ├── lib.rs                     # Estado de app, callbacks y flujos
│   │   ├── main.rs                    # Entrada de escritorio
│   │   └── android_bridge.rs          # Puente JNI y cola de eventos SAF
│   ├── translations/es-AR.slint       # Textos y mensajes de validación
│   └── ui/main.slint                  # Componentes, pantallas y callbacks
├── crates/
│   ├── risus-core/
│   │   └── src/
│   │       ├── lib.rs                 # API pública y helper de avance
│   │       ├── character.rs           # Ficha, cliché, presupuesto e historial
│   │       ├── settings.rs            # AppSettings
│   │       ├── validation.rs          # Validación y severidades
│   │       ├── game.rs                # Tiradas d6
│   │       └── advancement.rs         # Reglas y mutación de avances
│   └── risus-store/
│       └── src/lib.rs                 # Traits, JSON, migración y StoreError
├── docs/
│   ├── DISENO.md                      # Este documento
│   ├── REGLAS-FASE2.md                # Decisiones de herramientas de juego
│   └── SUPUESTOS.md                   # Interpretaciones de reglas
└── scripts/Build-Android.ps1          # Construcción, integración y firma APK
```

## 4. Modelo de dominio

### 4.1 Entidades y relaciones

**[IMPLEMENTADO]** Los tipos están definidos principalmente en
[`character.rs`](../crates/risus-core/src/character.rs), con reglas de avance
en [`advancement.rs`](../crates/risus-core/src/advancement.rs) y ajustes en
[`settings.rs`](../crates/risus-core/src/settings.rs).

```mermaid
classDiagram
    class Character {
        +CharacterId id
        +u32 schema_version
        +String name
        +Option~u16~ creation_budget
        +Vec~Cliche~ cliches
        +Vec~String~ hooks
        +Option~String~ tale
        +u16 lucky_shots_dice
        +u32 lucky_shots_used
        +Vec~AdvancementRecord~ advancement_history
        +budget() RuleBudget
        +lucky_shots_total() u32
        +duplicate() Character
    }
    class CharacterId {
        +Uuid
        +new() CharacterId
        +parse(value) Result
    }
    class Cliche {
        +String name
        +u8 dice
        +bool double_pump
        +String tools
        +creation_cost() u32
        +display_name() String
        +dice_lost_after_pump(pump_dice) u8
    }
    class AdvancementRecord {
        +String adventure
        +String cliche_name
        +u8 previous_dice
        +u8 new_dice
        +Vec~u8~ results
        +AdvancementMode mode
    }
    class AdvancementMode {
        <<enumeration>>
        Adventure
        MidSession
        LongHaul
        NewCliche
    }
    class AppSettings {
        +u16 base_creation_dice
        +u8 max_cliche_dice
        +u16 max_hooks
        +bool gm_mode
        +bool dark_theme
    }
    class CreationSettings {
        +u8 max_cliche_dice
        +u16 max_hooks
        +bool gm_mode
    }
    class RuleBudget {
        +u32 total
        +u32 spent
        +remaining() u32
        +is_exceeded() bool
    }
    Character "1" *-- "0..*" Cliche
    Character "1" *-- "0..*" AdvancementRecord
    AdvancementRecord --> AdvancementMode
    Character --> CharacterId
    Character ..> RuleBudget : calcula
    AppSettings ..> CreationSettings : creation_rules()
```

`CharacterId` envuelve un UUID y se serializa transparentemente. `Cliche.dice`
es `u8`; el rango permanente permitido se valida entre 1 y 6. El modo de
visualización es `Nombre (n)` o `Nombre [n]` cuando `double_pump` está activo.
`tools` es texto libre, no una entidad independiente.

### 4.2 Invariantes y estado no persistente

**[IMPLEMENTADO]**

- `Character::new` crea un UUID nuevo, usa
  `CHARACTER_SCHEMA_VERSION = 2` y deja `creation_budget` en `None`; no asigna
  automáticamente el presupuesto global.
- El callback `on_create_character` de la app establece el presupuesto base
  desde `AppSettings` y agrega un cliché vacío inicial.
- Un Hook no vacío suma un dado; una Tale no vacía suma uno. Los Hooks vacíos
  no suman, aunque se informan como advertencia.
- `Cliche::creation_cost` duplica el costo si `double_pump` está activo.
- `Character::budget` calcula el gasto de clichés más dados comprados para
  Lucky Shots, y total base más bonus de Hooks y Tale.
- `AdvancementRecord` conserva los avances exitosos con resultados y modo. No
  se guarda el historial de intentos fallidos.
- `AppSettings` contiene la configuración general. `CreationSettings` es la
  porción de reglas que consume la validación; no incluye presupuesto base ni
  tema.

**[IMPLEMENTADO]** Los dados temporales de las herramientas de juego están en
`AppState.game_dice`, no en `Character`; por lo tanto los ajustes de +1/−1 no
modifican la ficha guardada. El estado de la UI también conserva en memoria el
personaje seleccionado, los cambios del editor y el estado temporal de
avance/selección.

## 5. Reglas de Risus

**[SUPUESTO]** El plan del proyecto identifica como fuente *Risus: The
Anything RPG*, v2.01, de S. John Ross. `plan.md`, `docs/SUPUESTOS.md` y
`docs/REGLAS-FASE2.md` contienen las interpretaciones del proyecto, pero no
citan páginas ni secciones del texto de reglas. La columna “base indicada”
resume el contexto del proyecto; no pretende ser una cita textual.

| Regla | Base indicada en el proyecto | Implementación y estado |
|---|---|---|
| Clichés como rangos de d6, rango 1–6 y Tools of the Trade | `plan.md`: cliché con nombre, dados y herramientas libres. | **[IMPLEMENTADO]** `Cliche` en [`character.rs`](../crates/risus-core/src/character.rs); el rango 1–6 se verifica en `validate_character` de [`validation.rs`](../crates/risus-core/src/validation.rs). |
| Presupuesto base de creación (por defecto 10) | Regla de creación resumida en `plan.md`; configuración prevista en `docs/REGLAS-FASE2.md`. | **[IMPLEMENTADO]** `AppSettings::default()` fija 10; cada ficha guarda su propio `creation_budget`. La app asigna el default al iniciar una ficha nueva. `Character::new` por sí solo no lo hace. |
| Tope de creación por cliché, por defecto 4 | `plan.md` y `docs/SUPUESTOS.md`; configurable por el GM. | **[IMPLEMENTADO]** `max_cliche_dice` tiene default 4 y rango de configuración 1–6. `validate_character` informa `ClicheAboveCreationLimit`. |
| Bonus por Hooks y Tale | `docs/SUPUESTOS.md`: Hook no vacío +1; Tale no vacía +1. | **[IMPLEMENTADO]** `Character::budget`; el tope de Hooks es configurable y default 2. |
| Double-pump cuesta doble al crear; tope aplica al rango | `docs/SUPUESTOS.md`. | **[IMPLEMENTADO]** `creation_cost` duplica el gasto y la validación compara el rango, no el costo, con el tope. Es posible que un cliché [5] cueste 10 y a la vez exceda el tope normal 4. |
| Lucky Shots: un dado comprado da 3 usos | `plan.md` y `docs/SUPUESTOS.md`. | **[IMPLEMENTADO]** `lucky_shots_total` calcula 3 por dado comprado y el gasto de compra entra en el presupuesto. **[PLANIFICADO]** No hay acción implementada para consumir un uso, sumar el dado a una tirada o reiniciar usos entre sesiones; `lucky_shots_used` se valida y muestra, pero el código actual no lo incrementa durante el juego. |
| Errores y advertencias de validación | Ejemplos y modo GM especificados en `plan.md`. | **[IMPLEMENTADO]** `Severity`, `ValidationCode`, `ValidationIssue` y `validate_character` en [`validation.rs`](../crates/risus-core/src/validation.rs). El modo GM rebaja errores de reglas a advertencias; advertencias preexistentes (p. ej. cliché duplicado) siguen siendo advertencias. |
| Tirada de dados d6 | Herramienta de dados descrita en `plan.md` y `docs/REGLAS-FASE2.md`. | **[IMPLEMENTADO]** `roll_d6` en [`game.rs`](../crates/risus-core/src/game.rs) genera la cantidad solicitada de resultados 1–6 y devuelve `GameError::NoDice` para cero. La app muestra resultados y suma. |
| Ajustes temporales de dados por cliché | `docs/REGLAS-FASE2.md`: botones −1/+1 sin cambiar la ficha. | **[IMPLEMENTADO]** `adjust_game_cliche`, `next_game_dice` y `roll_selected_cliche` en `app/src/lib.rs`; el estado es temporal y `u8` permite de 0 a 255 dados para la escena. |
| Número Objetivo | Se solicita en el alcance de herramientas del juego; no está definido en los documentos de reglas del repo. | **[PLANIFICADO]** No hay tipo, parámetro, cálculo ni comparación de resultados con un Número Objetivo en `risus-core` o en la UI. |
| Pump y pérdida de dados; double-pump | `plan.md` y `docs/SUPUESTOS.md`: con double-pump, la pérdida es la mitad del impulso, redondeada hacia arriba. | **[IMPLEMENTADO PARCIALMENTE]** `Cliche::dice_lost_after_pump` implementa pérdida normal igual al impulso y double-pump como techo de la mitad. `creation_cost` implementa el costo doble. **[PLANIFICADO]** No hay resolución de conflicto, transición de estado de combate, ni interfaz que aplique esta pérdida a un personaje. |
| Cliché inapropiado y derrota en combate | Aparecen en el alcance solicitado, pero no se especifica una política en los documentos existentes. | **[PLANIFICADO]** No hay clasificación de clichés aplicables, resolución de derrota, eliminación/penalidad ni flujo de combate. |
| Avance: todos los dados deben salir pares; máximo 6 | `plan.md` y `docs/SUPUESTOS.md`. | **[IMPLEMENTADO]** `advancement_roll_qualifies`, `cliche_advances` y `apply_advancement` verifican resultados d6 pares; se requieren tantos resultados como dados permanentes del cliché. El avance de un cliché existente no supera 6. |
| Modos de avance | `docs/SUPUESTOS.md`: aventura, salto a mitad de partida, long-haul y nuevo cliché. | **[IMPLEMENTADO]** `AdvancementMode` enumera los cuatro modos; long-haul limita la selección a un cliché en la UI. `MidSession` usa la misma tirada inmediata que `Adventure`. En `NewCliche`, el cliché desafiado no sube y se crea uno nuevo en rango 1. |

Los códigos actuales de validación incluyen `EmptyName`, `NoCliches`,
`EmptyClicheName`, `ClicheDiceOutOfRange`,
`ClicheAboveCreationLimit`, `EmptyHook`, `TooManyHooks`, `BudgetExceeded`,
`UnspentBudget`, `MissingCreationBudget`, `DuplicateCliche`,
`LuckyShotsUsageExceeded` y `UnsupportedSchemaVersion`.

## 6. Persistencia

### 6.1 Repositorios y archivos

**[IMPLEMENTADO]** En [`crates/risus-store/src/lib.rs`](../crates/risus-store/src/lib.rs)
están `CharacterRepository`, `DraftRepository`, `SettingsRepository` y el trait
compuesto `CharacterStorage`. `JsonCharacterRepository` implementa los tres;
la UI recibe un `Rc<dyn CharacterStorage>`.

El almacenamiento local de producción organiza los datos así:

```text
<directorio-de-datos>/
├── characters/<uuid>.json
├── drafts/current.json
└── settings.json
```

En escritorio, `run()` usa `directories::ProjectDirs::from("com", "DavAndr",
"Risus Companion").data_local_dir()`. En Android, `android_main` usa
`AndroidApp::internal_data_path()`. La ruta concreta queda a cargo de cada
plataforma.

`CharacterRepository` ofrece `list`, `get`, `save`, `delete`, `export_json` e
`import_json`. Las fichas están separadas, un archivo JSON por UUID. Los ajustes
y el borrador se guardan en archivos independientes.

### 6.2 Esquema de ficha

**[IMPLEMENTADO]** `CHARACTER_SCHEMA_VERSION` vale `2`. Los campos JSON
corresponden a `Character`, `Cliche`, `AdvancementRecord` y
`AdvancementMode`. Este ejemplo representa el personaje de prueba Grolfnar
Vainsson con un UUID de ejemplo; los valores y forma de los campos siguen los
tipos serializados actuales:

```json
{
  "id": "00000000-0000-4000-8000-000000000001",
  "schema_version": 2,
  "name": "Grolfnar Vainsson",
  "creation_budget": 10,
  "cliches": [
    { "name": "Vikingo", "dice": 4, "double_pump": false, "tools": "" },
    { "name": "Apostador", "dice": 3, "double_pump": false, "tools": "" },
    { "name": "Mujeriego", "dice": 2, "double_pump": false, "tools": "" },
    { "name": "Poeta", "dice": 1, "double_pump": false, "tools": "" }
  ],
  "hooks": [],
  "tale": null,
  "lucky_shots_dice": 0,
  "lucky_shots_used": 0,
  "advancement_history": []
}
```

`AdvancementMode` se serializa en `snake_case`: `adventure`,
`mid_session`, `long_haul` y `new_cliche`. La configuración no tiene un campo
de versión de esquema propio.

### 6.3 Migración y escritura

**[IMPLEMENTADO]** `migrate_character` acepta esquema 1 y lo actualiza en
memoria a 2; el atributo `#[serde(default)]` inicializa
`advancement_history` vacío. Si falta `creation_budget`, su valor legacy queda
en 10 mediante `legacy_creation_budget`. Una versión desconocida produce
`StoreError::UnsupportedSchemaVersion`. Leer o importar no reescribe por sí
mismo el archivo original; una escritura posterior guarda el objeto ya
migrado.

`write_atomic` escribe en un archivo temporal único en el mismo directorio,
ejecuta `write_all` y `sync_all`, cierra el archivo y renombra el temporal al
destino. Ante error, intenta borrar el temporal y devuelve `StoreError::AtomicWrite`.
Este mecanismo evita exponer un JSON parcialmente escrito como destino final;
no implementa bloqueo entre procesos ni sincronización explícita del directorio.

**[IMPLEMENTADO]** En importación, si el UUID ya existe en la lista cargada,
`import_character_json` asigna otro `CharacterId` antes de guardar. La lectura
de archivos importados está limitada a 5 MiB tanto en escritorio como en el
puente Android.

## 7. Interfaz de usuario

### 7.1 Navegación

**[IMPLEMENTADO]** `MainWindow.screen` usa estos identificadores: lista `0`,
editor `1`, ficha `2`, acerca de `3`, configuración `4`, herramientas `5` y
avance `6`.

```mermaid
flowchart TD
    LISTA["Lista (0)"]
    EDITOR["Editor (1)"]
    FICHA["Vista de ficha (2)"]
    ACERCA["Acerca de / Créditos (3)"]
    CONFIG["Configuración (4)"]
    JUEGO["Herramientas de juego (5)"]
    AVANCE["Avance (6)"]

    LISTA -->|Nuevo| EDITOR
    LISTA -->|Abrir| FICHA
    LISTA -->|Configuración| CONFIG
    LISTA -->|Acerca de| ACERCA
    EDITOR -->|Guardar| LISTA
    EDITOR -->|Cancelar / Atrás| LISTA
    FICHA -->|Editar| EDITOR
    FICHA -->|Volver| LISTA
    FICHA -->|Herramientas| JUEGO
    FICHA -->|Avance| AVANCE
    FICHA -->|Exportar / Compartir| FICHA
    CONFIG -->|Guardar / Volver| LISTA
    ACERCA -->|Volver| LISTA
    JUEGO -->|Atrás| FICHA
    AVANCE -->|Volver| FICHA
    LISTA -->|Importar JSON| LISTA
```

### 7.2 Pantallas, acciones y estados

**[IMPLEMENTADO]** La vista está definida en
[`app/ui/main.slint`](../app/ui/main.slint); la conexión con dominio y
almacenamiento se hace desde `app/src/lib.rs`.

| Pantalla | Propósito, componentes y acciones | Estado vacío/error y operaciones invocadas |
|---|---|---|
| Lista | Búsqueda por nombre de ficha o cliché, tarjetas, abrir, duplicar, eliminar con confirmación, crear, importar, acceso a configuración y créditos. | Muestra `empty-list` si no hay fichas. No tiene estado de carga. El error operativo aparece en el banner global. Llama a `refresh_character_list`, `create-character`, `open_character_view`, `duplicate_character`, `delete_character` o `import_character_json`; el guardado/eliminado usa `CharacterStorage`. |
| Editor | Campos de nombre, Tale, Hooks, clichés (nombre, dados, double-pump, herramientas, orden y eliminación), Lucky Shots, presupuesto y avisos. Guardar/Cancelar; advertencia de salida sin guardar. | No hay spinner ni estado de carga. `refresh_editor_feedback` muestra validaciones y presupuesto. `save_draft` llama `validate_character` y luego `CharacterStorage::save`; al editar, cada cambio persistido actualiza el borrador mediante `persist_current_draft`. |
| Vista de ficha | Presenta clichés, herramientas, Hooks, Tale, Lucky Shots; accesos a juego, avance, exportar, compartir, editar, duplicar y borrar. | Si algún dato opcional está vacío, muestra textos “sin …”. Error y confirmación de borrado son globales. Carga desde `AppState.characters`; para exportar usa `export_json`; para editar copia la ficha al borrador. |
| Configuración | Dados base para fichas nuevas, máximo de dados por cliché, máximo de Hooks, modo GM y tema claro/oscuro. | No hay estado de carga. Errores de parseo/rango o persistencia se muestran en el banner. `save_settings` construye `AppSettings` y llama `SettingsRepository::save_settings`. |
| Acerca de / Créditos | Crédito a Risus y aviso de uso privado/no comercial, con botón de volver. | No requiere datos del store; no tiene estados de carga/error específicos. |
| Herramientas de juego | Selección de cliché, cantidad temporal de dados, controles −1/+1 y resultado/suma de la tirada. | Muestra `no-cliches` si la ficha no contiene clichés; el resultado solo aparece después de tirar. Llama a `roll_d6`; no guarda ajustes temporales. |
| Avance | Selección de modo, aventura opcional, clichés desafiados, tirar por un cliché, nombre para cliché nuevo e historial. | Muestra historial vacío si no hay registros; resultados y errores se ven junto al cliché o en el banner. Llama a `roll_d6`, `apply_advancement` y guarda la ficha actualizada. |

No existe una pantalla de carga explícita. La lectura inicial del repositorio se
hace sincrónicamente antes de presentar la ventana; un error inicial se propaga
hacia `run()` y termina informado por el punto de entrada, en vez de mostrarse
como estado de carga de una pantalla.

### 7.3 Integración Slint, traducciones, tema y accesibilidad

**[IMPLEMENTADO]** `build.rs` compila `ui/main.slint`; `slint::include_modules!`
incluye el código generado. `MainWindow` declara propiedades `in-out` para
pantalla, listas/modelos, campos y resultados, y callbacks para acciones. Rust
conecta callbacks en `connect_callbacks`, guarda el estado en `AppState` con
`Rc<RefCell<_>>` y actualiza modelos Slint con `ModelRc`/`VecModel`.
`CharacterCard`, `ClicheItem`, `HookItem`, `ValidationItem`,
`GameClicheItem` y los tipos de avance son estructuras de presentación Slint,
no tipos de dominio.

Los textos traducibles están mayormente externalizados como propiedades y
funciones de `Translations` en
[`app/translations/es-AR.slint`](../app/translations/es-AR.slint). La función
`validation-message(code)` convierte códigos de dominio a mensajes. Sin
embargo, mensajes de error, estado y algunas confirmaciones se construyen como
cadenas literales en `app/src/lib.rs`; no está implementado un selector de
idioma ni una segunda traducción completa.

El tema predeterminado es oscuro (`AppSettings::default().dark_theme = true`).
La app actualiza `Palette.color-scheme` y también aplica colores explícitos en
componentes Slint. Se habilita la feature `accessibility` de Slint.

**[IMPLEMENTADO PARCIALMENTE]** Hay controles con dimensiones declaradas de
48–52 `px` en Slint. El código no verifica que esas dimensiones equivalgan a
objetivos de al menos 48 `dp` en todos los dispositivos, ni hay una auditoría
de lector de pantalla o contraste documentada. El manejo de teclado en
pantalla se apoya en `LineEdit`/`TextEdit` y sus tipos de entrada; no hay una
política específica de foco o ajuste de ventana documentada.

## 8. Flujo de datos y estado

### 8.1 Estado y refresco

**[IMPLEMENTADO]** Al arrancar, `run_with_data_dir` carga fichas, borrador y
configuración desde `CharacterStorage`, construye `AppState` y refresca el
modelo de lista. Los callbacks modifican el borrador o el estado temporal,
llaman a helpers de refresco y actualizan propiedades/modelos Slint. Los
cambios de campos del editor se reflejan en `draft`, recalculan
`RuleBudget`/validación y persisten un borrador. La ficha principal solo se
reemplaza al guardar explícitamente.

### 8.2 Crear y guardar

**[IMPLEMENTADO]**

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as MainWindow / Slint
    participant APP as AppState y callbacks
    participant CORE as risus-core
    participant STORE as CharacterStorage
    participant FS as JSON local

    U->>UI: Nuevo personaje
    UI->>APP: on_create_character
    APP->>CORE: Character::new("")
    APP->>APP: asigna presupuesto inicial y cliché vacío
    APP->>UI: open_editor + modelos/feedback
    U->>UI: Edita campos
    UI->>APP: callbacks de edición
    APP->>CORE: actualiza Character / budget()
    APP->>CORE: validate_character()
    APP->>STORE: save_draft()
    STORE->>FS: drafts/current.json (escritura atómica)
    U->>UI: Guardar
    UI->>APP: save_draft
    APP->>CORE: valida otra vez
    alt Sin errores bloqueantes
        APP->>STORE: CharacterRepository::save()
        STORE->>FS: characters/<uuid>.json (escritura atómica)
        APP->>STORE: delete_draft()
        APP->>UI: refresca lista y vuelve a pantalla 0
    else Hay errores
        APP->>UI: actualiza ValidationItem y muestra errores
    end
```

### 8.3 Editar y salir con cambios pendientes

**[IMPLEMENTADO]** Los cambios se guardan automáticamente como borrador para
recuperación, pero no modifican el archivo de personaje hasta presionar
Guardar.

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as MainWindow / Slint
    participant APP as AppState y callbacks
    participant STORE as CharacterStorage
    participant FS as JSON local

    U->>UI: Editar ficha
    UI->>APP: on_edit_character
    APP->>APP: copia ficha guardada a draft; dirty=false
    loop Cada edición
        U->>UI: Cambia un campo
        UI->>APP: draft-changed / callback de componente
        APP->>APP: actualiza draft y dirty=true
        APP->>STORE: save_draft(draft)
        STORE->>FS: drafts/current.json
    end
    U->>UI: Cancelar o botón Atrás
    UI->>APP: on_cancel_editing / on_close_requested
    APP->>UI: muestra confirmación de cambios sin guardar
    alt Seguir editando
        U->>UI: Seguir editando
        UI->>APP: on_keep_editing
        APP->>UI: permanece en editor
    else Descartar cambios
        U->>UI: Descartar
        UI->>APP: on_discard_changes
        APP->>STORE: delete_draft(id)
        STORE->>FS: elimina drafts/current.json
        APP->>UI: vuelve a lista; ficha persistida queda intacta
    end
```

## 9. Manejo de errores

**[IMPLEMENTADO]** Los errores de dominio y almacenamiento usan `thiserror`:

- `GameError::NoDice` y `AdvancementError` (`ClicheNotFound`,
  `EmptyNewClicheName`, `DuplicateNewClicheName`, `RollDoesNotQualify`) en
  `risus-core`.
- `StoreError` en `risus-store`, con variantes para I/O, JSON inválido,
  configuración inválida, serialización, escritura atómica, esquema no
  soportado y ficha inexistente.
- La validación no usa un `Error` agregado: devuelve
  `Vec<ValidationIssue>` con `Severity` y `ValidationCode`.

Los callbacks manejan resultados explícitamente y convierten el error a texto
para el banner Slint mediante `set_error`; el detalle de validación se traduce
por `Translations.validation-message`. El arranque de escritorio retorna
`Result<(), Box<dyn Error>>` desde `run()` y `main.rs` informa el error por
stderr antes de salir. En `android_main`, fallas de inicialización o ejecución
se informan por `eprintln!`.

**[IMPLEMENTADO PARCIALMENTE]** Los mensajes de ejecución no están todos
localizados ni tipados en una capa de presentación común; varios se escriben
directamente en español dentro de `app/src/lib.rs`. La cola del puente Android
también envía fallas y errores de SAF al banner global.

## 10. Android

### 10.1 Entrada, configuración y empaquetado

**[IMPLEMENTADO]** La librería de la app compila como `cdylib` y `rlib`.
`android_main(AndroidApp)` inicializa `android_bridge`, inicializa el backend
`slint::android`, obtiene `internal_data_path()` y llama a
`run_with_data_dir`. Para escritorio, `app/src/main.rs` llama a `run()`.
La actividad Java `RisusActivity` hereda de `NativeActivity`; el metadata
Android la identifica como
`com.davandr.risuscompanion.RisusActivity`.

En `app/Cargo.toml` figuran package `com.davandr.risuscompanion`,
`apk_name = "risus-companion"`, `min_sdk_version = 24`,
`target_sdk_version = 37` y orientación `portrait`. La dependencia Slint de
Android usa `backend-android-activity-06`, `renderer-femtovg` y
`accessibility`. No se declaran permisos Android adicionales en el metadata
del manifiesto fuente.

La matriz de targets Android queda definida así:

| Nivel de API del dispositivo | Compatibilidad declarada | Arquitectura de APK |
|---|---|---|
| Menor que 24 | No compatible: queda por debajo de `minSdk`. | — |
| 24–36 | Instalable según `minSdk`; no implica pruebas individuales en cada versión. | ARM64 (`aarch64-linux-android`) |
| 37 | Nivel objetivo (`targetSdk` 37; Android 17). | ARM64 (`aarch64-linux-android`) |
| Mayor que 37 | No hay un límite superior fijado por `minSdk`; el funcionamiento no se valida individualmente. | ARM64 (`aarch64-linux-android`) |

El target declarado es API 37; para la construcción se requiere Android SDK
Platform 37, aunque el script selecciona la plataforma instalada más reciente
para obtener `android.jar`. La matriz no declara soporte de otros ABI ni
sustituye las pruebas en dispositivos.

`Build-Android.ps1` compila con `cargo apk`, compila `RisusActivity.java`,
genera `classes.dex` con `d8 --min-api 24`, integra el dex al APK, ejecuta
`zipalign`, firma con el keystore de desarrollo y verifica la firma. El
target fijado por el script es `aarch64-linux-android`.

### 10.2 Selector de documentos, permisos y ciclo de vida

**[IMPLEMENTADO]** La actividad usa `ACTION_OPEN_DOCUMENT` para importar y
`ACTION_CREATE_DOCUMENT` para exportar. No requiere que la app administre
permisos generales de almacenamiento: la operación se realiza sobre URIs
elegidos por el usuario. Al compartir, primero exporta el JSON y después abre
Android Sharesheet con permiso de lectura del URI. El tamaño máximo de
importación es 5 MiB.

El intercambio Java/Rust se hace con JNI en `android_bridge.rs`. La respuesta
de la actividad se convierte en `BridgeEvent`; `run_with_data_dir` drena la
cola mediante un `slint::Timer` repetido cada 200 ms. La orientación está
configurada en portrait. El callback `on_close_requested` navega hacia atrás
entre pantallas y solicita confirmación al salir del editor con cambios.

**[IMPLEMENTADO PARCIALMENTE]** El borrador se escribe al recibir cambios del
editor, lo que permite recuperarlo al volver a iniciar la app. No hay
integración explícita de callbacks de ciclo de vida para guardar/restaurar
estado de navegación, ajustes aún no confirmados, selección o una operación SAF
pendiente. La orientación portrait reduce cambios de orientación, pero no
constituye por sí sola manejo de recreación de actividad. El comportamiento
ante suspensión, terminación del proceso y rotación no está cubierto por tests
del repositorio.

**[IMPLEMENTADO]** El único target Android fijado por el script es ARM64
(`aarch64-linux-android`). No se declara soporte de build para otros ABI en la
configuración revisada.

**[IMPLEMENTADO]** El `targetSdk` acordado es 37. `app/Cargo.toml`, el README y
el manifiesto generado configuran API 37; la referencia previa a API 36 queda
resuelta. El nivel mínimo es API 24 y la arquitectura de APK declarada es
ARM64. La compatibilidad por `minSdk` no representa una certificación ni una
prueba en todas las versiones de Android de la matriz.

## 11. Build, ejecución y herramientas

### 11.1 Escritorio

**[IMPLEMENTADO]** Requisitos generales: Rust estable; el workspace declara
`rust-version = "1.92"`.

```powershell
cargo run -p risus-companion-app
```

### 11.2 Android

**[IMPLEMENTADO]** El README pide `cargo-apk 0.10.0`, target ARM64, Android SDK,
NDK side-by-side y JDK. Las variables usadas por el script son
`ANDROID_HOME`, `ANDROID_NDK_ROOT` y `JAVA_HOME`; `adb` debe estar disponible
para la opción de instalación. El script localiza Build Tools y la plataforma
SDK más reciente instaladas. Para la incompatibilidad de nombre
`android-37.0`/`android-37`, el README documenta un junction en PowerShell.

```powershell
cargo install cargo-apk --version 0.10.0
rustup target add aarch64-linux-android

$env:ANDROID_NDK_ROOT = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build-Android.ps1 -Install
```

El APK de salida esperado por el script es `target\android\risus-companion.apk`.
El comando opcional `-Install` lo instala con `adb install -r`.

### 11.3 Formato y lint

**[IMPLEMENTADO]** No hay configuración de CI o alias de comandos de lint
documentados en los archivos revisados. Las herramientas Rust estándar se
pueden ejecutar así desde la raíz:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
```

## 12. Estrategia de pruebas

**[IMPLEMENTADO]** Las pruebas unitarias están junto a la implementación bajo
`#[cfg(test)]`. Se ejecutan desde la raíz con:

```powershell
cargo test -p risus-core
cargo test -p risus-store
cargo test --workspace
```

Los casos obligatorios pedidos en el plan están presentes así:

| Caso | Cobertura actual |
|---|---|
| Grolfnar Vainsson: Vikingo 4, Apostador 3, Mujeriego 2 y Poeta 1 | `validation::tests::grolfnar_with_ten_dice_is_valid`. |
| Cliché de 5 con tope 4; modo GM lo degrada a advertencia | `validation::tests::exceeding_creation_limit_is_an_error_but_a_gm_warning`. |
| 10 base + 1 Hook + 1 Tale = 12 | `character::tests::hooks_and_tale_increase_the_creation_budget`. |
| 2 dados de Lucky Shots = 6 usos | `character::tests::lucky_shots_convert_each_purchase_die_into_three_uses`. |
| Double-pump cuesta doble; pump 6 pierde 3 | `character::tests::double_pump_costs_twice_the_dice_budget` y `double_pump_loses_half_the_pump_rounded_up`. |
| Avance solo si todos los resultados son pares y no supera 6 | Pruebas de `advancement.rs` y `lib.rs` de `risus-core`. |
| Ida y vuelta JSON | `character::tests::character_json_round_trips` y `risus-store::tests::character_json_export_and_import_round_trip`. |

`risus-store` también prueba CRUD, escritura de reemplazo, rechazo de JSON
corrupto/esquema desconocido, migración de esquema 1, ajustes inválidos,
borrador y archivos no JSON. La app contiene pruebas unitarias de helpers de
entrada numérica, saturación hacia Slint y ajuste de dados temporales.

**[PLANIFICADO]** No se encontraron tests de integración visual, Android/SAF,
ciclo de vida, accesibilidad, combate, Número Objetivo o consumo/reset de
Lucky Shots.

## 13. Decisiones de diseño (ADR resumidas)

| Decisión | Contexto | Decisión observada | Alternativas descartadas / consecuencias |
|---|---|---|---|
| Slint para la UI | Se necesita una UI Rust compartida entre escritorio y Android. | **[IMPLEMENTADO]** Slint con `winit` en escritorio y `android-activity` en Android, compilando la misma vista. | No se usa un frontend web ni una UI nativa distinta por plataforma. La UI se describe en `.slint`; el puente Android agrega una actividad Java pequeña para SAF. |
| Separar dominio, store y app | Evitar que reglas dependan de UI o almacenamiento. | **[IMPLEMENTADO]** `risus-core` puro, `risus-store` JSON y `risus-companion-app` como composición/UI. | El core no conoce Slint ni rutas. La app todavía coordina varios flujos y estado en un único `app/src/lib.rs`. |
| Un JSON por personaje | Hacer las fichas legibles y fáciles de copiar/transferir individualmente. | **[IMPLEMENTADO]** `characters/<uuid>.json`; importación/exportación serializa una ficha. | No se eligió una base de datos ni un único archivo agregado. La enumeración inspecciona archivos JSON del directorio; no hay índice separado. |
| Trait de repositorio | Poder reemplazar el backend sin alterar el dominio/UI. | **[IMPLEMENTADO]** `CharacterRepository`, más traits para borrador y ajustes, agrupados por `CharacterStorage`. | El formato actual concreto es JSON local. No hay una segunda implementación que pruebe la sustituibilidad en runtime. |
| Escritura temporal + rename | Evitar dejar una ficha truncada al interrumpirse una escritura. | **[IMPLEMENTADO]** Temporal único, `sync_all`, rename y limpieza ante error. | No hay locking ni garantía documentada para múltiples escritores concurrentes. |
| Versión de esquema dentro de la ficha | Permitir evolución del JSON. | **[IMPLEMENTADO]** `schema_version` en cada `Character`, migración 1→2 y rechazo de versiones desconocidas. | Los ajustes no llevan versión propia; la migración solo modifica en memoria hasta una escritura posterior. |
| Borrador separado | Evitar que navegar fuera del editor altere inmediatamente la ficha guardada y recuperar edición interrumpida. | **[IMPLEMENTADO]** Un archivo `drafts/current.json`, autoguardado del borrador y confirmación de descarte. | Se guarda un único borrador global, no uno por ficha ni varios borradores simultáneos. |
| Configuración global + presupuesto por ficha | Permitir que cada ficha conserve su presupuesto aunque cambie la regla por defecto. | **[IMPLEMENTADO]** `AppSettings.base_creation_dice` se usa para nuevas fichas; `Character.creation_budget` guarda el valor individual. | Cambiar el valor global no recalcula fichas existentes. |
| SAF en Android y diálogos de archivo en escritorio | Acceso explícito del usuario a archivos sin administrar almacenamiento público. | **[IMPLEMENTADO]** SAF en `RisusActivity`; `rfd` en la app de escritorio. | La compartición Android requiere elegir destino antes de Sharesheet; escritorio indica que se comparta desde el explorador. |
| Habilitar acceso de accesibilidad y traducciones Slint | Facilitar lectura accesible y separar textos de UI. | **[IMPLEMENTADO PARCIALMENTE]** Feature `accessibility` y `Translations` en `es-AR.slint`. | No hay verificación de objetivos táctiles en dp ni traducciones completas de mensajes Rust. |

## 14. Supuestos y reglas ambiguas

**[IMPLEMENTADO]** Los supuestos persistidos en
[`docs/SUPUESTOS.md`](./SUPUESTOS.md) incluyen:

- Hook no vacío: +1 dado; Tale no vacía: +1. El máximo de Hooks es configurable
  y el default implementado es 2.
- Cada dado comprado de Lucky Shots otorga 3 usos; el uso debe sumar un dado a
  una tirada y el total puede reiniciarse por sesión, aunque estas dos últimas
  acciones todavía no tienen flujo implementado.
- Double-pump cuesta el doble de rango al crear; el tope se aplica al rango.
- En modo GM, errores de validación pasan a advertencia.
- La pérdida double-pump equivale a la mitad del impulso redondeada hacia
  arriba.
- Un avance requiere resultados válidos no vacíos, todos pares; el máximo
  permanente es 6.
- En avance de cliché nuevo se crea rango 1 y el desafiado conserva su rango.
- Long-haul selecciona exactamente un cliché; salto a mitad de partida usa
  tirada inmediata.
- El historial registra solo éxitos y conserva resultados, modo, aventura y
  rangos.
- Esquema 2 incorpora historial vacío a datos legacy; versiones desconocidas se
  rechazan.
- Colisión de UUID al importar produce un UUID nuevo para la copia importada.
- Android usa SAF y el límite de importación es 5 MiB.

**[SUPUESTO]** La implementación se toma como autoridad sobre lo que existe;
cuando el texto de alcance dice algo que el código no resuelve, la diferencia
se registra en [Preguntas abiertas](#16-pendientes-y-preguntas-abiertas), no se
completa mediante una regla inventada.

## 15. Licencia y atribución

**[IMPLEMENTADO]** La pantalla Acerca de y `es-AR.slint` muestran el crédito
“Risus: The Anything RPG © S. John Ross” y el aviso “Para uso privado y no
comercial.” El workspace declara `LicenseRef-Proprietary`.

**[SUPUESTO]** El crédito y el aviso de uso que muestra la app no equivalen a
una licencia del material de Risus ni aclaran por sí mismos los permisos de
redistribución o adaptación. No se encontró un archivo `LICENSE` en el árbol
revisado. La relación entre el aviso de uso privado/no comercial, la licencia
propietaria del workspace y los derechos de uso del texto de Risus requiere
confirmación; ver [Preguntas abiertas](#16-pendientes-y-preguntas-abiertas).

## 16. Pendientes y preguntas abiertas

### 16.1 Brechas técnicas identificadas

**[PLANIFICADO]** El plan no enumera tareas pendientes más allá de las fases
cerradas, pero del alcance y del código se desprenden estas brechas:

1. Implementar consumo y reinicio por sesión de Lucky Shots, incluido el dado
   adicional a una tirada.
2. Decidir si hace falta una experiencia de carga explícita y un manejo de
   errores de arranque dentro de la UI.
3. Completar externalización de los mensajes escritos directamente en Rust y
   validar la interfaz con lector de pantalla, teclado y medidas en `dp`.
4. Especificar y probar el ciclo de vida Android para rotación, suspensión,
   recreación de actividad y proceso terminado, incluyendo operaciones SAF
   pendientes.
5. Agregar pruebas de integración de UI, Android/SAF y las reglas de juego que
   todavía no están modeladas.

### 16.2 Preguntas abiertas

**[SUPUESTO]** No se resolvieron las siguientes ambigüedades:

| # | Pregunta | Evidencia y motivo |
|---|---|---|
| 1 | ¿Qué regla completa de Pump/Double-pump debe aplicarse a las tiradas y al combate? | El core solo calcula costo de creación y `dice_lost_after_pump`; no hay definición de contexto, impulso ni interacción con la derrota. |
| 2 | ¿Cómo se resuelve un cliché inapropiado, el combate y la derrota? | Son temas solicitados, pero no hay modelo ni interpretación en las fuentes o documentos de reglas del repo. |
| 3 | ¿Cómo se determina un Número Objetivo y cómo se comparan los dados con él? | La app muestra resultados y suma, sin concepto de objetivo. |
| 4 | ¿Cuándo se incrementa `lucky_shots_used` y qué evento define el reinicio entre sesiones? | El contador se serializa, presenta y valida; no existe acción de consumo/reset. |
| 5 | ¿El preset de Hooks por defecto en 2 es el esperado? | Está en `CreationSettings::default`, `AppSettings::default` y `docs/SUPUESTOS.md`; el plan lo deja como valor configurable supuesto. |
| 6 | ¿Los objetivos de 48 `px` son suficientes para el requisito de 48 `dp`? | La UI define tamaños en `px`; no hay comprobación de conversión ni prueba por densidad. |
| 7 | ¿Qué comportamiento se exige al suspender o recrear la actividad durante una edición o un selector SAF? | El borrador se autoguarda, pero no hay manejo explícito de ciclo de vida ni persistencia del estado de navegación/operación pendiente. |
| 8 | ¿Se requiere traducción completa desde ahora o alcanza con `es-AR.slint` como base? | Varias cadenas de errores y estado siguen hardcodeadas en Rust; no hay otro locale o selector. |
| 9 | ¿Qué definición de “SAC” se quiere incluir en el glosario? | La sigla no aparece definida en el código ni en los documentos revisados. No se le asigna significado por inferencia. |
| 10 | ¿Qué referencia exacta del manual (sección/página/edición) respalda cada regla? | El plan menciona Risus v2.01, pero el repo no incluye citas, extractos ni referencias de página. |
| 11 | ¿Qué licencia o autorización cubre el uso, adaptación y distribución del contenido de Risus? | La UI muestra atribución y uso privado/no comercial; el workspace marca `LicenseRef-Proprietary`, pero no hay `LICENSE` ni texto que concilie ambas cosas. |

## 17. Glosario

| Término | Significado en este proyecto |
|---|---|
| Cliché | Habilidad amplia de un personaje, representada por un nombre y un rango de dados d6. |
| Primario | Término de reglas solicitado, pero no aparece como campo, tipo o concepto definido en el repo. Su relación exacta con Cliché queda abierta. |
| Tools of the Trade | Herramientas, equipo o recursos asociados a un cliché; el modelo los guarda en `Cliche.tools`. En la UI se traduce como “Herramientas del oficio”. |
| Hook | Defecto o complicación significativa del personaje. Se representa como `String`; un Hook no vacío aporta un dado al presupuesto según el supuesto documentado. |
| Tale | Biografía opcional representada como `Option<String>`; una Tale no vacía aporta un dado al presupuesto. |
| Lucky Shot | Recurso opcional comprado con dados: cada dado da tres usos. `lucky_shots_dice` y `lucky_shots_used` guardan compra y consumo; el consumo/reset todavía no está conectado a una acción de juego. |
| Pump | Impulso de dados en una situación de juego. El sistema todavía no implementa su resolución completa; solo hay un helper de cálculo de pérdida de dados tras pump. |
| Double-pump | Marca de `Cliche` que duplica el costo de creación y hace que la pérdida calculada por el helper sea la mitad del impulso redondeada hacia arriba. |
| Número Objetivo | Valor de referencia contra el que se resolvería una tirada; no está implementado en el modelo ni en el tirador actual. |
| SAC | Sigla no definida por el código ni la documentación existente; significado pendiente de confirmar. |
| GM | *Game Master*, director o directora de juego. El modo GM de la app cambia errores de validación de reglas a advertencias. |
