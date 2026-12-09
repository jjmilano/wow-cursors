# Los 17 roles de cursor de Windows: cuándo se dispara cada uno

Windows define **17 roles de cursor**. Cada uno aparece en un momento distinto de la interacción: apuntar, escribir, redimensionar, esperar, arrastrar, abrir un link. **WoW Cursors** le asigna a cada rol un cursor de World of Warcraft, pero no los dispara: los dispara Windows (o el programa que está debajo del puntero) según lo que estés haciendo; la app solo decide qué dibujo va en cada rol. Cada valor del esquema apunta a un archivo `.cur` (estático, con una o varias imágenes de distinto tamaño) o `.ani` (animado: una secuencia de frames con un delay), y cada dibujo tiene un **hotspot**: el píxel que coincide con la posición real del mouse y que decide dónde cae el click (la punta del guante, el centro de la mira, el nudillo de la mano).

Las filas de este documento siguen el mismo orden que `ORDER` en `app/src/winsys.rs`, el panel izquierdo de la app y la tabla del [README](../README.md). Los defaults y las alternativas salen de `app/assets/library.json`.

## Los 17 roles

| Rol interno (ID de Windows) | Nombre en Windows | Cuándo se dispara | Cursor asignado (id + nombre) | Por qué encaja |
|---|---|---|---|---|
| `Arrow` | Normal Select · `IDC_ARROW` (32512) | El cursor base: escritorio, barra de tareas, menús, botones, bordes de ventana y todo control que no pida otro rol. Si ninguno de los otros aplica, es este. | `gauntlet` — Guante de WoW | Es el cursor clásico de WoW desde Vanilla y el que más se ve: define el look de todo el pack. |
| `Help` | Help Select · `IDC_HELP` (32651) | Modo ayuda: se activa con `Shift+F1` o con el botón `?` de la barra de título de un diálogo Win32. Mientras está activo, al pasar por un control y clickear aparece el cartel "¿Qué es esto?". | `quest-done` — Signo de pregunta | El `?` de Windows pregunta "¿qué es esto?"; el `?` de WoW pide entregar una misión. Mismo símbolo, misma idea de respuesta pendiente. |
| `AppStarting` | Working in Background · `IDC_APPSTARTING` (32650) | Flecha + indicador de actividad. Aparece cuando Windows está haciendo algo que tarda aproximadamente un segundo pero la ventana sigue respondiendo: el caso típico es abrir un programa o un documento desde el Explorador. Podés seguir clickeando; solo avisa que hay trabajo en segundo plano. | `gauntlet-working` — Guante trabajando (animado, 12 frames) | El pack lo arma con el guante y seis orbes dorados girando: mismo mensaje ("trabajando, pero sigo libre") y el movimiento reemplaza al indicador del sistema. |
| `Wait` | Busy · `IDC_WAIT` (32514) | Reloj de arena, sin flecha. Windows lo usa cuando la ventana no va a procesar input: operaciones pesadas, un programa que dejó de responder, un diálogo que está por aparecer. La guía de UX de Microsoft es explícita: el cursor de Busy no tiene hotspot, así que no hay nada que clickear. | `gauntlet-cast` — Guante casteando (animado, 6 frames) | En WoW el guante se enciende mientras casteás: estás ocupado y no podés hacer otra cosa. Es el "busy" del juego. |
| `Crosshair` | Precision Select · `IDC_CROSS` (32515) | Selección de precisión: herramientas de dibujo (Paint y similares), programas de imagen o CAD, selección de una región de pantalla y cualquier control que pida apuntar a un punto exacto. Muchos programas dibujan su propia mira en lugar de usar este rol. | `crosshairs` — Mira | En WoW es la mira de apuntado al suelo (Cataclysm): apuntás a un lugar exacto. El hotspot está centrado (16,16), igual que el crosshair del sistema. |
| `IBeam` | Text Select · `IDC_IBEAM` (32513) | Sobre texto editable: cajas de texto, barra de direcciones, el cuerpo de un documento, celdas en edición. También sobre texto seleccionable no editable en muchos programas (páginas web, visores de PDF). | `custom-ibeam` — I-beam dorado | WoW no tiene cursor de texto; se dibujó uno en la paleta del juego para que el rol no quede con el I-beam blanco de Windows. |
| `NWPen` | Handwriting · cursor de pen (32631, sin constante `IDC_`) | Solo aparece con lápiz o tableta digitalizadora, en programas que habilitan entrada a mano (Windows Ink, OneNote, el panel de entrada manuscrita). Con mouse y teclado no se dispara nunca. | `custom-ibeam` — I-beam dorado | Windows no tiene un cursor de caligrafía con arte de WoW; el mismo I-beam dorado mantiene la coherencia cuando el lápiz entra en un campo de texto. |
| `No` | Unavailable · `IDC_NO` (32648) | Mientras arrastrás algo sobre un destino que no lo acepta, o cuando una acción está bloqueada. Es el círculo con la barra diagonal. En el Explorador el feedback de arrastre más común es la imagen fantasma con el badge de prohibido; el rol aparece cuando el programa pide explícitamente el cursor de "no". | `custom-no` — Prohibido | WoW no tiene un cursor de prohibido: el pack dibuja la barra diagonal sobre el disco genérico del juego (`unknown2`), así el significado se lee igual. |
| `SizeAll` | Move · `IDC_SIZEALL` (32646) | Cuatro flechas. Se dispara cuando agarrás algo que se puede mover en cualquier dirección: un panel o barra flotante, un divisor de paneles, una ventana en modo mover (`Alt+Espacio` → `Mover`). Arrastrar la barra de título de una ventana normal no lo muestra: ahí el puntero sigue siendo la flecha. | `cursormove` — Mover | Son literalmente las cuatro flechas de mover de WoW (Vanilla), con el mismo significado. |
| `SizeNS` | Vertical Resize · `IDC_SIZENS` (32645) | Borde superior o inferior de una ventana redimensionable; también divisores horizontales entre paneles apilados. | `size-ns` — Resize vertical | Es el cursor Mover de WoW recortado en vertical: conserva el lenguaje visual del resize sin inventar arte nuevo. |
| `SizeWE` | Horizontal Resize · `IDC_SIZEWE` (32644) | Borde izquierdo o derecho de una ventana redimensionable; divisores verticales entre columnas o paneles. | `size-we` — Resize horizontal | El mismo recorte, ahora horizontal. |
| `SizeNWSE` | Diagonal Resize 1 · `IDC_SIZENWSE` (32642) | Esquina superior izquierda o inferior derecha de una ventana redimensionable: al acercarte al vértice, Windows cambia a la doble flecha que apunta hacia esas esquinas. | `size-right` — Flecha diagonal 2 (↖↘) | Es arte auténtico de resize de WoW (Warlords of Draenor): la flecha diagonal del cliente, con la orientación correcta para esas dos esquinas. |
| `SizeNESW` | Diagonal Resize 2 · `IDC_SIZENESW` (32643) | Esquina superior derecha o inferior izquierda: la doble flecha apunta hacia esas esquinas. | `size-left` — Flecha diagonal 1 (↗↙) | El otro arte auténtico de resize (Warlords of Draenor). Entre los dos cubren las cuatro esquinas. |
| `UpArrow` | Alternate Select · `IDC_UPARROW` (32516) | Windows lo documenta como "selección alternativa", pero en la práctica casi ningún programa lo pide: puede que nunca lo veas. Si no aparece, cambiarlo no produce ningún efecto visible. | `openhand-small` — Mano chica | Windows no tiene un rol de "mano abierta", y este es el segundo rol de selección y el que menos se usa: el lugar natural para la mano chica de WoD. |
| `Hand` | Link Select · `IDC_HAND` (32649) | La manito sobre links: HTML en navegadores y apps web, y controles que se comportan como link. La guía de UX de Microsoft dice que el hand pointer significa "esto es un link" y nada más; en la práctica los navegadores también lo muestran sobre botones cuando la página lo pide con CSS (`cursor: pointer`). | `openhand-pulse` — Mano abierta alt (animado, 5 frames) | La mano abierta de WoW es el gesto de "esto se puede clickear"; el pulso imita el encendido del hover sobre un link. |
| `Person` | Person Select · `IDC_PERSON` (32672) | Lo piden los programas que ofrecen elegir una persona o un contacto: selectores de contactos, agendas, algunas apps de chat o juegos que listan amigos. En el shell de Windows es raro verlo. | `talk` — Globo de diálogo | El globo de conversación de WoW es el cursor de "hablar con este NPC o personaje". |
| `Pin` | Location Select · `IDC_PIN` (32671) | Selección de una ubicación: mapas y apps de geolocalización que piden marcar un punto (por ejemplo, Windows Maps al elegir un lugar). | `map-pin` — Pin de mapa | El pin de mapa de WoW (Shadowlands) es la misma metáfora, literal. |

## El cursor por defecto y sus alternativas

Cada rol tiene un cursor por defecto en la librería (el que aplica el preset **WoW completo**) y una lista de recomendados (`recs`) que la app muestra primero en el selector. Para los roles donde la librería no tiene un equivalente exacto, las alternativas son para darle otro tono al rol, no para "arreglarlo".

| Rol | Por defecto | Alternativas recomendadas (`recs`) | Cuándo elegirlas |
|---|---|---|---|
| `Arrow` | `gauntlet` — Guante de WoW | `4u-pointer` (Flecha animada 1, pulso) · `4u-wow-pointer-5` (Flecha animada 5, glow) | Si querés una flecha animada parecida a la de Windows en vez del guante: la 1 es sutil; la 5 tiene más brillo. En la librería también están la 2, 3, 4 y 7 para probar. |
| `Help` | `quest-done` — Signo de pregunta | `quest-start` (Signo de exclamación) · `quest-interact` (Interactuar con misión) | `quest-start` si preferís que la ayuda se lea como "hay algo nuevo para descubrir"; `quest-interact` es el icono de objeto de misión, más neutro. |
| `AppStarting` | `gauntlet-working` — Guante trabajando | `gauntlet` (Guante de WoW) · `4u-pointer` (Flecha animada 1) | `gauntlet` si no querés animación mientras cargan las cosas (es lo que hace el preset Suave); `4u-pointer` si preferís una flecha en vez del guante con orbes. |
| `Wait` | `gauntlet-cast` — Guante casteando | `4u-wow-pointer-4` (Flecha animada 4, orbe pulsa) · `gauntlet` (Guante de WoW) | `4u-wow-pointer-4` si querés "esperando" sin el brillo de casteo; `gauntlet` si no querés animación (ojo: el preset Suave igual deja este rol animado). |
| `Crosshair` | `crosshairs` — Mira | `unknown2` (Disco dorado) | El disco genérico de WoW si la mira se confunde con un cursor de juego o si preferís algo sin puntas. |
| `IBeam` | `custom-ibeam` — I-beam dorado | — | La librería no define alternativas: es la única entrada pensada para texto. Si importás un `.cur` propio, podés asignarlo. |
| `NWPen` | `custom-ibeam` — I-beam dorado | — | No hay arte de caligrafía en WoW. Si usás tableta, un cursor de lápiz importado se va a ver mejor. |
| `No` | `custom-no` — Prohibido | — | Es el único "prohibido" de la librería. Podés importar un `.cur` de no-drop si tenés uno. |
| `SizeAll` | `cursormove` — Mover | `size-panel` (Panel de resize) | `size-panel` se lee más como "panel que se arrastra" y menos como "flechas de mover". |
| `SizeNS` | `size-ns` — Resize vertical | `cursormove` (Mover) | Las cuatro flechas para todos los resize: menos preciso, pero más consistente entre roles (es lo que usa el preset Suave). |
| `SizeWE` | `size-we` — Resize horizontal | `cursormove` (Mover) | Mismo criterio: si querés un solo cursor de resize para todo. |
| `SizeNWSE` | `size-right` — Flecha diagonal 2 (↖↘) | `size-left` (Flecha diagonal 1) · `size-panel` (Panel de resize) | `size-left` invierte las diagonales: está en las recs, pero rompe la convención de las esquinas; `size-panel` es un marco biselado en vez de flechas. |
| `SizeNESW` | `size-left` — Flecha diagonal 1 (↗↙) | `size-right` (Flecha diagonal 2) · `size-panel` (Panel de resize) | `size-right` invierte las diagonales; `size-panel`, marco biselado. |
| `UpArrow` | `openhand-small` — Mano chica | `openhand` (Mano abierta) · `openhand-glow` (Mano abierta brillante) | La mano abierta normal si la chica te queda chica; la brillante si querés que se destaque en un rol que casi no aparece. |
| `Hand` | `openhand-pulse` — Mano abierta alt | `openhand` (Mano abierta) · `openhand-glow` (Mano abierta brillante) | La mano fija si el pulso distrae (es lo que hace el preset Suave); la brillante si querés contraste sin animación. |
| `Person` | `talk` — Globo de diálogo | `inspect` (Inspeccionar) · `gear` (Engranaje) | `inspect` (la lupa) si asociás "persona" con inspeccionar el equipo o el perfil; `gear` si la persona es un objetivo de interacción. |
| `Pin` | `map-pin` — Pin de mapa | `crosshairs` (Mira) | La mira si el pin no se lee a tamaño chico y preferís un punto centrado. |

## Qué significa cada cursor de WoW

No todos los cursores de la librería son roles de Windows: la mayoría son arte del juego que se puede asignar a un rol cuando no hay un equivalente exacto. Esta es la semántica de cada familia.

### El guante

- `gauntlet`: el cursor por defecto de WoW desde Vanilla. El cliente lo actualizó en 9.2.0 (arte de 130×130); es la base de casi todo el pack.
- `gauntlet-cast`: el guante encendido mientras casteás. En el pack la animación no es una animación original del cliente: se armó con un crossfade entre las variantes on/off del arte (6 frames, 130 ms).
- `gauntlet-working`: no existe en el cliente. El pack lo arma con el guante y seis orbes dorados girando (12 frames, 70 ms) para ocupar el rol de "trabajando en segundo plano", donde el juego no tiene nada.

### Las manos abiertas

La familia `openhand` viene de Wrath of the Lich King: OpenHand y OpenHandGlow existieron hasta que el cliente las eliminó en 6.0.2 (Warlords). Hoy el juego usa otros cursores para las mismas situaciones, así que el pack las recicla para los dos roles de selección que no tienen equivalente en el juego:

- `Hand` (Link Select) → `openhand-pulse`, un crossfade on/off de la mano abierta (5 frames, 140 ms).
- `UpArrow` (Alternate Select) → `openhand-small`, la mano chica (SmallOpenHand, agregada en Warlords 6.1.0).
- `openhand-glow` es la variante con brillo, y `openhand` la mano estática: quedan como alternativas para cuando no querés animación.

Windows no tiene un rol de "mano abierta"; el mapeo la reparte entre Link y Alternate porque son los dos roles de selección. El rol Help queda para el signo de pregunta, que es lo que Windows muestra ahí.

### Apuntar, mover y redimensionar

- `crosshairs`: agregado en Cataclysm para apuntar hechizos dirigidos al suelo; es un anillo dorado con el hotspot centrado (16,16).
- `cursormove`: las cuatro flechas de movimiento, de Vanilla (Wowpedia anota que en Vanilla las usaba el Issue Reporter). En el pack ocupa el rol Move.
- `size-left` y `size-right`: SizeLeft y SizeRight, agregados en Warlords 6.1.0. `size-right` va a la diagonal ↖↘ (SizeNWSE) y `size-left` a la ↗↙ (SizeNESW).
- `size-panel`: el cursor de resize genérico del cliente (Warlords), con un marco biselado; alternativa para Move y para las diagonales.
- `size-ns` y `size-we`: no existen en el juego. Se derivan del cursor Mover recortándolo en vertical y en horizontal (mismo hotspot 16,16, sin delay), para que el resize de bordes tenga el mismo lenguaje visual.

### Misiones y conversación

- `quest-start` (¡): misión nueva disponible; `quest-done` (?): misión para entregar; `quest-interact`: objeto de misión con el que se interactúa (Warlords 6.1.0).
- `campaign-quest` y `legendary-quest`: variantes de campaña y legendaria (Dragonflight, 10.0.0 y 10.1.0).
- `talk`: el globo de conversación de Vanilla; es el que se usa para el rol Person.
- `inspect`: el cursor de inspeccionar a otro jugador (Vanilla); funciona como alternativa de Person porque "mirar a alguien" es lo más parecido a "seleccionar una persona".
- `mail`: la carta del buzón (Vanilla, arte actualizado en 10.0.7).

### Interacción con el mundo

- `gear`: el engranaje de interactuar con objetos del mundo (Cogwheel/Interact, 10.0.7).
- `pickup` (levantar objeto, Vanilla), `lootall` (lootear todo), `skin` (desollar), `mine` (minar), `herb` (herboristería), `fishing` (pescar, Cataclysm 4.0.3a, reemplazado en 4.0.6 por FishingHook) y `sawblade` (sierra, Warlords).
- `repair` (martillo de reparar), `flight` (ruta de vuelo) y `hearth` (piedra de hogar): los tres de Vanilla.

Ninguno de estos tiene un rol propio en Windows: están disponibles en el selector para que puedas darle color a Help o Person con una interacción de mundo si te gusta más que el default.

### Comercio e inventario

- `buy` (comprar, Vanilla), `sell` (vender), `bag` (bolsa/inventario) y `lock` (candado, 10.0.7).
- `unknown2`: el disco genérico del juego. No es "desconocido" en el pack: se usa como base del cursor Prohibido.
- `map-pin`: el pin de mapa de Shadowlands (9.0.1); es el default de Location Select.

### Arte propio y de terceros

- `custom-ibeam` y `custom-no` son los dos cursores dibujados en la paleta del juego (no salen del cliente): el I-beam de texto y el Prohibido. El Prohibido se arma con el disco `unknown2` más una barra diagonal oscura con borde dorado.
- Los `4u-*` son siete cursores animados de terceros (del pack cursors-4u): flechas con orbes que pulsan o ciclan color, una flecha con chispas y un ojo. Son las alternativas para cuando querés una flecha más parecida a la de Windows en vez del guante.
- En resumen, el arte del pack es una mezcla: original del cliente, derivado del original (crossfades, recortes, el guante con orbes) y dibujado a mano para los dos roles que el juego no cubre.

## Casos raros

- **Hand y UpArrow casi no se ven en apps nativas.** La manito aparece sobre links, no sobre botones: la guía de UX de Microsoft reserva el hand pointer para "esto es un link y nada más", así que el Explorador y la configuración de Windows no la usan. UpArrow (Alternate Select) es peor: casi ningún programa pide ese rol, así que puede que nunca lo veas y que cambiarlo no tenga efecto visible.
- **AppStarting y Wait se confunden.** La diferencia es qué podés hacer: en AppStarting la ventana responde y podés seguir clickeando; en Wait no hay nada que clickear (literalmente no tiene hotspot). En la práctica muchas apps usan Wait para todo, incluso operaciones cortas, y AppStarting se ve sobre todo al abrir programas; si ves el mismo tipo de animación en los dos roles, es la app, no el mapeo.
- **Person casi no se usa.** Muy pocos programas piden `IDC_PERSON`; en el shell de Windows es raro. Si lo cambiás y nunca lo ves, no está roto.
- **Windows no tiene rol para "mano abierta" ni para "ojo".** La mano abierta se reparte entre Link (Hand) y Alternate (UpArrow), no en Help (ese rol es para el signo de pregunta). El ojo de `4u-wow-pointer-6` no está mapeado en ningún preset porque no hay rol de Windows que le corresponda; si te gusta, asignalo a mano a Person o Help.
- **El resize diagonal se dispara en las esquinas, no en los bordes.** SizeNWSE y SizeNESW aparecen al agarrar los vértices de una ventana redimensionable; los bordes rectos usan SizeNS y SizeWE. Si la ventana o el panel no es redimensionable, no aparece ninguno.
- **Muchos programas dibujan su propio cursor y no pasan por el esquema.** Juegos que capturan el mouse, Photoshop o CAD con pinceles propios, apps Electron que setean el cursor por CSS y cualquier programa que llame a `SetCursor` con un cursor propio: ahí el pack no se ve y no es un bug.
- **El hotspot viaja con el archivo.** Si importás un `.cur` o `.ani` con el hotspot mal puesto, el click cae corrido aunque el dibujo se vea bien. La app muestra el hotspot en el preview; los del pack están puestos (guante en 1,1; mira en 16,16; mano en 3,2).
- **Los nombres no siempre coinciden con la jerga.** "Working in Background", "Busy", "Alternate Select" y "Person Select" son los nombres de Microsoft, no lo que ves en el Panel de control: ahí los roles se llaman "Normal", "Ocupado", "Selección alternativa", etc. El ID interno (`Arrow`, `Wait`...) es el que usa el registro y el que la app muestra en la tabla de `--list`.

## Cómo cambiarlos

### Desde la app

1. Abrí la app. A la izquierda están los 17 roles en el orden de este documento, con un chip que muestra el estado real del registro: `activo`, `pendiente` o `no instalado`.
2. Elegí un rol a la izquierda (o movete con **← →**), mirá el detalle del centro y elegí un cursor a la derecha. Arriba del selector aparecen los recomendados para ese rol; con el filtro **Dibujados** ves los que importaste.
3. Apretá **Aplicar N cambios** en el pie. Elegir un cursor, cargar un preset o usar **Restablecer** solo cambia la asignación guardada en `config.json`; Windows no usa nada hasta que aplicás. **Restablecer** vuelve al default de la librería para ese rol.
4. Para importar un cursor propio, arrastrá un `.cur` o un `.ani` a la ventana. Conserva el hotspot y el delay del archivo original y aparece en **Dibujados**.

El preview grande muestra el dibujo con el hotspot (el checkbox **Hotspot** lo marca), el zoom **− 6× +** lo agranda para revisar píxeles y, si el cursor es animado, abajo aparecen los cuadros.

### Presets

En la barra superior están los presets:

- **WoW completo**: el mapeo de la primera tabla de este documento, con animaciones en Working in Background, Busy y Link Select.
- **Suave (sin animaciones)**: gauntlet fijo en Working in Background, mano abierta fija en Link Select y el cursor Mover en los dos resize de borde. Ojo: Busy conserva `gauntlet-cast`, que ya es animado; si querés ese rol quieto, elegile un cursor estático a mano.

### Línea de comandos

La CLI sirve para scripts, para el Programador de tareas y para el autostart. Solo se mira el **primer argumento**; cualquier argumento desconocido abre la app.

| Comando | Qué hace |
|---|---|
| `wow-cursors.exe --apply` | Aplica la configuración actual: escribe el registro y recarga los cursores. Es lo que corre el autostart. |
| `wow-cursors.exe --restore` | Vuelve al esquema anterior (o al de Windows si nunca aplicaste). |
| `wow-cursors.exe --list` | Muestra rol → cursor asignado → estado, calculado del registro. |
| `wow-cursors.exe --export <carpeta>` | Escribe los 17 `.cur`/`.ani` con la asignación actual, sin tocar el registro. |

No hay un flag para cambiar un rol suelto: eso se hace en la app y después se aplica (o se usa `--apply` para reaplicar lo que ya estaba elegido).

### Si querés volver atrás

**Restaurar Windows** (o `--restore`) vuelve al esquema previo. No borra los archivos generados: quedan huérfanos y los limpia **Reparar** (o los borrás a mano). El backup del esquema anterior se guarda la primera vez que aplicás y no se pisa si el esquema actual ya era *WoW Cursors*.

## Fuentes

- [About Cursors (Win32)](https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors): tabla de constantes `IDC_*`, definición de hotspot y formatos `.cur`/`.ani`.
- [Cursors overview (Win32)](https://learn.microsoft.com/en-us/windows/win32/menurc/cursors): qué es un cursor y cómo lo piden las apps (`SetCursor`, `WM_SETCURSOR`).
- [Mouse Interaction (Windows UX Guidelines)](https://learn.microsoft.com/en-us/windows/win32/uxguide/inter-mouse): cuándo va el busy pointer vs. working in background, el hand pointer solo para links y la ausencia de hotspot en Busy.
- [LoadCursorW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-loadcursorw): carga de cursores predefinidos del sistema.
- [Wowpedia: Cursor](https://wowpedia.fandom.com/wiki/Cursor): catálogo de cursores de WoW y en qué parche apareció o se eliminó cada uno (OpenHand, removida en 6.0.2; SizeLeft/SizeRight y SmallOpenHand en 6.1.0; Map pin en 9.0.1; Cogwheel/Interact y Lock en 10.0.7).
- [Wowpedia: API SetCursor](https://wowpedia.fandom.com/wiki/API_SetCursor): cómo el juego cambia el cursor según lo que apuntás.
