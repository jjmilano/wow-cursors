<div align="center">

<img src="docs/banner.png" alt="WoW Cursors" width="900">

**Los 17 roles de cursor de Windows, con arte de World of Warcraft**<br>
_con una app nativa en Rust para elegirlos, previsualizarlos y aplicarlos en un clic._

<a href="https://github.com/jjmilano/wow-cursors/releases/latest"><img alt="Descargar" src="https://img.shields.io/badge/descargar-.zip-f4d68b?style=for-the-badge"></a>

<img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%2F11-0078D4?logo=windows11&logoColor=white">
<img alt="Rust" src="https://img.shields.io/badge/Rust-egui%2Feframe-1f1f1f?logo=rust">
<img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-c9a227">
<a href="https://github.com/jjmilano/wow-cursors/actions"><img alt="CI" src="https://img.shields.io/badge/CI-GitHub%20Actions-2088FF?logo=githubactions&logoColor=white"></a>

Windows 10/11 x64 · un solo `.exe` portable, sin instalador ni permisos de administrador.

</div>

---

## Qué es

Windows tiene **17 roles de cursor**, y cada uno aparece en un momento distinto: apuntar, escribir,
redimensionar, esperar, arrastrar, abrir un link... Un pack que solo cambia "la flecha" y "la manito"
deja los otros 15 con los cursores de Windows, y ahí es donde se siente raro.

**WoW Cursors** cubre los 17 con arte de World of Warcraft donde existe y arte dibujado en la paleta
del juego donde el juego no tiene nada. Y trae una app nativa para elegirlos, previsualizarlos y
aplicarlos sin tocar archivos a mano.

- **48 cursores**: 39 con arte de WoW (auténtico del cliente o derivado del original), 7 animados de
  cursors-4u y 2 dibujados en la paleta del juego (I-beam y prohibido). Diez son animados.
- **Los 17 roles completos**, con hotspots reales (la punta del guante, la punta del dedo de la mano,
  el centro de la mira...).
- **`.cur` multi-tamaño** (16/24/32/48 px) y **`.ani` con cada frame en esos tamaños**, para que
  Windows elija la imagen más cercana en vez de estirar una chica.
- **Interfaz nueva, estilo Warcraft III**: header con el wordmark y los presets, rail de roles con
  su chip de estado, detalle con preview, hotspot, zoom y cuadros, selector con los recomendados y los
  filtros **Todos / Animados / Recomendados / WoW / Propios**, y footer con el CTA de aplicar. 18
  texturas 9-slice propias (MIT), Cinzel y Lato, y un layout que se adapta desde 860×540.
- **Todo desde la app**: presets, restablecer un rol, backup/restaurar, importar cursores propios,
  exportar, reparar archivos y reaplicar al iniciar sesión.
- **También por línea de comandos**: `--apply`, `--restore`, `--list`, `--export`, `--version` y un
  modo de captura `--screenshot` para QA y documentación.
- **Accesible y usable con teclado**: foco visible, lectores de pantalla y navegación con flechas,
  Home/End y PageUp/PageDown; **F1** abre la ayuda y el orden de Tab es header → rail → detalle →
  selector → footer.
- **Un solo `.exe`**: nativo (Rust + egui/eframe), portable, sin instalador y sin permisos de
  administrador.

## Captura

<div align="center">
<img src="docs/app.png" alt="La app de WoW Cursors" width="900">
</div>

La ventana está armada como el marco de una interfaz del juego: **header** con el wordmark y los
presets, **rail** de roles con su cursor y su chip de estado a la izquierda, **detalle** del rol
elegido al centro (preview grande, hotspot, zoom y cuadros del cursor) y **selector** con los
recomendados y los filtros **Todos**, **Animados**, **Recomendados**, **WoW** y **Propios** a la
derecha. El **footer** tiene el botón para aplicar los
cambios pendientes, el estado del esquema, el checkbox de autostart y la versión.

La captura es a 1280×800; el layout también se verificó a 960×640 y 860×540: a 1180 px el rail y el
detalle se angostan, a 1120 el footer pasa a dos filas y a 620 las tabs se compactan (con fundido y
chevrons). A 860×540 el estante de **Recomendados** se colapsa en un header accionable
**RECOMENDADOS · N** + **Mostrar**, para que entre una fila completa de la grilla.

## Descarga e instalación

1. Entrá a **[GitHub Releases](https://github.com/jjmilano/wow-cursors/releases/latest)** y bajá el
   zip de la última versión: `wow-cursors-<versión>-win64.zip`.
2. Descomprimilo en la carpeta que quieras (el Escritorio, `C:\Tools\...`, un pendrive). El zip trae
   `wow-cursors.exe`, `SHA256SUMS.txt`, este README, `LICENSE`, `THIRD-PARTY-NOTICES.md`, `docs/`
   y `licenses/` con el texto OFL de las fuentes que van embebidas en el binario.
3. Ejecutá `wow-cursors.exe`.

La app es **portable**: la librería de cursores y los frames van embebidos en el `.exe`, así que no
necesita la carpeta `assets/` al lado ni instalar Rust, Python ni nada del repo.

> **SmartScreen:** la primera vez Windows puede mostrar *"Windows protegió tu PC"* porque el binario
> no está firmado. Es esperable: *Más información → Ejecutar de todas formas*. El código es MIT y
> está en este repo.

### Requisitos

- **Windows 10 u 11 de 64 bits.**
- **OpenGL 3.3** en el controlador de video: la app dibuja con wgpu sobre el backend GL (el más rápido
  para arrancar). Los drivers de NVIDIA, AMD e Intel lo traen; en una VM, una sesión RDP o un Windows
  Server con el driver genérico puede faltar y la app se relanza sola con el backend automático
  (ver [BUILD.md](docs/BUILD.md#backend-gráfico-y-wowc_backend)).
- No pide permisos de administrador: escribe solo en tu usuario (`HKCU` y las carpetas de tu perfil).
- A escalas de 125% o más la ventana se ajusta sola al DPI.
- Internet solo hace falta para el chequeo de actualizaciones, que es opcional.

### Verificar la descarga (SHA-256)

El zip trae un `SHA256SUMS.txt` con el hash SHA-256 del `.exe` (y en Releases también está el hash
del propio zip). Para verificar que la descarga no se modificó, abrí PowerShell en la carpeta donde
descomprimiste y corré:

```powershell
Get-Content .\SHA256SUMS.txt
Get-FileHash .\wow-cursors.exe -Algorithm SHA256
```

El campo `Hash` de `Get-FileHash` tiene que coincidir con el del `SHA256SUMS.txt` (no importan las
mayúsculas ni los espacios). Si no coincide, bajá el zip de nuevo: algo se modificó en el camino.

## Primeros pasos

La guía completa de la app y de la CLI está en **[docs/USAGE.md](docs/USAGE.md)**. Resumen:

### Aplicar y leer los chips

Abrí la app, elegí un rol a la izquierda (o movete con el teclado), mirá el detalle del centro y
elegí un cursor a la derecha (o quedate con el recomendado). Cuando estés listo, apretá **Aplicar N
cambios** en el pie; si ya está todo aplicado el botón dice **Reaplicar**. La primera vez, si no hay
nada del pack aplicado, el pie dice **Instalar los 17 cursores**.

Al lado de cada rol hay un chip con el **estado real del registro**, no con lo que la app cree:

- `activo` (verde): `HKCU\Control Panel\Cursors` apunta justo al archivo del cursor asignado.
- `pendiente` (amarillo): el registro apunta a otro cursor del pack. Elegiste uno nuevo y todavía
  no aplicaste, o Windows lo cambió por atrás.
- `no instalado` (gris): el registro no apunta a ningún archivo de WoW Cursors para ese rol; se usa
  el cursor de Windows (o el que hubiera antes).

**Qué hace Aplicar:** genera los 17 archivos en
`%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\`, guarda el backup del esquema previo si
todavía no hay uno, escribe los 17 valores en el registro y recarga los cursores. Si algo falla a
mitad de camino, revierte lo que ya escribió: no deja el registro a medio aplicar.

Si Windows no recarga los cursores, la app lo dice sin exagerar: el pie muestra **Aplicado sin
recarga** (no *Todo aplicado*) porque el esquema vale igual en el próximo inicio de sesión. Cerrá y
abrí una app (o cerrá sesión y volvé a entrar) y quedan andando.

> Elegir un cursor, cargar un preset o restablecer un rol **solo cambia la asignación** guardada en
> `%APPDATA%\WoWCursors\config.json`. Para que Windows los use, siempre falta **Aplicar**.

### Presets, restablecer y preview

En la barra superior están los presets **WoW completo** (con animaciones) y **Suave (sin
animaciones)**; cambian los 17 roles de una y después hay que Aplicar. Para un solo rol,
**Restablecer** (arriba del preview) vuelve al default de la librería y pide confirmación en dos
pasos. El checkbox **Hotspot** marca la punta exacta con la que Windows posiciona el cursor, el zoom
**− 6× +** agranda el dibujo y los cursores animados muestran la tira de cuadros.

### Importar tus propios cursores

Abrí **⋯ → Importar…** y elegí el archivo en el diálogo de Windows, o arrastrá un `.cur` o un
`.ani` a la ventana (hay un overlay mientras arrastrás). Se acepta `.cur` con imágenes DIB de 24 o
32 bpp y `.ani` RIFF ACON (hasta 8 MB, 240 frames, 4 Mpx y 256 px por lado); si algo no cumple, la
app dice **No se importó: …** con el motivo y no guarda nada. Los frames se convierten a PNG en
`%APPDATA%\WoWCursors\user_frames\`, la entrada se guarda en `config.json` y el cursor aparece en
el filtro **Propios**. Conserva el hotspot y el delay del archivo original, y no modifica tu
archivo.

### Exportar los 17

```powershell
.\wow-cursors.exe --export C:\Backup\cursores-wow
```

Escribe los 17 archivos (`wow-arrow-gauntlet.cur`, `wow-help-quest-done.cur`,
`wow-hand-openhand-pulse.ani`...) con la asignación actual, **sin tocar el registro**. Sirve para
backup, para compartir el pack o para asignarlos a mano en *Panel de control → Mouse → Punteros* en
otra máquina.

### Restaurar y backup automático

La primera vez que aplicás, la app guarda el **esquema previo** (los 17 valores y el nombre del
esquema) en `config.json`, con la fecha en que lo capturó. Ese backup **es tu punto de restauración
original**: no se recaptura ni se pisa, y si tiene más de 30 días la app lo conserva y te avisa que
es viejo.

**Restaurar Windows** (o `wow-cursors.exe --restore`) **siempre pide confirmación**, muestra la
fecha del backup y apaga **Reaplicar al iniciar sesión**. Si el backup apunta a archivos que ya no
existen, no toca nada y lo avisa; por CLI, `--restore --force` restaura solo los roles cuyo archivo
existe y deja el resto como está. Si nunca aplicaste y el esquema no es del pack, no hay nada que
restaurar; si el esquema activo es del pack pero no hay backup (por ejemplo borraste
`config.json`), deja los punteros predeterminados de Windows (por CLI, eso es `--restore --force`).

Una restauración completa consume el backup (se borra de `config.json`); una parcial lo conserva
para reintentar. Restaurar no borra los archivos generados: quedan huérfanos y los limpia **Reparar
archivos**.

### Reaplicar al iniciar sesión

En el pie hay un checkbox: **Reaplicar al iniciar sesión**. Escribe un valor en
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` que corre `wow-cursors.exe --apply` cada
vez que entrás a Windows. Si movés el `.exe`, destildá y volvé a tildar el checkbox desde la nueva
ubicación. Restaurar Windows lo apaga solo.

### Reparar archivos y buscar actualizaciones

**⋯ → Reparar archivos** limpia los `.cur` y `.ani` huérfanos y avisa si el registro apunta a
algún archivo que no existe; si aparecen faltantes, volvé a **Aplicar** para regenerarlos. En el
mismo menú, **Buscar actualización ahora** consulta GitHub con `curl.exe` y solo avisa si hay una
versión nueva (no descarga ni instala nada). El chequeo automático al abrir se apaga con el tilde
**Buscar actualizaciones al iniciar**.

## Los 17 roles

Windows llama a cada rol de una forma y lo usa en un momento distinto. Este es el mapeo por defecto
de la librería, que es el preset **WoW completo**:

| Rol de Windows | Se usa cuando... | Cursor por defecto | Por qué |
|---|---|---|---|
| **Normal Select** (`Arrow`) | el mouse está sobre el escritorio o un panel | **Guante de WoW** (`gauntlet`) | El cursor clásico de WoW desde Vanilla |
| **Help Select** (`Help`) | sobre una ayuda o un botón "?" | **Signo de pregunta** (`quest-done`) | En WoW el "?" es "andá a entregar la misión" |
| **Working in Background** (`AppStarting`) | un programa está arrancando y el mouse sigue libre | **Guante trabajando** (`gauntlet-working`, animado) | Guante con orbes girando, 12 frames |
| **Busy** (`Wait`) | el sistema está ocupado y no acepta input | **Guante casteando** (`gauntlet-cast`, animado) | Glow azul de casteo, 6 frames |
| **Precision Select** (`Crosshair`) | herramientas de dibujo o para apuntar | **Mira** (`crosshairs`) | Anillo dorado de apuntar al suelo (Cata) |
| **Text Select** (`IBeam`) | el mouse está sobre texto editable | **I-beam dorado** (`custom-ibeam`) | Dibujado en la paleta de WoW |
| **Handwriting** (`NWPen`) | con lápiz o tableta | **I-beam dorado** (`custom-ibeam`) | Mismo I-beam: WoW no tiene cursor de tableta |
| **Unavailable** (`No`) | una operación no se puede hacer ahí | **Prohibido** (`custom-no`) | Anillo de WoW + barra de prohibido |
| **Move** (`SizeAll`) | mover ventanas desde un borde/divisor, o en modo mover | **Mover** (`cursormove`) | Las 4 flechas de mover (Vanilla) |
| **Vertical Resize** (`SizeNS`) | borde superior o inferior de una ventana | **Resize vertical** (`size-ns`) | Recorte vertical del cursor Mover |
| **Horizontal Resize** (`SizeWE`) | borde izquierdo o derecho de una ventana | **Resize horizontal** (`size-we`) | Recorte horizontal del cursor Mover |
| **Diagonal Resize 1** (`SizeNWSE`) | esquina arriba-izquierda / abajo-derecha | **Flecha diagonal 2** (`size-right`, ↖↘) | Arte auténtico de resize (WoD) |
| **Diagonal Resize 2** (`SizeNESW`) | esquina arriba-derecha / abajo-izquierda | **Flecha diagonal 1** (`size-left`, ↗↙) | Arte auténtico de resize (WoD) |
| **Alternate Select** (`UpArrow`) | casi nunca: Windows lo reserva para una selección alternativa | **Mano chica** (`openhand-small`) | La mano abierta chica (WoD) |
| **Link Select** (`Hand`) | sobre un link o hipervínculo | **Mano abierta alt** (`openhand-pulse`, animado) | La manito de WoW con pulso de brillo, 5 frames |
| **Person Select** (`Person`) | seleccionar una persona o NPC | **Globo de diálogo** (`talk`) | Globo de diálogo (Vanilla) |
| **Location Select** (`Pin`) | elegir una ubicación | **Pin de mapa** (`map-pin`) | Pin de mapa (Shadowlands) |

La idea del mapeo es que se sienta WoW sin romper nada: donde el juego no tiene un cursor propio
(escribir, redimensionar, prohibido) se usa arte dibujado en la misma paleta o un recorte del cursor
que sí existe. El panel izquierdo de la app lista los 17 roles en este mismo orden.

Detalle de cada rol (cuándo se dispara exactamente, alternativas recomendadas, hotspots y fuentes):
[docs/ROLES.md](docs/ROLES.md).

<div align="center">
<img src="docs/demo.gif" alt="Demo de WoW Cursors" width="800"><br>
<sub>Recorrer los roles: preview con hotspot, cuadros animados y estado del registro.</sub>
</div>

<div align="center">
<img src="docs/roles.png" alt="Los 17 cursores del pack" width="900"><br>
<sub>Los 17 cursores del preset WoW completo, uno por rol.</sub>
</div>

## Línea de comandos

La app también se puede manejar sin abrir la ventana. Sirve para scripts, para una tarea programada o
para el autostart. La referencia completa (comportamiento, códigos de salida y modo captura) está en
**[docs/USAGE.md](docs/USAGE.md#línea-de-comandos)**.

| Comando | Qué hace |
|---|---|
| `wow-cursors.exe` | Abre la app (lo mismo que un doble clic en el `.exe`). |
| `--apply` | Aplica la configuración actual: escribe el registro y recarga los cursores. Es lo que corre el autostart. |
| `--restore [--force] [--dry-run]` | Vuelve a tu esquema de Windows. `--force` restaura solo los roles cuyo archivo existe (o los punteros por defecto si no hay backup); `--dry-run` no toca nada y cuenta qué haría. |
| `--list` | Muestra una tabla con **rol → cursor asignado → estado** (activo/pendiente/no instalado), calculada del registro igual que los chips. |
| `--export <carpeta>` | Escribe los 17 `.cur`/`.ani` en la carpeta, **sin tocar el registro**. Crea la carpeta si no existe. |
| `--screenshot <png> [--size 1280x800]` | Captura la UI a un PNG **sin abrir ventana visible**: ventana fuera de pantalla, oculta y sin foco (no te roba el mouse). Es para QA y documentación. |
| `--version` (`-V`) | Imprime `WoW Cursors v<versión>` (la versión de `app/Cargo.toml`). |
| `--help` (`-h`) | Imprime la versión y el uso con los comandos. |

Notas:

- El **primer argumento** elige el comando. `--restore` además lee `--force`/`--dry-run`, y
  `--export` toma la carpeta del argumento siguiente.
- Un argumento desconocido —o de más— imprime el uso corto en stderr y sale con 2: no abre la app.
  Cada comando acepta solo sus propios argumentos (por ejemplo, `--list foo` es error de uso).
- `--apply`, `--restore`, `--list` y `--export` no abren ventana: ejecutan y salen.
- `--screenshot` es un **modo aparte**: no aplica nada, abre la app fuera de pantalla, escribe el PNG
  y sale. Tamaño de `860x540` a `4096x4096`.

**Códigos de salida:** `0` todo bien; `1` error de ejecución (no se pudo escribir un archivo, el
registro o la configuración, o la restauración no pudo completarse); `2` error de uso (argumento
inválido o de más, falta la carpeta de `--export`, sintaxis inválida de `--screenshot`, o
`--restore` sin backup cuando hace falta `--force`).

```powershell
# aplica lo que tengas elegido (sirve para el Programador de tareas)
.\wow-cursors.exe --apply

# ¿qué está puesto ahora?
.\wow-cursors.exe --list

# backup de los 17 archivos, sin tocar el registro
.\wow-cursors.exe --export C:\Backup\cursores-wow

# ver qué haría una restauración, sin tocar nada
.\wow-cursors.exe --restore --dry-run

# volver al esquema anterior aunque falte el backup
.\wow-cursors.exe --restore --force
```

## Qué toca en el sistema

Todo queda en tu usuario. La app **no pide administrador**, no instala servicios y no toca archivos
de Windows.

| Qué | Dónde |
|---|---|
| Cursores generados | `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\wow-<rol>-<cursor>.cur` o `.ani` |
| Config, asignación y backup | `%APPDATA%\WoWCursors\config.json` |
| Frames de los cursores importados | `%APPDATA%\WoWCursors\user_frames\` |
| Esquema activo | `HKCU\Control Panel\Cursors` (17 valores + nombre del esquema) |
| Esquema registrado | `HKCU\Control Panel\Cursors\Schemes`, valor `WoW Cursors` |
| Autostart (si está tildado) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valor `WoWCursors` |

Los cursores se escriben como `REG_EXPAND_SZ` con la ruta completa, para que Windows los resuelva
aunque cambie la letra del disco. Los archivos y la configuración se escriben de forma atómica: si
algo falla, no queda un archivo a medias.

Para **desinstalar**: primero **Restaurar Windows** (si no, el registro queda apuntando a archivos
que ya no existen), después borrá el `.exe` y, si querés, las dos carpetas de datos de la tabla.

> **Nota técnica:** en Windows 11, `SystemParametersInfo(SPI_SETCURSORS)` con `SPIF_UPDATEINIFILE`
> falla. La app escribe el registro primero y después recarga con solo `SPIF_SENDCHANGE`; si aun así
> Windows no recarga, se soluciona cerrando y abriendo una app, o cerrando sesión.

## Privacidad

La app no tiene telemetría, no manda analíticas y no sube tu configuración ni tus cursores. Lo único
que sale a internet es el **chequeo de actualizaciones**, y solo si está habilitado:

- Hace un `GET` a `https://api.github.com/repos/jjmilano/wow-cursors/releases/latest` con el
  `User-Agent` `WoW-Cursors/<versión>` (timeout de 8 s y límite de tamaño en la respuesta).
- Lee únicamente el campo `tag_name` de la respuesta. No descarga ni ejecuta nada.
- Como cualquier pedido HTTP, GitHub ve tu dirección IP y los encabezados estándar; no hay cookies ni
  login.
- El chequeo automático corre unos segundos después de abrir la app, solo con el tilde
  **Buscar actualizaciones al iniciar** activado (viene activado por defecto). Se apaga desde el menú
  **⋯**, y el chequeo manual sigue disponible ahí mismo.
- Sin internet la app funciona igual; el chequeo avisa *"No pude chequear actualizaciones"* y listo.

La preferencia queda en `config.json` (`check_updates`), así que también se puede editar a mano con
la app cerrada.

## FAQ

### ¿Puedo usar un cursor distinto en cada aplicación?

No: Windows maneja **un esquema global por rol**, no por programa. Algunas apps igual dibujan su propio
cursor (juegos con mouse capturado, Photoshop o CAD con pinceles propios, apps web que lo cambian por
CSS) y ahí el pack no se ve. Es una limitación de Windows, no de la app; el detalle está en
[Solución de problemas](#windows-ignora-algunos-cursores).

### ¿Qué significan el `?`, el `!` y los otros símbolos de la librería?

Los signos y objetos de WoW no son "decoración": cada uno tiene un significado en el juego y el pack lo
aprovecha para un rol (el `?` de misión entregada va a Help, el globo de diálogo va a Person). Están
todos explicados en [docs/ROLES.md](docs/ROLES.md#qué-significa-cada-cursor-de-wow).

### ¿Cómo hago un backup de mis cursores actuales?

La app guarda sola el backup del esquema anterior la primera vez que aplicás (y no lo pisa después),
pero para tener una copia aparte usá **Exportar** o `--export`:

```powershell
.\wow-cursors.exe --export C:\Backup\cursores-wow
```

Eso escribe los 17 `.cur`/`.ani` de la asignación actual sin tocar el registro. También podés copiar
`%APPDATA%\WoWCursors\config.json`, que tiene el backup del esquema previo y la asignación.

### ¿Cómo vuelvo a mis cursores anteriores?

**Restaurar Windows** en el pie de la app (siempre pide confirmación y apaga el autostart), o
`wow-cursors.exe --restore`. Si el backup apunta a archivos que ya no existen, corre
`--restore --force` para volver solo los roles que tienen archivo. Si borraste `config.json` y el
esquema activo es del pack, la app deja el esquema predeterminado de Windows; por CLI eso es
`--restore --force`. Sin la app: *Panel de control → Mouse → Punteros → Esquema → Windows
predeterminado*.

### ¿Puedo mover el `.exe` a otra carpeta?

Sí. Si tenías tildado **Reaplicar al iniciar sesión**, después de moverlo destildá y volvé a tildar el
checkbox desde la nueva ubicación (guarda la ruta del ejecutable). El esquema y los cursores generados
no dependen de dónde esté el `.exe`.

### ¿Por qué los cursores se ven algo pixelados en pantallas grandes?

El arte original de WoW es de 32×32 px, y el pack trae versiones de 16, 24, 32 y 48 px para que Windows
elija la más cercana. A escalas muy altas (200% o más) Windows puede estirar el dibujo de 32 px y se
nota un poco; es el límite del arte original, no un error de la app. Ver
[Solución de problemas](#el-cursor-se-ve-grande-o-pixelado).

## Solución de problemas

### La app no abre o queda en una pantalla en blanco

La app dibuja con **OpenGL 3.3** (ver [docs/BUILD.md](docs/BUILD.md#backend-gráfico-y-wowc_backend)).
Si el controlador de video no lo soporta —máquinas virtuales, sesiones RDP, Windows Server con el
driver genérico *GDI Generic*— el backend GL falla y la app **se relanza sola** con el backend
automático; si la abriste desde una consola, vas a ver el aviso *"No pude abrir la GUI con OpenGL;
reintento con el backend automático (…)."*

Si aun así no abre, forzá el backend a mano en PowerShell:

```powershell
$env:WOWC_BACKEND = 'auto'
.\wow-cursors.exe
```

`auto` deja que wgpu elija entre Vulkan, DX12 y GL; también podés probar `vulkan` o `dx12`. Para
que quede fijo, creá una variable de entorno de usuario llamada `WOWC_BACKEND` con el valor que te
funcione (`auto`, `vulkan` o `dx12`). Sin variable, el default es GL.

### Windows no cambia los cursores al Aplicar

La app escribe bien el registro, pero Windows a veces no recarga el esquema en el acto. Probá en
orden:

1. Cerrá y abrí cualquier app (Explorador, navegador) para forzar el repintado.
2. Cerrá sesión y volvé a entrar, o reiniciá.
3. Volvé a apretar **Aplicar**. El registro se reescribe; no se rompe nada.
4. Revisá que no haya otro programa de personalización (temas, "cursor packs", Razer/Logitech,
   Stardock) aplicando su esquema encima. Si lo hay, desactivalo o usá el autostart.

### Después de actualizar, los cursores viejos siguen ahí

Los archivos ya instalados en `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\` no se
refrescan solos: si una versión nueva corrige hotspots o delays, apretá **Aplicar** una vez (o corré
`wow-cursors.exe --apply`) para regenerarlos. Si tenías **Reaplicar al iniciar sesión** activo, el
próximo inicio de sesión lo hace solo.

### Windows ignora algunos cursores

Windows 10/11 tiene ajustes de accesibilidad que **pisan** el esquema: tamaño del puntero distinto del
normal, colores de contraste o "puntero táctil". Si están activos, Windows reemplaza el cursor por uno
propio según el rol. Dejá el tamaño en el valor por defecto y el esquema de colores en "Ninguno".

También puede pasar si otra app cambió el esquema después de aplicar, o si el archivo apuntado ya no
existe (por ejemplo, borraste la carpeta de cursores a mano). En ese caso **Reparar archivos** avisa y
**Aplicar** regenera los archivos.

### El cursor se ve grande o pixelado

Windows dibuja los cursores a 32×32 px a 100% de escala (más grande si subís el DPI). Por eso los
`.cur` del pack incluyen versiones de **16, 24, 32 y 48 px**, y los `.ani` tienen cada frame en esos
tamaños: Windows elige la más cercana y no tiene que escalar una imagen chica. Aun así, el arte original
es de 32 px, así que a escalas muy altas el de 48 px puede verse un poco blando. Si usás un cursor
importado que traía un solo tamaño grande, también puede verse blando en 100%: es del archivo original,
no del pack.

### Se perdió el esquema o desinstalé y quedaron cursores raros

El esquema vive en el registro y apunta a archivos de `%LOCALAPPDATA%\`. Si borrás el `.exe` o la
carpeta **sin restaurar**, el registro sigue apuntando a rutas que ya no existen y Windows cae al
cursor por defecto rol por rol. Para volver atrás:

- **Restaurar Windows** en la app, o `wow-cursors.exe --restore`: usa el backup del esquema previo
  guardado en `config.json`; si nunca aplicaste, deja el esquema de Windows.
- Si el backup apunta a archivos que ya no existen, la app no toca nada y te avisa; `--restore
  --force` vuelve los roles que sí tienen archivo, o el predeterminado de Windows si no hay backup.
- Sin la app: *Panel de control → Mouse → Punteros → Esquema* y elegí **Windows predeterminado**
  (o *Ninguno*), después Aceptar.
- Si borraste `config.json`, el backup se perdió: no hay forma de recuperar el esquema exacto que
  tenías, pero el predeterminado de Windows siempre está disponible. Con la app: Restaurar Windows te
  pide confirmación y deja el esquema de Windows; por CLI: `--restore --force`.

### SmartScreen o el antivirus bloquean el .exe

El binario no está firmado (firmar cuesta y el proyecto es un fan project). SmartScreen muestra
*Más información → Ejecutar de todas formas*. Si el antivirus lo marca, agregá una exclusión; el
código es MIT y el zip trae el hash SHA-256 para verificar que no se modificó.

### No puedo importar mi .cur

Se aceptan `.cur` con imágenes DIB de 24 o 32 bpp y `.ani` RIFF ACON (hasta 240 frames, 1–256 px por
lado, 8 MB y 4 Mpx en total). Los `.cur` viejos de 1, 4 u 8 bpp, o los que usan PNG comprimido dentro
del `.cur`, no están soportados. Convertilos a 32 bpp con un editor de imágenes o usá directamente un
`.ani`.

### "No pude chequear actualizaciones"

El chequeo usa `curl.exe` (viene con Windows 10/11) contra la API de GitHub, así que necesita internet
y que el firewall deje salir al proceso. GitHub también limita la cantidad de pedidos por hora sin
autenticación: si falla, no pasa nada, probá más tarde o bajá la versión desde
[Releases](https://github.com/jjmilano/wow-cursors/releases/latest).

## Compilar desde el código

Hace falta **Windows 10/11 x64**, **Rust** con el toolchain MSVC y los **Build Tools de Visual
Studio** (componente *Desktop development with C++*). El repo fija la versión de Rust en
`rust-toolchain.toml`, así que `cargo` usa sola la que corresponde.

```powershell
git clone https://github.com/jjmilano/wow-cursors.git
cd wow-cursors
cargo build --release --manifest-path app/Cargo.toml
```

El binario queda en `app\target\release\wow-cursors.exe` y funciona solo: la librería y los frames
van embebidos en el `.exe` con `include_dir`.

Tests, formato, clippy, empaquetado del zip y workflows de CI/release están explicados en
**[docs/BUILD.md](docs/BUILD.md)**.

## Estructura del repo

```
wow-cursors/
├─ app/                 app en Rust/egui: src/, assets/library.json y assets/fonts/
├─ app/tests/           tests de integración de la CLI (Rust)
├─ docs/                USAGE.md, BUILD.md, ROLES.md, CHANGELOG.md y las imágenes del README
├─ docs/licenses/       avisos de licencia de las dependencias (tabla de crates)
├─ tools/               scripts de generación, verificación, capturas y empaquetado
├─ pack/                pack original de .cur/.ani (legado: la app no lo usa)
├─ png/                 PNG fuente descargados de Wowpedia
├─ css/                 estilos de cursors-4u para el arte animado
├─ preview/             contact sheets e informes de auditoría (local, fuera de git)
├─ dist/                zips de release (fuera de git)
└─ .github/workflows/   CI y release de GitHub Actions
```

## Fuentes, créditos y licencias

- **Arte de Blizzard**: los cursores salen de los íconos de cursor del cliente de World of Warcraft,
  publicados por la comunidad en **Wowpedia/Fandom** (*Category:WoW_Icons:_Cursor*, unos 170 PNG). Se
  usa el estado "on" del ícono cuando aplica.
- **Animados alternativos**: 7 cursores animados de **cursors-4u.com** (sección World of Warcraft),
  elegidos para los roles donde el juego no tiene animación.
- **Arte propio**: el I-beam dorado y el cursor de prohibido se armaron en la paleta del juego (el
  Prohibido usa el disco `unknown2` como base). Los resize vertical y horizontal son recortes del
  cursor **Mover**.
- Los cursores de resize diagonales son arte de **WoD** y la mira es de **Cata**: son anacronismos
  conscientes, elegidos porque son los que mejor se leen en Windows.
- **Fuentes**: la app embebe **Cinzel** y **Lato** (SIL Open Font License 1.1) y las fuentes por
  defecto de egui/epaint (Hack, Noto Emoji, Ubuntu Light, emoji-icon-font) con sus propias licencias.
- **Código**: MIT © 2026 jjmilano. Ver [`LICENSE`](LICENSE).

Los textos completos de las licencias de fuentes y dependencias están en
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) (va en el zip junto con `licenses/`), y la tabla
completa de crates está en [`docs/licenses/CRATES.md`](docs/licenses/CRATES.md).

> **Aviso**: el arte de terceros (Blizzard y cursors-4u) **no** está cubierto por la licencia MIT,
> que aplica solo al código. Este es un proyecto fan, no comercial y no afiliado a Blizzard
> Entertainment. World of Warcraft y sus íconos son propiedad de Blizzard. Detalle en
> [LICENSE → Arte de terceros](LICENSE#arte-de-terceros).

Gracias a Wowpedia/Fandom y a cursors-4u por mantener ese material disponible.

## Estado y roadmap

La app cubre los 17 roles y el pack de 48 cursores, con presets, backup/restauración, import/export,
autostart, chequeo de actualizaciones y CLI. Los cambios de cada versión están en
[`docs/CHANGELOG.md`](docs/CHANGELOG.md); la versión que tenés se ve en el pie de la app o con
`--version`.

Ideas para más adelante: firmar el `.exe` para evitar SmartScreen, actualización integrada que baje y
reemplace el binario, borrar cursores importados desde la UI, más presets y más arte, y traducción de
la interfaz.

## Licencia

MIT © 2026 jjmilano ([LICENSE](LICENSE)). El arte de terceros y las fuentes embebidas tienen sus
propios avisos: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
