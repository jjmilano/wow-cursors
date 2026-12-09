<div align="center">

<img src="docs/banner.png" alt="WoW Cursors" width="900">

**Los 17 cursores de World of Warcraft para Windows 10/11, mapeados rol por rol**<br>
_con una app nativa en Rust para elegirlos, previsualizarlos y aplicarlos en un click._

<a href="https://github.com/jjmilano/wow-cursors/releases/latest"><img alt="Descargar" src="https://img.shields.io/badge/descargar-.zip-f4d68b?style=for-the-badge"></a>

<img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%2F11-0078D4?logo=windows11&logoColor=white">
<img alt="Rust" src="https://img.shields.io/badge/Rust-egui%2Feframe-1f1f1f?logo=rust">
<img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-c9a227">
<a href="https://github.com/jjmilano/wow-cursors/actions"><img alt="CI" src="https://img.shields.io/badge/CI-GitHub%20Actions-2088FF?logo=githubactions&logoColor=white"></a>

**v1.2.0** · Windows 10/11 x64

</div>

---

## Qué es

Windows tiene **17 roles de cursor**, y cada uno aparece en un momento distinto: apuntar, escribir,
redimensionar, esperar, arrastrar, abrir un link... Un pack que solo cambia "la flecha" y "la manito"
deja los otros 15 con los cursores de Windows, y ahí es donde se siente raro.

**WoW Cursors** cubre los 17 con arte de World of Warcraft donde existe y arte dibujado en la paleta
del juego donde el juego no tiene nada. Y trae una app nativa para elegirlos, previsualizarlos y
aplicarlos sin tocar archivos a mano.

- **48 cursores**: 39 con arte de WoW (auténtico o derivado del original), 7 animados alternativos de
  cursors-4u y 2 dibujados en la paleta del juego (I-beam y prohibido).
- **Los 17 roles completos**, con hotspots reales (la punta del guante, el nudillo de la mano, el
  centro de la mira...).
- **`.cur` multi-tamaño** (16/24/32/48 px) y **`.ani` con cada frame en varios tamaños**, para que
  Windows no tenga que escalar y los cursores se vean nítidos.
- **Interfaz en tres columnas**: roles con su estado real, detalle del rol elegido (preview con
  hotspot, zoom y cuadros del cursor) y selector con los recomendados para ese rol.
- **Todo desde la app**: presets, restablecer un rol, backup/restaurar, importar cursores propios,
  exportar, reparar y reaplicar al iniciar sesión.
- **Un solo `.exe`**: nativo (Rust + egui/eframe), portable, sin instalador y sin permisos de
  administrador.

## Captura

<div align="center">
<img src="docs/app.png" alt="La app de WoW Cursors" width="900">
</div>

A la izquierda, los 17 roles con su cursor y su estado real; al centro, el rol elegido con el preview
grande, el hotspot y los cuadros si el cursor es animado; a la derecha, el selector con los
recomendados para ese rol. En el pie, **Aplicar N cambios** y el estado del esquema.

## Descarga e instalación

1. Entrá a **[GitHub Releases](https://github.com/jjmilano/wow-cursors/releases/latest)** y bajá el
   zip de la última versión: `wow-cursors-1.2.0-win64.zip`.
2. Descomprimilo en la carpeta que quieras (el Escritorio, `C:\Tools\...`, un pendrive). El zip trae
   `wow-cursors.exe`, este README, `LICENSE` y las imágenes de `docs/`.
3. Ejecutá `wow-cursors.exe`.

La app es **portable**: la librería de cursores y los frames van embebidos en el `.exe`, así que no
necesita la carpeta `assets/` al lado ni instalar Rust, Python ni nada del repo.

> **SmartScreen:** la primera vez Windows puede mostrar *"Windows protegió tu PC"* porque el binario
> no está firmado. Es esperable: *Más información → Ejecutar de todas formas*. El código es MIT y
> está en este repo.

**Requisitos:** Windows 10 u 11 de 64 bits. No pide permisos de administrador: escribe solo en tu
usuario (`HKCU` y las carpetas de tu perfil).

> Adentro del zip hay un `SHA256SUMS.txt` con el hash SHA-256 del `.exe`, por si querés verificar la
> descarga.

## Primeros pasos

### Aplicar y leer los chips

Abrí la app, elegí un rol a la izquierda (o movete con **← →**), mirá el detalle del centro y elegí un
cursor a la derecha (o quedate con el recomendado). Cuando estés listo, apretá **Aplicar N cambios** en
el pie; si ya está todo aplicado el botón dice **Reaplicar**.

Al lado de cada rol hay un chip con el **estado real del registro**, no con lo que la app cree:

- `activo` (verde): `HKCU\Control Panel\Cursors` apunta justo al archivo del cursor que tenés
  asignado.
- `pendiente` (amarillo): el registro apunta a otro cursor del pack. Elegiste uno nuevo y todavía no
  aplicaste, o Windows lo cambió por atrás.
- `no instalado` (gris): el registro no apunta a ningún archivo de WoW Cursors para ese rol; se usa
  el cursor de Windows (o el que hubiera antes).

**Qué hace Aplicar:**

1. genera los 17 archivos en `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\`
   (`wow-<rol>-<cursor>.cur` o `.ani`, según el cursor);
2. la primera vez, guarda un backup del esquema que tenías antes;
3. escribe los 17 valores en `HKCU\Control Panel\Cursors` y registra el esquema *WoW Cursors* en
   *Schemes*;
4. recarga los cursores del sistema con `SystemParametersInfo(SPI_SETCURSORS)`.

Si Windows no recarga los cursores, la app te avisa: *"Registro escrito, pero Windows no recargó los
cursores"*. Cerrá y abrí una app (o cerrá sesión y volvé a entrar) y quedan andando. Podés cerrar la
app después de aplicar: el esquema ya quedó configurado.

> Elegir un cursor, cargar un preset o resetear un rol **solo cambia la asignación** guardada en
> `%APPDATA%\WoWCursors\config.json`. Para que Windows los use, siempre falta **Aplicar**.

### Presets y reset por rol

En la barra superior, al lado del título, están los presets:

- **WoW completo**: el mapeo de la tabla de abajo, con los cursores animados donde tiene sentido
  (Working in Background, Busy y Link Select).
- **Suave (sin animaciones)**: usa el guante fijo en Working in Background, la mano abierta fija en
  Link Select y el cursor Mover en los resize vertical y horizontal. El resto queda igual. Ojo: Busy
  conserva el guante casteando, que ya es animado; si querés ese rol quieto, elegile un cursor
  estático a mano.

Un preset cambia **los 17 roles de una** y después hay que Aplicar.

Para un solo rol: seleccionalo y usá **Restablecer**, arriba del preview grande (junto al zoom
**− 6× +** y el checkbox **Hotspot**). Vuelve al cursor por defecto de la librería para ese rol.
Después, Aplicar.

El checkbox **Hotspot** marca en el preview la punta exacta con la que Windows posiciona el cursor, y
el zoom **− 6× +** agranda el dibujo para revisar los píxeles. Si el cursor es animado, abajo del
preview aparece la tira de cuadros que va a reproducir Windows.

### Importar tus propios cursores

Arrastrá un `.cur` o un `.ani` a la ventana de la app. Se acepta:

- `.cur` con imágenes DIB de 24 o 32 bpp (si trae varios tamaños, usa la imagen más grande);
- `.ani` en formato RIFF ACON.

La app convierte los frames a PNG en `%APPDATA%\WoWCursors\user_frames\`, guarda la entrada en
`config.json` y el cursor aparece en el filtro **Dibujados**. Ahí lo podés asignar a cualquier rol;
al Aplicar se genera el `.cur` o `.ani` final. Conserva el hotspot y el delay del archivo original, y
no modifica tu archivo.

Si tirás otra cosa, la app avisa: *"Solo puedo importar .cur o .ani"*.

### Exportar los 17

```powershell
.\wow-cursors.exe --export C:\Backup\cursores-woow
```

Escribe los 17 archivos (`wow-arrow-gauntlet.cur`, `wow-help-quest-done.cur`, `wow-hand-openhand-pulse.ani`...) con la asignación
actual, **sin tocar el registro**. La carpeta se crea si no existe. Sirve para backup, para compartir
el pack o para asignarlos a mano en *Panel de control → Mouse → Punteros* en otra máquina.

### Restaurar y backup automático

La primera vez que aplicás, la app guarda el **esquema previo** (los 17 valores y el nombre del
esquema) en `config.json`. Si el esquema actual ya era *WoW Cursors*, no lo pisa.

**Restaurar Windows** (o `wow-cursors.exe --restore`) hace:

- si hay backup: vuelve exactamente al esquema que tenías antes;
- si nunca aplicaste: deja el esquema predeterminado de Windows.

Restaurar no borra los archivos generados: después de restaurar, los 17 quedan huérfanos y los podés
limpiar con **Reparar** (también podés borrarlos a mano). Si querés desinstalar del todo: Restaurar
primero, después borrar el `.exe` y, si querés, las carpetas de datos.

### Reaplicar al iniciar sesión

En el pie hay un checkbox: **Reaplicar al iniciar sesión**. Escribe un valor en
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` que corre `wow-cursors.exe --apply` cada vez que
entrás a Windows. Es útil si cambiás de tema, si una actualización de Windows te pisa el esquema o si
otro programa de personalización lo toca.

Si movés el `.exe` de carpeta, la ruta guardada queda vieja: destildá y volvé a tildar el checkbox
desde la nueva ubicación.

### Reparar

**Reparar** limpia los `.cur` y `.ani` huérfanos de la carpeta de instalación (los que el registro ya
no referencia) y te avisa si el registro apunta a algún archivo que no existe:

> Reparación: borré 0 huérfano(s). Faltan 2 archivo(s) que el registro apunta: Wait -> ...; Hand -> ...

Si aparecen faltantes, volvé a **Aplicar** para regenerarlos. La limpieza de huérfanos también corre
sola en cada Aplicar; el botón sirve cuando algo quedó a medias o borraste archivos a mano.

### Buscar actualizaciones

La app chequea GitHub Releases al abrirse y con el botón **Buscar actualización** del pie. Si hay una
versión nueva te avisa con el tag; si estás al día, *"Estás al día (v1.2.0)"*. Usa `curl.exe` (el que
viene con Windows 10/11) contra la API de GitHub, así que necesita internet.

Solo avisa: no descarga ni instala nada. La descarga la hacés desde
[Releases](https://github.com/jjmilano/wow-cursors/releases/latest).

## Los 17 roles

Windows llama a cada rol de una forma y lo usa en un momento distinto. Este es el mapeo por defecto
de la librería, que es el preset **WoW completo**:

| Rol de Windows | Se usa cuando... | Cursor por defecto | Por qué |
|---|---|---|---|
| **Normal Select** (`Arrow`) | el mouse está sobre el escritorio o un panel | **Guante de WoW** (`gauntlet`) | El cursor clásico de WoW desde Vanilla |
| **Help Select** (`Help`) | sobre una ayuda o un botón "?" | **Signo de pregunta** (`quest-done`) | En WoW el "?" es "andá a entregar la misión" |
| **Working in Background** (`AppStarting`) | un programa está arrancando y el mouse sigue libre | **Guante trabajando** (`gauntlet-working`, animado) | Guante con orbe girando, 12 frames |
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
| **Alternate Select** (`UpArrow`) | casi nunca: Windows lo reserva para una selección alternativa (algunas apps viejas lo usan) | **Mano chica** (`openhand-small`) | La mano abierta chica (WoD) |
| **Link Select** (`Hand`) | sobre un link o hipervínculo | **Mano abierta alt** (`openhand-pulse`, animado) | La manito de WoW con pulso de brillo, 5 frames |
| **Person Select** (`Person`) | seleccionar una persona o NPC | **Globo de dialogo** (`talk`) | Globo de diálogo (Vanilla) |
| **Location Select** (`Pin`) | elegir una ubicación | **Pin de mapa** (`map-pin`) | Pin de mapa (Shadowlands) |

La idea del mapeo es que se sienta WoW sin romper nada: donde el juego no tiene un cursor propio
(escribir, redimensionar, prohibido) se usa arte dibujado en la misma paleta o un recorte del cursor
que sí existe. El panel izquierdo de la app lista los 17 roles en este mismo orden.

Detalle de cada rol (disparador exacto, cursor asignado, alternativas y fuentes): [docs/ROLES.md](docs/ROLES.md).

<div align="center">
<img src="docs/demo.gif" alt="Demo de WoW Cursors" width="800"><br>
<sub>Recorrer los roles: preview con hotspot, cuadros animados y estado del registro.</sub>
</div>

<div align="center">
<img src="docs/roles.png" alt="Los 17 cursores del pack" width="900"><br>
<sub>Los 17 cursores que instala el pack, con su hotspot marcado.</sub>
</div>

## Línea de comandos

La app también se puede manejar sin abrir la ventana. Sirve para scripts, para una tarea programada o
para el autostart:

| Comando | Qué hace |
|---|---|
| `wow-cursors.exe` | Abre la app (lo mismo que doble click). |
| `wow-cursors.exe --apply` | Aplica la configuración actual: escribe el registro y recarga los cursores. Si Windows no recarga, avisa y el esquema queda aplicado para el próximo inicio de sesión. |
| `wow-cursors.exe --restore` | Vuelve a tu esquema anterior (o al de Windows si no había backup). |
| `wow-cursors.exe --list` | Muestra una tabla con **rol → cursor asignado → estado** (activo/pendiente/no instalado), calculada del registro igual que los chips. |
| `wow-cursors.exe --export <carpeta>` | Escribe los 17 `.cur`/`.ani` en la carpeta, **sin tocar el registro**. Crea la carpeta si no existe. |
| `wow-cursors.exe --version` (`-V`) | Imprime `WoW Cursors v1.2.0`. |
| `wow-cursors.exe --help` (`-h`) | Lista los comandos. |

Notas:

- Solo se mira el **primer argumento**: `wow-cursors.exe --export` sin carpeta imprime
  `uso: wow-cursors.exe --export <carpeta>`.
- Cualquier argumento desconocido abre la app, igual que no pasar ninguno.
- `--apply` y `--restore` no abren ventana: ejecutan y salen.

```powershell
# aplica lo que tengas elegido (sirve para el Programador de tareas)
.\wow-cursors.exe --apply

# ¿qué está puesto ahora?
.\wow-cursors.exe --list

# backup de los 17 archivos, sin tocar el registro
.\wow-cursors.exe --export C:\Backup\cursores-woow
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
aunque cambie la letra del disco.

Para **desinstalar**: primero **Restaurar Windows** (si no, el registro queda apuntando a archivos que
ya no existen), después borrá el `.exe` y, si querés, las dos carpetas de datos de la tabla.

> **Nota técnica:** en Windows 11, `SystemParametersInfo(SPI_SETCURSORS)` con `SPIF_UPDATEINIFILE`
> falla. La app escribe el registro primero y después recarga con solo `SPIF_SENDCHANGE`; si aun así
> Windows no recarga, se soluciona cerrando y abriendo una app, o cerrando sesión.

## Compilar desde el código

Hace falta **Windows 10/11 x64**, **Rust stable** con el toolchain MSVC y el linker
que traen los **Build Tools de Visual Studio**. Si no tenés Visual Studio instalado, alcanza con los
Build Tools (componente *Desktop development with C++*). Después:

```powershell
git clone https://github.com/jjmilano/wow-cursors.git
cd wow-cursors
cargo build --release --manifest-path app/Cargo.toml
```

El binario queda en `app\target\release\wow-cursors.exe` y funciona solo: la librería y los frames van
embebidos en el `.exe` con `include_dir`, por eso el zip no lleva la carpeta `assets/`.

Tests y formato, lo mismo que corre el CI:

```powershell
cargo test --manifest-path app/Cargo.toml
cargo fmt --manifest-path app/Cargo.toml --check
```

Son 13 tests: 7 unitarios (ida y vuelta de `.cur` multi-tamaño y de `.ani` con delays, rechazo de
archivos inválidos, validación de la librería embebida y del mapeo de roles) y 6 de integración que
corren la CLI de verdad (`--version`, `--help`, `--export` y sus errores).

Para armar el zip de release:

```powershell
pwsh -NoProfile -File tools/package.ps1
```

Compila en release y arma `dist\wow-cursors-<versión>-win64.zip` con el `.exe`, el README, la
licencia y `docs/`, más los `SHA256SUMS.txt` del zip y del `.exe`. La versión sale de
`app/Cargo.toml`. Opciones: `-SkipBuild` (usa el `.exe` ya compilado) y `-DryRun` (muestra lo que
haría sin escribir nada). Anda en PowerShell 7 y en Windows PowerShell 5.1 (en 5.1 usá `powershell` en
lugar de `pwsh`).

El CI (`.github/workflows/ci.yml`) corre en cada push y PR a `main`, sobre `windows-latest`: formato,
tests, build release y sube el `.exe` como artifact `wow-cursors-win64`.

## Estructura del repo

```
wow-cursors/
├─ app/                 app en Rust/egui: src/, assets/library.json y assets/frames/
├─ docs/                imágenes del README y ROLES.md (guía de los 17 roles)
├─ tools/               scripts de generación, verificación y empaquetado
├─ pack/                pack original de .cur/.ani (legado: la app no lo usa)
├─ png/                 PNG fuente descargados de Wowpedia
├─ css/                 estilos de cursors-4u para el arte animado
├─ preview/             contact sheets de los cursores
├─ dist/                zips de release (fuera de git)
└─ .github/workflows/   CI de GitHub Actions
```

## Solución de problemas

### Windows no cambia los cursores al Aplicar

La app escribe bien el registro, pero Windows a veces no recarga el esquema en el acto. Probá en
orden:

1. Cerrá y abrí cualquier app (Explorador, navegador) para forzar el repintado.
2. Cerrá sesión y volvé a entrar, o reiniciá.
3. Volvé a apretar **Aplicar**. El registro se reescribe; no se rompe nada.
4. Revisá que no haya otro programa de personalización (temas, "cursor packs", Razer/Logitech,
   Stardock) aplicando su esquema encima. Si lo hay, desactivalo o usá el autostart.

### Windows ignora algunos cursores

Windows 10/11 tiene ajustes de accesibilidad que **pisan** el esquema: tamaño del puntero distinto del
normal, colores de contraste o "puntero táctil". Si están activos, Windows reemplaza el cursor por uno
propio según el rol. Dejá el tamaño en el valor por defecto y el esquema de colores en "Ninguno".

También puede pasar si otra app cambió el esquema después de aplicar, o si el archivo apuntado ya no
existe (por ejemplo, borraste la carpeta de cursores a mano). En ese caso **Reparar** avisa y **Aplicar**
regenera los archivos.

### El cursor se ve grande o pixelado

Windows dibuja los cursores a 32×32 px a 100% de escala (más grande si subís el DPI). Por eso los `.cur` del pack
incluyen versiones de **16, 24, 32 y 48 px**, y los `.ani` tienen cada frame en esos tamaños: Windows
elige la más cercana y no tiene que escalar una imagen chica. Si usás un cursor importado que traía un
solo tamaño grande, puede verse algo blando en 100% de escala; es del archivo original, no del pack.

### Se perdió el esquema o desinstalé y quedaron cursores raros

El esquema vive en el registro y apunta a archivos de `%LOCALAPPDATA%\`. Si borrás el `.exe` o la
carpeta **sin restaurar**, el registro sigue apuntando a rutas que ya no existen y Windows cae al
cursor por defecto rol por rol. Para volver atrás:

- **Restaurar Windows** en la app, o `wow-cursors.exe --restore`: usa el backup del esquema previo
  guardado en `config.json`; si nunca aplicaste, deja el esquema de Windows.
- Sin la app: *Panel de control → Mouse → Punteros → Esquema* y elegí **Windows predeterminado**
  (o *Ninguno*), después Aceptar.
- Si borraste `config.json`, el backup se perdió: no hay forma de recuperar el esquema exacto que
  tenías, pero el predeterminado de Windows siempre está disponible.

### SmartScreen o el antivirus bloquean el .exe

El binario no está firmado (firmar cuesta y el proyecto es un fan project). SmartScreen muestra
*Más información → Ejecutar de todas formas*. Si el antivirus lo marca, agregá una exclusión; el
código es MIT y el zip trae el hash SHA-256 para verificar que no se modificó.

### No puedo importar mi .cur

Se aceptan `.cur` con imágenes DIB de 24 o 32 bpp y `.ani` RIFF ACON. Los `.cur` viejos de 1, 4 u 8
bpp, o los que usan PNG comprimido dentro del `.cur`, no están soportados. Convertilos a 32 bpp con un
editor de imágenes o usá directamente un `.ani`.

### "No pude chequear actualizaciones"

El chequeo usa `curl.exe` (viene con Windows 10/11) contra la API de GitHub, así que necesita
internet y que el firewall deje salir al proceso. GitHub también limita la cantidad de pedidos por
hora sin autenticación: si falla, no pasa nada, probá más tarde o bajá la versión desde
[Releases](https://github.com/jjmilano/wow-cursors/releases/latest).

## Fuentes y créditos

- **Arte de Blizzard**: los cursores salen de los íconos de cursor del cliente de World of Warcraft,
  publicados por la comunidad en **Wowpedia/Fandom** (*Category:WoW_Icons:_Cursor*, 164 PNG). Se usa
  el estado "on" del ícono cuando aplica.
- **Animados alternativos**: 7 cursores animados de **cursors-4u.com** (sección World of Warcraft),
  elegidos para los roles donde el juego no tiene animación.
- **Dibujados**: el I-beam dorado y el cursor de prohibido se dibujaron en la paleta del juego. Los
  resize vertical y horizontal son recortes del cursor **Mover**.
- Los cursores de resize diagonales son arte de **WoD** y la mira es de **Cata**: son anacronismos
  conscientes, elegidos porque son los que mejor se leen en Windows.
- **Código**: MIT © 2026 jjmilano. Ver `LICENSE`.
- **Aviso**: el arte de Blizzard **no** está cubierto por la licencia MIT. Este es un proyecto fan, no
  comercial y no afiliado a Blizzard Entertainment. World of Warcraft y sus íconos son propiedad de
  Blizzard.

Gracias a Wowpedia/Fandom y a cursors-4u por mantener ese material disponible.

## Estado y roadmap

**v1.2.0** es la versión "completa": los 17 roles, 48 cursores, una interfaz nueva en tres columnas
con preview, hotspot y cuadros, presets, chips con el estado real del registro, backup y restauración,
reparación, import por drag&drop, export, autostart opcional, chequeo de actualizaciones, `.cur`
multi-tamaño, hotspots por rol, CI y tests.

Historial corto:

- **v1.0**: el pack de `.cur`/`.ani` y el instalador por script.
- **v1.1**: la app en Rust/egui y los recomendados por rol.
- **v1.2**: rediseño de la interfaz en tres columnas, presets, estado real del registro,
  backup/restaurar, reparar, import/export, autostart, update check, multi-tamaño y CI.

Ideas para más adelante: firmar el `.exe` para evitar SmartScreen, actualización integrada que baje y
reemplace el binario, borrar cursores importados desde la UI, más presets y más arte, y traducción de
la interfaz.


