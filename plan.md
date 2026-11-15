# Rol y objetivo

Actuá como desarrollador senior de Rust. Vamos a construir "Risus Companion": una app móvil, orientada principalmente a **Android**, para **crear, ver, modificar y eliminar fichas de personaje** del juego de rol **Risus: The Anything RPG** (v2.01, S. John Ross). Toda la app debe estar escrita en Rust. La interfaz va en español rioplatense, con textos externalizados para poder traducir después.

Antes de escribir código, confirmá las versiones actuales de Slint, del NDK/SDK de Android y de las herramientas de build (cargo-apk, xbuild o cargo-ndk), consultando la documentación oficial de Slint para Android. No inventes APIs. Si algo no está claro, preguntame. Mostrame un plan breve y esperá mi OK.

# Stack

- Rust estable, workspace de Cargo.
- UI: **Slint** (con backend android-activity). El mismo código debe correr en escritorio (para desarrollo rápido) y en Android.
- Crates sugeridos: serde, serde_json, uuid, thiserror, rand, y un crate para directorios de datos en escritorio. Evitá dependencias pesadas.
- Persistencia: un archivo JSON por personaje en el directorio interno de la app (en Android, el que da `AndroidApp::internal_data_path()`). Escritura atómica (archivo temporal + rename). Incluí `schema_version` para migraciones futuras. Definí un trait `CharacterRepository` para poder cambiar el almacenamiento sin tocar el dominio.

# Arquitectura

- `crates/risus-core`: dominio, reglas, validación, dados. **Sin dependencias de UI**, con tests unitarios.
- `crates/risus-store`: implementación del repositorio (JSON).
- `app/`: UI Slint, lib `cdylib` con `android_main` + `main.rs` para escritorio.
- Separación estricta: la UI no contiene lógica de reglas, solo llama a `risus-core`.
- Nada de `unwrap()`/`expect()` en código de producción. Errores con `thiserror`. Código sin warnings de `cargo clippy` y formateado con `rustfmt`.

# Resumen de reglas de Risus a implementar

**Ficha:** nombre, Clichés, Tale/Hooks opcionales, Lucky Shots opcionales.

**Cliché:** nombre (ej. "Vikingo", "Hechicera Gruñona") y rango en dados d6, de 1 a 6 (1 = inútil, 3 = profesional, 6 = maestría total). Todos los clichés tienen el mismo valor. Cada cliché tiene un campo libre "Herramientas del oficio" (Tools of the Trade), por ejemplo armas, equipo o poderes implícitos. Notación al mostrar: `Vikingo (4)`. Un cliché **double-pump** se muestra con corchetes: `Hechicero [5]`.

**Presupuesto de creación:**
- El presupuesto base se define por separado en cada ficha y se reparte entre Clichés y otras compras.
- Ningún cliché puede superar **4 dados** al crear el personaje (valor configurable, porque el GM puede cambiarlo).
- **Lucky Shots (opcional):** 1 dado del presupuesto compra 3 Lucky Shots (2 dados = 6, etc.). Cada uso suma 1 dado a una tirada de cliché. Se reinician entre sesiones de juego. Hay que llevar la cuenta de los usados.
- **Hooks (opcional):** un defecto significativo (maldición, obsesión, voto, lesión permanente) que el GM puede explotar. Cada Hook da **+1 dado** de presupuesto. El documento no fija un máximo: hacelo configurable (por defecto 2) y marcalo como supuesto.
- **Tale (opcional):** biografía escrita del personaje. Si existe (texto no vacío) da **+1 dado**.
- **Double-pump:** un cliché double-pump **cuesta el doble** de dados al comprarlo. Suponé que el tope de 4 se aplica al rango, no al costo, y dejalo documentado.
- Presupuesto total = presupuesto base de la ficha + bonus de Hooks + bonus de Tale. Gastado = suma de costos de clichés + dados gastados en Lucky Shots.

**Validación:** devolvé una lista de problemas con severidad (Error/Advertencia). Ejemplos: nombre vacío, ningún cliché, rango fuera de 1–6, rango sobre el tope de creación, presupuesto excedido (error), dados sin gastar (advertencia), clichés duplicados (advertencia). Agregá un **modo GM** en configuración donde los errores de reglas pasan a advertencias (el GM puede relajar parámetros).

**Herramientas de juego (Fase 2):**
- Tirador de dados: tirada de N d6 sumados, comparada contra Número Objetivo con presets: 5 (pan comido), 10 (desafío profesional), 15 (heroico), 20 (maestro), 30 (sobrehumano). Éxito si la suma iguala o supera el objetivo.
- Contador de dados actuales por cliché durante un combate: el que pierde la ronda pierde 1 dado (3 si usó un cliché "inapropiado" y perdió contra uno apropiado). Un cliché en 0 dados = personaje derrotado. Botón "terminar combate" que restaura los dados.
- **Pump:** suma dados a una tirada y, después de resolverla, se pierden dados iguales al impulso. Double-pump: solo la mitad (ejemplo: Hechicero [5] tira 11 dados y pierde 3). El redondeo en impares no está definido: usá redondeo hacia arriba y marcalo como supuesto configurable.
- Contador de Lucky Shots usados, con reset por sesión.

**Avance de personaje (Fase 3):** al final de una aventura se tira contra cada cliché desafiado, con todos sus dados (ignorando heridas). Si **todos** los dados dan par, el cliché sube +1 de forma permanente. Tope absoluto: 6. Opciones: salto a mitad de partida (tirada inmediata), agregar un cliché nuevo (los dados ganados pueden ir al nuevo) y variante "long-haul" (tirar solo contra un cliché elegido). Guardá un historial de avances en la ficha.

# Pantallas

1. **Lista de personajes:** búsqueda, botón flotante "Nuevo", tocar para abrir, eliminar con confirmación, duplicar.
2. **Editor de ficha (crear/modificar):** en este orden, nombre, Tale, Hooks, clichés (agregar, quitar, reordenar, steppers +/− de dados, toggle double-pump, herramientas), presupuesto base, relación entre presupuesto gastado y total, y botones Cancelar/Guardar. Lucky Shots y los problemas de validación se mantienen como opciones complementarias. Aviso al salir con cambios sin guardar. No hay campo de descripción.
3. **Vista de ficha:** presentación prolija con el formato `Cliché (n)` y accesos a las herramientas de juego.
4. **Configuración:** modo GM, dados base, tope por cliché, máximo de Hooks, tema claro/oscuro.
5. **Acerca de / Créditos:** atribución a "Risus: The Anything RPG © S. John Ross" y aviso de uso privado, no comercial.

# Requisitos Android / UX

- Portrait, tema claro/oscuro, objetivos táctiles grandes (≥48dp), manejo del teclado en pantalla y del botón Atrás, sin perder datos al rotar o al pasar la app a segundo plano.
- minSdk razonable (≥ 24) y targetSdk actual.
- Documentá en el README cómo compilar, instalar un APK en el dispositivo y correr en escritorio.

# Tests (obligatorios en risus-core)

- Grolfnar Vainsson: Vikingo (4), Apostador (3), Mujeriego (2), Poeta (1) = 10 dados, válido.
- Cliché de 5 dados con tope 4 en creación → error; en modo GM → advertencia.
- Presupuesto con 1 Hook y 1 Tale = 12 dados.
- Lucky Shots: 2 dados = 6 usos.
- Double-pump: costo doble; Hechicero [5] con pump de 6 → pierde 3.
- Avance: solo gana dado si todos los resultados son pares; nunca pasa de 6.
- Serialización/deserialización JSON de ida y vuelta.

# Forma de trabajo

Trabajá por fases y hacé un commit por fase, parando para mi revisión al final de cada una:
- **Fase 0:** plan, esqueleto del workspace, "Hola mundo" corriendo en escritorio y en Android.
- **Fase 1 (MVP):** dominio + validación + persistencia + CRUD completo de fichas (pantallas 1, 2, 3 y 5).
- **Fase 2:** herramientas de juego y configuración (pantalla 4).
- **Fase 3:** avance de personaje y exportar/importar JSON (proponé opciones para el selector de archivos/compartir en Android antes de implementar).

Si una regla es ambigua, tomá la interpretación más simple, dejala como constante o configuración, y anotala en `docs/SUPUESTOS.md`.