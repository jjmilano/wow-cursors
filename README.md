<div align="center">

<img src="docs/banner.png" alt="WoW Cursors" width="900">

**Los 17 cursores de World of Warcraft para Windows 11, mapeados rol por rol**<br>
_con una app en Rust para elegirlos, previsualizarlos y aplicarlos en un click._

<a href="https://github.com/jjmilano/wow-cursors/releases/latest"><img alt="Descargar" src="https://img.shields.io/badge/descargar-.zip-f4d68b?style=for-the-badge"></a>

<img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white">
<img alt="Rust" src="https://img.shields.io/badge/Rust-egui%2Feframe-1f1f1f?logo=rust">
<img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-c9a227">
<img alt="Sin dependencias" src="https://img.shields.io/badge/app-nativa%2C%20sin%20web-3a2a1a">

</div>

---

Windows tiene **17 roles de cursor**, y cada uno aparece en un momento distinto: texto, resize,
ocupado, enlace, ayuda, arrastrar... Un pack que solo trae "la flecha" y "la manito" deja los otros
15 con cursores de Windows, y eso es exactamente lo que se siente raro.

Este proyecto define **los 17**, con el arte autentico del juego donde existe y arte derivado de la
paleta de WoW donde el juego no tiene nada.

<div align="center">
<img src="docs/demo.gif" alt="Los 17 roles, uno por uno" width="880">
</div>

## Los 17 roles

| Rol de Windows | Se dispara cuando... | Cursor | Origen |
|---|---|---|---|
| **Normal Select** (Arrow) | el mouse esta sobre el escritorio o un panel | Guante (gauntlet) | WoW, desde Vanilla |
| **Help Select** (Help) | el mouse esta sobre una ayuda / boton "?" | "?" de entrega de mision | WoW, quest-done |
| **Working in Background** (AppStarting) | un programa esta arrancando (y el mouse sigue libre) | Guante + orbe girando | Guante + anillo generado, 12 frames |
| **Busy** (Wait) | el sistema esta ocupado y no acepta input | Guante casteando (glow azul) | WoW, gauntlet-cast, 6 frames |
| **Precision Select** (Crosshair) | herramientas de dibujo / apuntar | Cruz dorada con centro rojo | WoW (Cata 4.0.3a) |
| **Text Select** (IBeam) | el mouse esta sobre texto editable | I-beam dorado | Dibujado en paleta WoW |
| **Handwriting** (NWPen) | lapiz / tableta | I-beam dorado | Dibujado en paleta WoW |
| **Unavailable** (No) | una operacion no se puede soltar ahi | Anillo + barra de prohibido | WoW (unknown2) + barra |
| **Move** (SizeAll) | arrastrar una ventana / un panel | 4 flechas | WoW, CursorMove |
| **Vertical Resize** (SizeNS) | borde superior/inferior de una ventana | 2 flechas verticales | Recorte de CursorMove |
| **Horizontal Resize** (SizeWE) | borde izquierdo/derecho | 2 flechas horizontales | Recorte de CursorMove |
| **Diagonal Resize 1** (SizeNWSE) | esquina arriba-izquierda / abajo-derecha | Flecha diagonal | WoW (WoD 6.1.0, sizeright) |
| **Diagonal Resize 2** (SizeNESW) | esquina arriba-derecha / abajo-izquierda | Flecha diagonal | WoW (WoD 6.1.0, sizeleft) |
| **Alternate Select** (UpArrow) | menus contextuales / arrastrar y soltar | Mano abierta chica | WoW (small-openhand) |
| **Link Select** (Hand) | el mouse esta sobre un link o boton clickeable | **La manito** que se abre | WoW (openhand), 5 frames |
| **Person Select** (Person) | seleccionar una persona / NPC | Globo de dialogo | WoW, talk (Vanilla) |
| **Location Select** (Pin) | elegir una ubicacion | Pin de mapa | WoW (Shadowlands 9.0.1) |

Los 17 instalados y vivos en Windows, a 4x (el punto rojo marca el hotspot real de cada uno):

<div align="center">
<img src="docs/roles.png" alt="Los 17 roles instalados" width="820">
</div>

Los hotspots no son inventados: cada cursor apunta donde apunta en el juego (el guante en la punta
del dedo, la manito en el nudillo, los glifos arriba a la izquierda, los de resize en el centro).

## La app

<div align="center">
<img src="docs/app.png" alt="La app" width="900">
</div>

Escritorio nativo con **egui/eframe** (sin Electron, sin web). Lista los 17 roles a la izquierda con
preview animado y hotspot; a la derecha, la libreria completa (**48 cursores**) filtrable por busqueda
y grupo.

Arriba de la grilla, la app sugiere **"Recomendados para este rol"**: los cursores que tienen sentido
para lo que ese rol hace de verdad (el guante para apuntar, la manito abierta para Toque/Agarrar, el
disco del *busy* para esperar, las flechas de movimiento para `SizeAll`, el ojo para inspeccionar...).
Son **46 sugerencias** repartidas en los 17 roles, elegidas a mano y editables en el JSON; el resto de
la libreria queda igual de disponible, con un rombito dorado marcando cuales son recomendados.

Al elegir, se guarda la asignacion y el boton **Aplicar** hace todo de una:

1. escribe los `.cur` / `.ani` en `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\`
2. actualiza `HKCU\Control Panel\Cursors` (los 17 valores) y registra el esquema en *Schemes*
3. recarga los cursores del sistema con `SystemParametersInfo(SPI_SETCURSORS)`

**Presets:** *WoW completo* (mapeo recomendado, con animaciones) y *Minimal* (sin animaciones).
**Restaurar Windows** devuelve todo a los cursores por defecto del sistema.

### Instalar

Descarga el `.zip` del [ultimo release](https://github.com/jjmilano/wow-cursors/releases/latest),
descomprimilo en cualquier carpeta (el `.exe` necesita `assets/` al lado) y ejecuta
`wow-cursors.exe`.

> Windows va a mostrar *SmartScreen* la primera vez porque el binario no esta firmado:
> *Mas informacion -> Ejecutar de todas formas*. El codigo es MIT y esta aca arriba.

### Compilar

```bash
cd app
cargo run --release        # abre la app
cargo build --release      # deja el .exe en target/release/wow-cursors.exe
pwsh -File tools/package.ps1   # arma dist/wow-cursors-<version>-win64.zip
```

Requiere el toolchain de Rust (probado con `rustc 1.99`, target `stable-x86_64-pc-windows-gnu`).
En Windows sin MSVC alcanza con el GNU toolchain + WinLibs.

### Linea de comandos

```bash
wow-cursors.exe --apply      # escribe los 17 y los aplica (sin abrir la ventana)
wow-cursors.exe --list       # tabla rol -> nombre de Windows -> cursor asignado
wow-cursors.exe --restore    # vuelve a los cursores por defecto de Windows
```

Util para scripts, o para reaplicar el esquema despues de cambiar de tema en Windows.

## De donde sale el arte (y por que)

- **Arte autentico**: los cursores reales del cliente de WoW, extraidos de
  [Wowpedia - Category:WoW_Icons:_Cursor](https://wowpedia.fandom.com/wiki/Category:WoW_Icons:_Cursor)
  (164 archivos). Cada cursor del juego existe en dos estados, **off** (normal) y **on** (resaltado);
  uso el estado *on* porque el *off* es oscuro y se pierde en fondos oscuros.
- **Animacion**: los cursores animados no son inventados. El "busy" es un crossfade off -> on -> off
  del guante de casteo (que en WoW se ilumina), y la "manito" es el crossfade del openhand.
- **Variantes extra**: los 7 punteros animados de [cursors-4u](https://www.cursors-4u.com/world_of_warcraft)
  estan incluidos como alternativas (el sitio los publica como CSS con los frames en base64, de ahi salen).
- **Roles que WoW no tiene** (texto, tableta, prohibido): dibujados a mano en la paleta del juego
  (dorado + bisel + contorno negro). Estan marcados como *custom* en la app.
- **Anacronismos conscientes**: para jugar Vanilla no existen los cursores de *resize* (llegan en
  WoD) ni el de *precision* (Cata). Windows igual los necesita, asi que uso ese arte y queda documentado.

Antes habia un pack de 2006 instalado que mezclaba retratos de personajes (Male Nightelf, Female
Nightelf, Male Ogre) con cursores de UI: eso es lo que hacia que se sintiera "random". Este proyecto
reemplaza ese mapeo por uno semantico, rol por rol.

## Instalar sin la app

```bash
python tools/install.py             # instala el pack y aplica
python tools/install.py --restore   # vuelve al estado anterior (backup)
python tools/verify.py              # valida que los 17 archivos carguen en Windows
```

Backups del estado previo: `pack/backup-pre-woow.reg` y `pack/backup-cursors.json`.

> Nota Win11: `SystemParametersInfo(SPI_SETCURSORS)` con `SPIF_UPDATEINIFILE` devuelve
> `FALSE` (error 6) en esta build. Hay que usar solo `SPIF_SENDCHANGE`: el registro ya esta escrito.

## Estructura

```
wow-cursors/
  app/                 app en Rust (egui)
    src/               main.rs, assets.rs, curwriter.rs, winsys.rs, model.rs
    assets/            library.json + frames/*.png (48 cursores, 107 frames)
  pack/                los 17 .cur/.ani construidos + manifest.json + verify.json
  png/                 los 164 PNG originales de Wowpedia
  css/                 los CSS de cursors-4u ya parseados
  docs/                banner, demo.gif y capturas del README
  tools/               scripts Python que generan todo (curlib.py, build.py, install.py, mkdocs.py...)
  preview/             contact sheets y previews de desarrollo
```

Todo el pack se regenera desde cero con `python tools/build.py`; la libreria de la app con:

```bash
python tools/make_assets.py     # base: Wowpedia + cursors-4u + arte dibujado (BORRA frames/*.png)
python tools/add_working.py     # el spinner del "Working in Background"
python tools/add_sizes.py       # los dos cursores de resize derivados de CursorMove
python tools/fix_hand.py        # el pulso de brillo de "la manito"
python tools/add_recs.py        # los recomendados por rol (campo recs del library.json)
python tools/mkdocs.py          # el banner y el GIF de este README
```

Ojo: `make_assets.py` vacia `app/assets/frames/` al empezar, por eso los cuatro scripts de arriba van
**despues** (agregan entradas ya renderizadas). Los recomendados viven en `add_recs.py`, en una tabla
rol -> cursores: para cambiar una sugerencia se edita ahi y se vuelve a correr, sin tocar Rust.

## Creditos y licencia

- Arte de cursores: **Blizzard Entertainment** (World of Warcraft). Este proyecto es un trabajo de
  fan, sin fines comerciales y sin afiliacion con Blizzard.
- Cursores alternativos animados: [cursors-4u.com](https://www.cursors-4u.com/world_of_warcraft).
- Codigo (app Rust + scripts Python): **MIT**.
