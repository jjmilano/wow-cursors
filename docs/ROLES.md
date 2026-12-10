# Los 17 roles de cursor de Windows: cuándo se dispara cada uno

Windows define **17 roles de cursor**. Cada uno aparece en un momento distinto de la interacción:
apuntar, escribir, redimensionar, esperar, arrastrar, abrir un link. **WoW Cursors** le asigna a cada
rol un cursor de World of Warcraft, pero no los dispara: los dispara Windows (o el programa que está
debajo del puntero) según lo que estés haciendo; la app solo decide qué dibujo va en cada rol. Cada
valor del esquema apunta a un archivo `.cur` (estático, con una o varias imágenes de distinto tamaño) o
`.ani` (animado: una secuencia de frames con un delay), y cada dibujo tiene un **hotspot**: el píxel que
coincide con la posición real del mouse y que decide dónde cae el clic (la punta del guante, la punta
del dedo de la mano, el centro de la mira).

Las filas de este documento siguen el mismo orden que `ORDER` en `app/src/winsys.rs`, el panel izquierdo
de la app y la tabla del [README](../README.md). Los defaults, los recomendados y los hotspots salen de
`app/assets/library.json`.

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
| `Hand` | Link Select · `IDC_HAND` (32649) | La manito sobre links: HTML en navegadores y apps web, y controles que se comportan como link. La guía de UX de Microsoft dice que el hand pointer significa "esto es un link" y nada más; en la práctica los navegadores también lo muestran sobre botones cuando la página lo pide con CSS (`cursor: pointer`). | `openhand-pulse` — Mano abierta alterna (animado, 5 frames) | La mano abierta de WoW es el gesto de "esto se puede clickear"; el pulso imita el encendido del hover sobre un link. |
| `Person` | Person Select · `IDC_PERSON` (32672) | Lo piden los programas que ofrecen elegir una persona o un contacto: selectores de contactos, agendas, algunas apps de chat o juegos que listan amigos. En el shell de Windows es raro verlo. | `talk` — Globo de diálogo | El globo de conversación de WoW es el cursor de "hablar con este NPC o personaje". |
| `Pin` | Location Select · `IDC_PIN` (32671) | Selección de una ubicación: mapas y apps de geolocalización que piden marcar un punto (por ejemplo, Windows Maps al elegir un lugar). | `map-pin` — Pin de mapa | El pin de mapa de WoW (Shadowlands) es la misma metáfora, literal. |

## El cursor por defecto y sus alternativas

Cada rol tiene un cursor por defecto en la librería (el que aplica el preset **WoW completo**) y una lista
de recomendados (`recs`) que la app muestra primero en el selector. Para los roles donde la librería no
tiene un equivalente exacto, las alternativas son para darle otro tono al rol, no para "arreglarlo".

| Rol | Por defecto | Recomendados (`recs`) | Cuándo elegirlos |
|---|---|---|---|
| `Arrow` | `gauntlet` — Guante de WoW | `4u-pointer` (Flecha animada 1, pulso) · `4u-wow-pointer-2` (Flecha animada 2, sutil) · `4u-wow-pointer-5` (Flecha animada 5, brillo) · `4u-wow-pointer-7` (Flecha con chispas) | Si querés una flecha animada parecida a la de Windows en vez del guante: la 1 pulsa suave; la 2 es la más sutil; la 5 tiene más brillo; la 7 suma chispas. En la librería también están la 3 y la 4. |
| `Help` | `quest-done` — Signo de pregunta | `quest-start` (Signo de exclamación) · `quest-interact` (Interactuar con misión) · `campaign-quest` (Misión de campaña) · `legendary-quest` (Misión legendaria) | `quest-start` si preferís que la ayuda se lea como "hay algo nuevo para descubrir"; `quest-interact` es el ícono de objeto de misión, más neutro; las de campaña y legendaria son variantes más elaboradas del signo. |
| `AppStarting` | `gauntlet-working` — Guante trabajando | `gauntlet` (Guante de WoW) · `4u-pointer` (Flecha animada 1) | `gauntlet` si no querés animación mientras cargan las cosas (es lo que hace el preset Suave); `4u-pointer` si preferís una flecha en vez del guante con orbes. |
| `Wait` | `gauntlet-cast` — Guante casteando | `4u-wow-pointer-4` (Flecha animada 4, pulso) · `gauntlet` (Guante de WoW) | `4u-wow-pointer-4` si querés "esperando" sin el brillo de casteo; `gauntlet` si no querés animación (es lo que hace el preset Suave). |
| `Crosshair` | `crosshairs` — Mira | `unknown2` (Disco dorado) | El disco genérico de WoW si la mira se confunde con un cursor de juego o si preferís algo sin puntas. |
| `IBeam` | `custom-ibeam` — I-beam dorado | — | La librería no define alternativas: es la única entrada pensada para texto. Si importás un `.cur` propio, podés asignarlo. |
| `NWPen` | `custom-ibeam` — I-beam dorado | — | No hay arte de caligrafía en WoW. Si usás tableta, un cursor de lápiz importado se va a ver mejor. |
| `No` | `custom-no` — Prohibido | — | Es el único "prohibido" de la librería. Podés importar un `.cur` de no-drop si tenés uno. |
| `SizeAll` | `cursormove` — Mover | `size-panel` (Panel de cambio de tamaño) | `size-panel` se lee más como "panel que se arrastra" y menos como "flechas de mover". |
| `SizeNS` | `size-ns` — Resize vertical | `cursormove` (Mover) | Las cuatro flechas para todos los resize: menos preciso, pero más consistente entre roles (es lo que usa el preset Suave). |
| `SizeWE` | `size-we` — Resize horizontal | `cursormove` (Mover) | Mismo criterio: si querés un solo cursor de resize para todo. |
| `SizeNWSE` | `size-right` — Flecha diagonal 2 (↖↘) | `size-left` (Flecha diagonal 1) · `size-panel` (Panel de cambio de tamaño) | `size-left` invierte las diagonales: está en las recs, pero rompe la convención de las esquinas; `size-panel` es un marco biselado en vez de flechas. |
| `SizeNESW` | `size-left` — Flecha diagonal 1 (↗↙) | `size-right` (Flecha diagonal 2) · `size-panel` (Panel de cambio de tamaño) | `size-right` invierte las diagonales; `size-panel`, marco biselado. |
| `UpArrow` | `openhand-small` — Mano chica | `openhand` (Mano abierta) · `openhand-glow` (Mano abierta brillante) · `openhand-pulse` (Mano abierta alterna) | La mano abierta normal si la chica te queda chica; la brillante si querés que se destaque en un rol que casi no aparece; la que pulsa si querés la animación del rol Hand acá. |
| `Hand` | `openhand-pulse` — Mano abierta alterna | `openhand` (Mano abierta) · `openhand-glow` (Mano abierta brillante) · `openhand-small` (Mano chica) | La mano fija si el pulso distrae (es lo que hace el preset Suave); la brillante si querés contraste sin animación; la chica si preferís la versión de WoD. |
| `Person` | `talk` — Globo de diálogo | `inspect` (Inspeccionar) · `gear` (Engranaje) | `inspect` (la lupa) si asociás "persona" con inspeccionar el equipo o el perfil; `gear` si la persona es un objetivo de interacción. |
| `Pin` | `map-pin` — Pin de mapa | `crosshairs` (Mira) | La mira si el pin no se lee a tamaño chico y preferís un punto centrado. |

## Hotspots y delays

El **hotspot** es el píxel del dibujo que Windows alinea con la posición real del mouse. Si está mal, el
cursor se ve bien pero el clic cae corrido, y por eso la app lo marca en el preview y cada entrada de la
librería lo declara. En v1.3 se corrigieron los de las manos (antes caían en un píxel transparente, así
que el clic caía unos píxeles arriba y a la izquierda de la punta del dedo) y los de las entradas que tienen la
punta de la flecha en la esquina superior izquierda (antes usaban el centro, 16,16, y ahora usan 0,0).

| Familia | Hotspot | Dónde apunta |
|---|---|---|
| `gauntlet`, `gauntlet-cast`, `gauntlet-working` | (1,1) | la punta del dedo índice del guante |
| `openhand`, `openhand-pulse`, `openhand-glow` | (7,3) | la punta del dedo índice de la mano |
| `openhand-small` | (12,6) | la misma punta, en la versión chica |
| `crosshairs`, `cursormove`, `size-left`, `size-right`, `custom-ibeam` | (16,16) | el centro del dibujo |
| `size-ns`, `size-we` | (16,16) | el centro del recorte de Mover |
| Flechas y objetos con la punta en la esquina: `quest-done`, `quest-start`, `quest-interact`, `campaign-quest`, `legendary-quest`, `talk`, `mail`, `pickup`, `lootall`, `skin`, `mine`, `herb`, `fishing`, `sawblade`, `inspect`, `gear`, `repair`, `flight`, `hearth`, `buy`, `sell`, `bag`, `size-panel`, `lock`, `unknown2`, `map-pin`, `custom-no` | (0,0) | la punta de la flecha en el extremo superior izquierdo |
| Flechas animadas `4u-*` | (7,2) o (7,3) según el arte; el ojo `4u-wow-pointer-6` en (14,14) | la punta o el núcleo del dibujo |

Los **delays** de los cursores animados son 130 ms (`gauntlet-cast`), 70 ms (`gauntlet-working`), 140 ms
(`openhand-pulse`) y 90 ms (las siete flechas de cursors-4u). El formato `.ani` guarda la duración en
1/60 de segundo, así que la app redondea cada delay a esa unidad: el valor real puede diferir como máximo
~8 ms del declarado. En v1.2 ese redondeo se hacía para abajo y los `.ani` corrían un 8–13% más rápido;
v1.3 lo redondea al más cercano.

## Qué significa cada cursor de WoW

No todos los cursores de la librería son roles de Windows: la mayoría son arte del juego que se puede
asignar a un rol cuando no hay un equivalente exacto. Esta es la semántica de cada familia.

### El guante

- `gauntlet`: el cursor por defecto de WoW desde Vanilla. El cliente lo actualizó en 9.2.0 (arte de
  130×130); es la base de casi todo el pack.
- `gauntlet-cast`: el guante encendido mientras casteás. En el pack la animación no es una animación
  original del cliente: se armó con un crossfade entre las variantes on/off del arte (6 frames, 130 ms).
- `gauntlet-working`: no existe en el cliente. El pack lo arma con el guante y seis orbes dorados
  girando (12 frames, 70 ms) para ocupar el rol de "trabajando en segundo plano", donde el juego no
  tiene nada.

### Las manos abiertas

La familia `openhand` viene de Wrath of the Lich King: OpenHand y OpenHandGlow existieron hasta que el
cliente las eliminó en 6.0.2 (Warlords). Hoy el juego usa otros cursores para las mismas situaciones, así
que el pack las recicla para los dos roles de selección que no tienen equivalente en el juego:

- `Hand` (Link Select) → `openhand-pulse`, un crossfade on/off de la mano abierta (5 frames, 140 ms).
- `UpArrow` (Alternate Select) → `openhand-small`, la mano chica (SmallOpenHand, agregada en Warlords
  6.1.0).
- `openhand-glow` es la variante con brillo, y `openhand` la mano estática: quedan como alternativas para
  cuando no querés animación.

Windows no tiene un rol de "mano abierta"; el mapeo la reparte entre Link y Alternate porque son los dos
roles de selección. El rol Help queda para el signo de pregunta, que es lo que Windows muestra ahí.

### Apuntar, mover y redimensionar

- `crosshairs`: agregado en Cataclysm para apuntar hechizos dirigidos al suelo; es un anillo dorado con
  el hotspot centrado (16,16).
- `cursormove`: las cuatro flechas de movimiento, de Vanilla (Wowpedia anota que en Vanilla las usaba el
  Issue Reporter). En el pack ocupa el rol Move.
- `size-left` y `size-right`: SizeLeft y SizeRight, agregados en Warlords 6.1.0. `size-right` va a la
  diagonal ↖↘ (SizeNWSE) y `size-left` a la ↗↙ (SizeNESW).
- `size-panel`: el cursor de resize genérico del cliente (Warlords), con un marco biselado; alternativa
  para Move y para las diagonales.
- `size-ns` y `size-we`: no existen en el juego. Se derivan del cursor Mover recortándolo en vertical y
  en horizontal (mismo hotspot 16,16, sin delay), para que el resize de bordes tenga el mismo lenguaje
  visual.

### Misiones y conversación

- `quest-start` (¡): misión nueva disponible; `quest-done` (?): misión para entregar; `quest-interact`:
  objeto de misión con el que se interactúa (Warlords 6.1.0).
- `campaign-quest` y `legendary-quest`: variantes de campaña y legendaria (Dragonflight, 10.0.0 y
  10.1.0).
- `talk`: el globo de conversación de Vanilla; es el que se usa para el rol Person.
- `inspect`: el cursor de inspeccionar a otro jugador (Vanilla); funciona como alternativa de Person
  porque "mirar a alguien" es lo más parecido a "seleccionar una persona".
- `mail`: la carta del buzón (Vanilla, arte actualizado en 10.0.7).

### Interacción con el mundo

- `gear`: el engranaje de interactuar con objetos del mundo (Cogwheel/Interact, 10.0.7).
- `pickup` (levantar objeto, Vanilla), `lootall` (lootear todo), `skin` (desollar), `mine` (minar),
  `herb` (herboristería), `fishing` (pescar; el arte actual es el anzuelo FishingHook, que reemplazó a la
  caña en 4.0.6) y `sawblade` (sierra, Warlords).
- `repair` (martillo de reparar), `flight` (ruta de vuelo) y `hearth` (piedra de hogar): los tres de
  Vanilla.

Ninguno de estos tiene un rol propio en Windows: están disponibles en el selector para que puedas darle
color a Help o Person con una interacción de mundo si te gusta más que el default.

### Comercio e inventario

- `buy` (comprar, Vanilla), `sell` (vender), `bag` (bolsa/inventario) y `lock` (candado, 10.0.7).
  `buy` usa el mismo arte que `bag`; es lo que hay en el cliente, no un error del pack.
- `unknown2`: el disco genérico del juego. No es "desconocido" en el pack: se usa como base del cursor
  Prohibido y como alternativa de Crosshair.
- `map-pin`: el pin de mapa de Shadowlands (9.0.1); es el default de Location Select.

### Arte propio y de terceros

- `custom-ibeam` y `custom-no` son los dos cursores dibujados por el proyecto: el I-beam de texto y el
  Prohibido. Se dibujaron en la paleta del juego; el Prohibido se arma con el disco `unknown2` más una
  barra diagonal oscura con borde dorado.
- Los `4u-*` son siete cursores animados de terceros (del pack cursors-4u): flechas con orbes que pulsan
  o ciclan color, una flecha con chispas y un ojo. Son las alternativas para cuando querés una flecha más
  parecida a la de Windows en vez del guante.
- Varias animaciones del pack son **derivadas**, no arte animado original del cliente: los crossfades de
  `gauntlet-cast`, `openhand-pulse` y el guante con orbes de `gauntlet-working` se armaron para este
  proyecto. Está marcado arriba, cursor por cursor.
- En resumen, el arte del pack es una mezcla: original del cliente, derivado del original (crossfades,
  recortes, el guante con orbes) y dibujado a mano para los dos roles que el juego no cubre. El detalle de
  qué es de quién está en [LICENSE → Arte de terceros](../LICENSE#arte-de-terceros).

## Casos raros

- **Hand y UpArrow casi no se ven en apps nativas.** La manito aparece sobre links, no sobre botones: la
  guía de UX de Microsoft reserva el hand pointer para "esto es un link y nada más", así que el Explorador
  y la configuración de Windows no la usan. UpArrow (Alternate Select) es peor: casi ningún programa pide
  ese rol, así que puede que nunca lo veas y que cambiarlo no tenga efecto visible.
- **AppStarting y Wait se confunden.** La diferencia es qué podés hacer: en AppStarting la ventana responde
  y podés seguir clickeando; en Wait no hay nada que clickear (literalmente no tiene hotspot). En la
  práctica muchas apps usan Wait para todo, incluso operaciones cortas, y AppStarting se ve sobre todo al
  abrir programas; si ves el mismo tipo de animación en los dos roles, es la app, no el mapeo.
- **Person casi no se usa.** Muy pocos programas piden `IDC_PERSON`; en el shell de Windows es raro. Si lo
  cambiás y nunca lo ves, no está roto.
- **Windows no tiene rol para "mano abierta" ni para "ojo".** La mano abierta se reparte entre Link (Hand)
  y Alternate (UpArrow), no en Help (ese rol es para el signo de pregunta). El ojo de `4u-wow-pointer-6` no
  está mapeado en ningún preset porque no hay rol de Windows que le corresponda; si te gusta, asignalo a
  mano a Person o Help.
- **El resize diagonal se dispara en las esquinas, no en los bordes.** SizeNWSE y SizeNESW aparecen al
  agarrar los vértices de una ventana redimensionable; los bordes rectos usan SizeNS y SizeWE. Si la
  ventana o el panel no es redimensionable, no aparece ninguno.
- **Muchos programas dibujan su propio cursor y no pasan por el esquema.** Juegos que capturan el mouse,
  Photoshop o CAD con pinceles propios, apps Electron que setean el cursor por CSS y cualquier programa que
  llame a `SetCursor` con un cursor propio: ahí el pack no se ve y no es un bug.
- **El hotspot viaja con el archivo.** Si importás un `.cur` o `.ani` con el hotspot mal puesto, el clic
  cae corrido aunque el dibujo se vea bien. La app muestra el hotspot en el preview y los del pack están
  verificados (ver [Hotspots y delays](#hotspots-y-delays)); antes de v1.3 las manos caían en un píxel
  transparente y cinco entradas con flecha en la esquina usaban el centro en vez de la punta.
- **Los nombres no siempre coinciden con la jerga.** "Working in Background", "Busy", "Alternate Select" y
  "Person Select" son los nombres de Microsoft, no lo que ves en el Panel de control: ahí los roles se
  llaman "Normal", "Ocupado", "Selección alternativa", etc. El ID interno (`Arrow`, `Wait`...) es el que usa
  el registro y el que la app muestra en la tabla de `--list`.

## Cómo cambiarlos

### Desde la app

1. Abrí la app. A la izquierda están los 17 roles en el orden de este documento, con un chip que muestra el
   estado real del registro: `activo`, `pendiente` o `no instalado`.
2. Elegí un rol a la izquierda. Con el teclado: **← →** o **↑ ↓** se mueven entre roles, **Home/End** van
   al primero y al último, y **PageUp/PageDown** saltan de a cinco. Tabulá para recorrer header → rail →
   detalle → selector → footer; el foco se marca con un anillo visible y **F1** abre la ayuda desde
   cualquier pantalla (salvo dentro de un campo de texto).
3. Mirá el detalle del centro: preview grande con el hotspot, zoom **− 6× +** y, si el cursor es animado, la
   tira de cuadros. Arriba del selector de la derecha están las pestañas **Todos**, **Animados**,
   **Recomendados**, **WoW** y **Propios**; en **Recomendados** ves solo los que la app sugiere para
   el rol elegido, y en **Propios** los que importaste.
4. Elegí un cursor a la derecha y apretá **Aplicar N cambios** en el pie. Si no hay nada del pack aplicado,
   el botón dice **Instalar los 17 cursores**. Elegir un cursor, cargar un preset o restablecer un rol solo
   cambia la asignación guardada en `config.json`; Windows no usa nada hasta que aplicás.
5. **Restablecer**, arriba del preview, vuelve al default de la librería para ese rol. Pide confirmación en
   dos pasos: el primer clic lo deja en **¿Restablecer?** y tenés unos segundos para confirmar; si no,
   vuelve atrás.
6. Si cerrás la ventana con cambios sin aplicar, la app te pregunta antes de salir.

El checkbox **Hotspot** marca en el preview la punta exacta con la que Windows posiciona el cursor. El menú
**⋯** del header tiene **Importar…**, **Abrir carpeta de cursores**, **Reparar archivos**, **Buscar
actualización ahora** y el tilde **Buscar actualizaciones al iniciar**.

Para importar un cursor propio, usá **⋯ → Importar…** (diálogo nativo de Windows) o arrastrá un `.cur` o un
`.ani` a la ventana. Se acepta `.cur` con imágenes DIB de 24 o 32 bpp y `.ani` RIFF ACON (hasta 240 frames
de 1 a 256 px por lado, 4 Mpx y 8 MB); conserva el hotspot y el delay del archivo original y aparece en
**Propios**.

### Presets

En el header están los presets:

- **WoW completo**: el mapeo de la primera tabla de este documento, con animaciones en Working in
  Background (`gauntlet-working`), Busy (`gauntlet-cast`) y Link Select (`openhand-pulse`).
- **Suave (sin animaciones)**: el mismo mapeo pero **sin ningún cursor animado**. Asigna `gauntlet` fijo en
  Normal Select, Working in Background y Busy; `openhand` fijo en Link Select; `cursormove` en Move,
  Vertical Resize y Horizontal Resize; y deja el resto igual que el preset completo (`quest-done`,
  `crosshairs`, `custom-ibeam`, `custom-no`, `size-right`, `size-left`, `openhand-small`, `talk`,
  `map-pin`).

Un preset cambia los 17 roles de una y no se aplica solo: después hay que **Aplicar**.

### Línea de comandos

La CLI sirve para scripts, para el Programador de tareas y para el autostart. El **primer**
argumento elige el comando; un argumento desconocido **o de más** imprime el uso corto en stderr y sale
con 2 (no abre la app). La referencia completa está en [USAGE.md](USAGE.md#línea-de-comandos).

| Comando | Qué hace |
|---|---|
| `wow-cursors.exe` | Abre la app. |
| `wow-cursors.exe --apply` | Aplica la configuración actual: escribe el registro y recarga los cursores. Es lo que corre el autostart. |
| `wow-cursors.exe --restore` | Vuelve al esquema anterior. Sin backup y sin esquema del pack no hace nada; con esquema del pack y sin backup pide `--force`. |
| `wow-cursors.exe --restore --force` | Restaura aunque falte el backup: si está incompleto vuelve solo los roles cuyo archivo existe; si no hay backup deja el esquema predeterminado de Windows. |
| `wow-cursors.exe --restore --dry-run` | Cuenta qué haría la restauración (y si apagaría *Reaplicar al iniciar sesión*) **sin tocar nada**. |
| `wow-cursors.exe --list` | Muestra rol → cursor asignado → estado, calculado del registro. |
| `wow-cursors.exe --export <carpeta>` | Escribe los 17 `.cur`/`.ani` con la asignación actual, sin tocar el registro. |
| `wow-cursors.exe --screenshot <png>` | Captura la UI a un PNG en una ventana fuera de pantalla, oculta y sin foco. Acepta `--size WxH`. |
| `wow-cursors.exe --version` (`-V`) | Imprime `WoW Cursors v<versión>` (la de `app/Cargo.toml`). |
| `wow-cursors.exe --help` (`-h`) | Imprime la versión y el uso con los comandos. |

Códigos de salida: `0` todo bien; `1` error de ejecución (no se pudo escribir un archivo, el registro o la
configuración, o la restauración no pudo completarse); `2` error de uso (argumento inválido o de más,
falta la carpeta de `--export`, sintaxis inválida de `--screenshot`) o `--restore` sin backup cuando
hace falta `--force`.

No hay un flag para cambiar un rol suelto: eso se hace en la app y después se aplica (o se usa `--apply`
para reaplicar lo que ya estaba elegido).

```powershell
# backup de los 17 cursores con la asignación actual
.\wow-cursors.exe --export C:\Backup\cursores-wow

# reaplicar sin abrir la ventana (Programador de tareas)
.\wow-cursors.exe --apply

# volver al esquema anterior aunque falte el backup
.\wow-cursors.exe --restore --force
```

### Si querés volver atrás

**Restaurar Windows** (o `--restore`) pide confirmación, muestra la fecha del backup y apaga **Reaplicar al
iniciar sesión** para que el pack no vuelva solo. Vuelve al esquema previo si hay backup; si el esquema
activo es del pack y no hay backup, deja el esquema predeterminado de Windows (por CLI: `--restore
--force`). Si el backup apunta a archivos que ya no existen, no toca nada y te avisa.

Restaurar no borra los archivos generados: quedan huérfanos y los limpia **Reparar archivos** (o los borrás
a mano). El backup se guarda al aplicar y no se pisa si el esquema actual ya era *WoW Cursors*.

## Fuentes

- [About Cursors (Win32)](https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors): tabla de
  constantes `IDC_*`, definición de hotspot y formatos `.cur`/`.ani`.
- [Cursors overview (Win32)](https://learn.microsoft.com/en-us/windows/win32/menurc/cursors): qué es un
  cursor y cómo lo piden las apps (`SetCursor`, `WM_SETCURSOR`).
- [Mouse Interaction (Windows UX Guidelines)](https://learn.microsoft.com/en-us/windows/win32/uxguide/inter-mouse):
  cuándo va el busy pointer vs. working in background, el hand pointer solo para links y la ausencia de
  hotspot en Busy.
- [LoadCursorW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-loadcursorw): carga
  de cursores predefinidos del sistema.
- [Wowpedia: Cursor](https://wowpedia.fandom.com/wiki/Cursor): catálogo de cursores de WoW y en qué parche
  apareció o se eliminó cada uno (OpenHand, removida en 6.0.2; SizeLeft/SizeRight y SmallOpenHand en 6.1.0;
  Map pin en 9.0.1; Cogwheel/Interact y Lock en 10.0.7).
- [Wowpedia: API SetCursor](https://wowpedia.fandom.com/wiki/API_SetCursor): cómo el juego cambia el cursor
  según lo que apuntás.
