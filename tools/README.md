# tools/ — scripts del proyecto

Todos los scripts derivan la raíz del repo de `__file__` (no hay rutas
absolutas hardcodeadas), así que se pueden correr desde cualquier directorio.
Requieren Python 3 y Pillow. `verify.py` usa solo la stdlib; `validate.py` usa Pillow si está
instalado y, si no, un decodificador PNG interno (`--no-pillow`).

## Chequeo rápido

| script | qué hace | cómo se corre |
|---|---|---|
| `validate.py` | Valida que `app/assets/library.json` sea consistente con `app/assets/frames/`: 17 roles con los ids de Windows, entries con ids únicos, frames existentes y de dimensiones correctas, hotspots dentro del frame y sobre un píxel visible, frames byte-idénticos (ping-pong) y referencias de roles y presets. Exit code 0 si está OK, 1 si hay errores (los avisos no fallan). | `python tools/validate.py`<br>`python tools/validate.py ruta/a/library.json`<br>`python tools/validate.py --no-pillow` |

| `rolemap.py` | Contact sheet de QA del mapeo: los 17 roles con el cursor, el hotspot marcado y una tira de frames. Escribe `preview/roles-final.png` y `preview/roles-final-2x.png`. | `python tools/rolemap.py` |

Es el chequeo más rápido para saber si el arte y el JSON quedaron sincronizados
(no hace falta abrir la app). El CI valida además el formato `.cur`/`.ani` y la CLI con
`cargo test --manifest-path app/Cargo.toml`. Si el JSON no declara `width`/`height`, usa el
default 32 de la app.

Para verificar la instalación real en Windows (registro + archivos `.cur`/`.ani` de
`%LOCALAPPDATA%`), usa `verify.py`; tampoco necesita Pillow (ver la tabla de instalación).

## Capturas de pantalla y comparación visual

Scripts para sacar capturas reproducibles de la app y comparar dos PNG píxel a
píxel (QA visual, verificar cambios de UI sin abrir la app a mano). Las capturas
van a `preview/ui/`, que está en `.gitignore`.

| script | qué hace | cómo se corre |
|---|---|---|
| `shot.ps1` | Compila la app si hace falta (o con `-Rebuild`) y saca una captura PNG o el set 1280/960/860. Imprime tamaño lógico, px reales, bytes y ruta. Reintenta si el `.exe` está bloqueado. | `pwsh tools/shot.ps1`<br>`pwsh tools/shot.ps1 960x640 preview/ui/after-960.png`<br>`pwsh tools/shot.ps1 -All preview/ui/after`<br>`pwsh tools/shot.ps1 -All preview/ui/after -Rebuild` |
| `compare.py` | Compara dos PNG: cuenta píxeles distintos, agrupa regiones, escribe imagen de diff y recortes 2x lado a lado. | `python tools/compare.py preview/ui/antes.png preview/ui/despues.png`<br>`python tools/compare.py a.png b.png --out preview/ui/diff.png --regions`<br>`python tools/compare.py a.png b.png --json` |
| `capture_set.ps1` | Corre `shot.ps1` una vez por tamaño y escribe `<prefix>-manifest.json` con px, bytes y sha256 de cada PNG. | `pwsh tools/capture_set.ps1 preview/ui/after`<br>`pwsh tools/capture_set.ps1 -Prefix preview/ui/tools-check -Rebuild` |

### shot.ps1

Parámetros: `-Size WxH` (default `1280x800`; el rango válido es `860x540`–`4096x4096`,
igual que `app/src/shot.rs`), `-Out ruta.png`
(default `preview/ui/shot.png`), `-All` + `-Prefix` (default
`preview/ui/after`; genera `<prefix>-1280.png`, `<prefix>-960.png`
y `<prefix>-860.png`), `-Rebuild`, `-ExePath` (para probar con
otra copia del exe), `-Retries` (default 5) y `-TimeoutSeconds`
(default 120).

- La captura es **offscreen**: la app crea la ventana en `[-4000,-4000]`,
  invisible y sin foco. Nunca se usa `CopyFromScreen` ni
  `SetForegroundWindow`, así que no roba el foco ni depende de dónde esté
  el mouse.
- Valida el tamaño antes de lanzar la app (mismo rango que `app/src/shot.rs`:
  mínimo `860x540`, máximo `4096x4096`) y falla con un mensaje claro; después
  verifica el PNG antes de dar OK (firma PNG + dimensiones del IHDR + tamaño);
  si el archivo quedó a medias cuenta como fallo y reintenta.
- Con DPI 125% los px del PNG son `lógico x 1.25`: 1280x800 -> 1600x1000,
  960x640 -> 1200x800, 860x540 -> 1075x675.
- Si el `.exe` está bloqueado (está en ejecución, antivirus, rebuild en
  curso) reintenta cada 2 s hasta `-Retries`; después falla con mensaje
  claro.
- Exit 0 = ok; 1 = error (build, captura o validación).
- Después de tocar `app/src`, usar `-Rebuild` (o recompilar) para que
  la captura refleje el código nuevo. Cargo decide solo si hace falta recompilar.

Troubleshooting:
- "Access is denied"/os error 32 al compilar o capturar: el exe está en uso;
  `shot.ps1` ya reintenta. Si persiste, cerrá la app y volvé a intentar.
- Bug viejo (ya corregido): la versión anterior armaba el par tamaño/ruta con
  `@(, @($Size,$Out))` y el pipeline del `if` lo aplanaba, así que la
  captura simple recibía el string "1280x800" y la app fallaba con
  "ERROR: tamaño inválido: 1 (usá WxH, ej. 1280x800)". Hoy se pasan objetos, no
  arrays anidados.

### compare.py

`python tools/compare.py A.png B.png [--out diff.png] [--threshold 8] [--regions] [--json]`

- Diferencia por canal máximo (no promedia): un píxel cuenta como distinto si
  `max(|dR|,|dG|,|dB|) > threshold`. `--threshold 0` = cualquier
  cambio.
- `--regions`: agrupa los píxeles distintos en regiones (tiles de 16 px y
  después bbox exacto), las numera en la imagen de diff y escribe recortes 2x
  lado a lado (`<stem>-rNN-2x.png`). Topes: `--min-region` (px
  mínimos, 1), `--max-regions` (12), `--tile` (16), `--pad` (6),
  `--amplify` (4), `--zoom` (2).
- Sin `--out`, la imagen de diff va a `preview/ui/diff.png`.
- En la imagen de diff la captura A va en gris y en rojo lo que cambió.
- `--json` imprime un resumen apto para scripts (incluye `exit_code`).
- Requiere Pillow (PIL); acepta PNG RGB y RGBA.
- Exit 0 = idénticas; 1 = distintas; 2 = error de uso/IO/tamaños distintos.

Comparar antes/después de un cambio de UI:

```
pwsh tools/shot.ps1 -All preview/ui/antes -Rebuild
# ...cambiar app/src y reconstruir...
pwsh tools/shot.ps1 -All preview/ui/despues -Rebuild
python tools/compare.py preview/ui/antes-1280.png preview/ui/despues-1280.png --regions --out preview/ui/diff-1280.png
```

### capture_set.ps1

Corre `shot.ps1` un tamaño por vez (si algo falla, el error dice qué tamaño
fue) y escribe `<prefix>-manifest.json` con `schema`, `tool`,
`generated_at` (UTC), `prefix`, `exe` y, por captura, `file`,
`size`, `width`, `height`, `bytes` y `sha256`. Los PNG
quedan como `<prefix>-1280.png`, etc.

- `-Sizes` (default `1280x800,960x640,860x540`), `-Rebuild`
  (compila solo en la primera captura), `-Retries` y
  `-TimeoutSeconds`.
- Exit 0 = ok; 1 = error (captura, build o manifest).

### Requisitos

PowerShell 7, la app compilable con cargo y Python 3 con Pillow
(`python -m pip install pillow`). Los scripts invocan `python` del PATH; si tu
intérprete habitual no tiene Pillow, apuntá `PYTHON` al que sí lo tenga.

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
| `mkdocs.py` | Genera las imágenes del README: banner, GIF de demo y lámina de roles (`docs/banner.png`, `docs/demo.gif`, `docs/roles.png`). | `python tools/mkdocs.py`<br>`python tools/mkdocs.py banner` (o `demo`/`roles`) |
| `mkicon.py` | Genera el icono de la app (`app/app-icon.png` y `.ico`) desde un frame. | `python tools/mkicon.py` |

Orden para regenerar la librería de la app (después de `build.py`):

```
python tools/make_assets.py   # reescribe library.json y borra frames/
python tools/add_working.py
python tools/add_sizes.py
python tools/fix_hand.py
python tools/add_recs.py
python tools/add_presets.py
python tools/mkdocs.py        # opcional: imágenes del README (banner, demo, roles)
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
