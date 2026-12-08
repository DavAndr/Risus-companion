# Supuestos de reglas

- Cada Hook con contenido suma un dado al presupuesto; una Tale no vacía suma un dado. Un Hook vacío no suma presupuesto.
- Cada dado invertido compra 3 Lucky Shots. El campo de usos registra los ya consumidos y el total comprado puede reiniciarse al comenzar una sesión.
- Un cliché double-pump cuesta el doble de dados al crearse; el tope de creación se aplica a su rango, no a ese costo duplicado.
- En modo GM, todo problema que normalmente sería un error de validación pasa a advertencia.
- Al resolver un pump con un cliché double-pump, la pérdida equivale a la mitad del impulso, redondeada hacia arriba.
- Un cliché solo puede avanzar con una tirada no vacía de resultados válidos de d6, todos pares; su rango máximo permanente es 6.
- En un avance exitoso hacia un cliché nuevo, el dado ganado crea ese cliché con rango 1; el cliché desafiado conserva su rango.
- Long-haul permite seleccionar exactamente un cliché. El salto a mitad de partida aplica la misma tirada inmediata que un avance de fin de aventura.
- El historial registra avances exitosos, no intentos fallidos. Los registros conservan los resultados, el modo, el nombre de la aventura y el rango antes/después.
- El esquema 2 añade un historial vacío a fichas importadas o guardadas con esquema 1; una versión de esquema desconocida se rechaza.
- Al importar una ficha con un UUID que ya existe localmente, se conserva su contenido y se asigna un UUID nuevo a la importación.
- En Android, importar usa `ACTION_OPEN_DOCUMENT`; exportar usa `ACTION_CREATE_DOCUMENT`. Compartir pide primero un destino SAF y luego pasa el URI al Sharesheet. Se impone un límite de importación de 5 MiB.
