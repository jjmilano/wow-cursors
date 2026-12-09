# tools/ — scripts del proyecto

Todos los scripts derivan la raíz del repo de `__file__` (no hay rutas
absolutas hardcodeadas), así que se pueden correr desde cualquier directorio.
Requieren Python 3 y Pillow, salvo `validate.py` y `verify.py`, que usan solo la stdlib.

## Chequeo rápido

| script | qué hace | cómo se corre |
|---|---|---|
| `validate.py` | Valida que `app/assets/library.json` sea consistente con `app/assets/frames/`: 17 roles con los ids de Windows, entries con ids únicos, frames existentes y de dimensiones correctas, hotspots dentro del frame, y referencias de roles y presets. Exit code 0 si está OK, 1 si hay errores. | `python tools/validate.py`<br>`python tools/validate.py ruta/a/library.json` |

Es el chequeo más rápido para saber si el arte y el JSON quedaron sincronizados
(no hace falta abrir la app). Si el JSON no declara `width`/`height`, usa el
default 32 de la app.

Para verificar la instalación real en Windows (registro + archivos `.cur`/`.ani` de
`%LOCALAPPDATA%`), usa `verify.py`; tampoco necesita Pillow (ver la tabla de instalación).

## Pipeline reproducible

| script | qué hace | cómo se corre |
|---|---|---|
| `curlib.py` | Biblioteca compartida: carga los PNG de `png/`, helpers de arte y escritura de `.cur`/`.ani`. | Se importa desde los demás; no se corre solo. |
| `build.py` | Construye `pack/` (los 17 `.cur`/`.ani` + `manifest.json`) desde el arte de `png/`. | `python tools/build.py` |
| `make_assets.py` | Base de la librería de la app: regenera `app/assets/frames/*.png` y `app/assets/library.json` desde `png/` y `css/`. **Borra** `frames/` al empezar. | `python tools/make_assets.py` |
| `add_working.py` | Agrega el spinner de "Working in Background" (`gauntlet-working`, 12 frames). | `python tools/add_working.py` |
| `add_sizes.py` | Deriva los cursores de resize vertical/horizontal (`size-ns`, `size-we`) recortando `cursormove`. | `python tools/add_sizes.py` |
| `fix_hand.py` | Regenera el pulso de brillo de la mano (`openhand-pulse`). | `python tools/fix_hand.py` |
| `add_recs.py` | Agrega `recs` (cursores recomendados por rol) al `library.json`. Idempotente. | `python tools/add_recs.py` |
| `add_presets.py` | Agrega/refresca los presets de la librería (`clasico` y `suave`) a partir de los defaults de los roles. | `python tools/add_presets.py` |
| `mkdocs.py` | Genera el banner y el GIF de demo del README (`docs/banner.png`, `docs/demo.gif`). | `python tools/mkdocs.py` |
| `mkicon.py` | Genera el icono de la app (`app/app-icon.png` y `.ico`) desde un frame. | `python tools/mkicon.py` |

Orden para regenerar la librería de la app (después de `build.py`):

```
python tools/make_assets.py   # reescribe library.json y borra frames/
python tools/add_working.py
python tools/add_sizes.py
python tools/fix_hand.py
python tools/add_recs.py
python tools/add_presets.py
python tools/mkdocs.py        # opcional: banner + GIF del README
```

`make_assets.py` deja el JSON base y borra `frames/`; por eso los `add_*` van después.
`mkdocs.py` usa las fuentes de `C:\Windows\Fonts` (Windows).

## Instalación y empaquetado (Windows)

| script | qué hace | cómo se corre |
|---|---|---|
| `install.py` | Instala el pack en `%LOCALAPPDATA%\Microsoft\Windows\Cursors` y lo aplica al usuario; con `--restore` vuelve al esquema previo (backup). | `python tools/install.py`<br>`python tools/install.py --restore` |
| `verify.py` | Verifica el esquema **instalado** en Windows (no el pack): lee `app/assets/library.json`, `%APPDATA%\WoWCursors\config.json` y el registro, y para los 17 roles chequea nombre, extensión, que cargue con `LoadCursorFromFileW`, formato `.cur`/`.ani` (frames, imágenes 16/24/32/48 y hotspot contra `library.json`). Además valida `(default)`, `Scheme Source`, `Schemes`, `last_applied` y que no haya archivos huérfanos. Solo lectura (no escribe registro ni archivos) y stdlib. | `python tools/verify.py`<br>`python tools/verify.py --json` |
| `package.ps1` | Compila la app y arma `dist/wow-cursors-<version>-win64.zip`. | `pwsh -File tools/package.ps1` |

## archive/

`archive/` son one-offs históricos de exploración y QA visual: contact sheets
(`sheet*.py`, `libsheet.py`, `packsheet.py`, `final_sheet.py`), descargas de Wowpedia
(`fetch_*.py`), análisis de píxeles/alpha/orientación (`probe.py`, `alpha.py`, `orient.py`,
`dirs.py`), comparaciones con el pack viejo (`oldpack.py`) y QA de cursores
instalados (`verify_applied.py`, `verify_installed.py`, `live_anims.py`, `fixbackup.py`).

No forman parte del pipeline: no hacen falta para regenerar los assets y se conservan
solo como referencia histórica.
