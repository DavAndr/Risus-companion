# Pendientes y preguntas abiertas

> Documento actualizado durante el refactor de `refactor/estructura` desde la base `4e6e020`.

## Brechas técnicas identificadas

1. Implementar consumo y reinicio por sesión de Lucky Shots, incluido el dado adicional a una tirada.
2. Decidir si hace falta una experiencia de carga explícita y completar el manejo tolerante de errores de arranque en toda la UI.
3. Completar externalización de los mensajes escritos directamente en Rust y validar la interfaz con lector de pantalla, teclado y medidas en `dp`.
4. Especificar y probar el ciclo de vida Android para rotación, suspensión, recreación de actividad y proceso terminado, incluyendo operaciones SAF pendientes.
5. Agregar pruebas de integración de UI, Android/SAF y las reglas de juego todavía no modeladas.
6. Completar los pasos 19–21 del refactor: modelos Slint in situ, mensajes centralizados y abstracción final de plataforma.

## Preguntas abiertas

| # | Pregunta | Evidencia y motivo |
|---|----------|--------------------|
| 1 | ¿Qué regla completa de Pump/Double-pump debe aplicarse a las tiradas y al combate? | El core calcula costo de creación y `dice_lost_after_pump`, pero no hay contexto de impulso ni interacción con derrota. |
| 2 | ¿Cómo se resuelve un cliché inapropiado, el combate y la derrota? | Son temas fuera del alcance implementado y no tienen modelo ni interpretación completa en las reglas del repo. |
| 3 | ¿Cómo se determina un Número Objetivo y cómo se comparan los dados con él? | La app muestra resultados y suma, sin concepto de objetivo. |
| 4 | ¿Cuándo se incrementa `lucky_shots_used` y qué evento define el reinicio entre sesiones? | El contador se serializa, presenta y valida; no existe acción de consumo/reset. |
| 5 | ¿El preset de Hooks por defecto en 2 es el esperado? | Está en `CreationSettings::default`, `AppSettings::default` y `docs/SUPUESTOS.md`; el plan lo deja como supuesto configurable. |
| 6 | ¿Los objetivos de 48 `px` son suficientes para el requisito de 48 `dp`? | Según la documentación de Slint, `px` son píxeles lógicos y en Android equivalen a dp; falta confirmar en dispositivo. |
| 7 | ¿Qué comportamiento se exige al suspender o recrear la actividad durante una edición o un selector SAF? | El borrador se autoguarda, pero no hay manejo explícito de ciclo de vida ni persistencia del estado de navegación/operación pendiente. |
| 8 | ¿Se requiere traducción completa desde ahora o alcanza con `es-AR.slint` como base? | Varias cadenas de errores y estado siguen hardcodeadas en Rust; no hay otro locale ni selector. |
| 9 | ¿Qué definición de “SAC” se quiere incluir en el glosario? | La sigla no aparece definida en el código ni en los documentos revisados. |
| 10 | ¿Qué referencia exacta del manual respalda cada regla? | El plan menciona Risus v2.01, pero el repo no incluye citas o páginas. |
| 11 | ¿Qué licencia o autorización cubre el uso, adaptación y distribución del contenido de Risus? | La UI muestra atribución y uso privado/no comercial, pero no hay `LICENSE` ni texto que concilie la licencia del workspace. |
