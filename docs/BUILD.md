# Compilar, probar y empaquetar WoW Cursors

Guía para desarrollar y publicar el proyecto. Para usarlo, ver el [README](../README.md) y
[USAGE.md](USAGE.md).

## Requisitos

- **Windows 10 u 11 de 64 bits.**
- **Rust**: el repo fija la versión y los componentes en `rust-toolchain.toml` (hoy `channel =
  "1.99.1"`, `components = ["rustfmt", "clippy"]`). `rustup` la instala sola la primera vez que
  corrés `cargo` dentro del repo. El `rust-version` de `app/Cargo.toml` tiene que ser **el mismo
  número**: el CI lo verifica y falla si no coinciden.
- **Toolchain MSVC y linker**: los trae *Visual Studio Build Tools* con el componente **Desktop
  development with C++** (incluye el Windows SDK). No hace falta el Visual Studio completo. El CI
  compila con `windows-latest` (MSVC); el toolchain GNU también funciona localmente.
- **PowerShell** para los scripts de `tools/` (`package.ps1` anda en PowerShell 7 y en Windows
  PowerShell 5.1).
- **OpenGL 3.3** en el controlador de video. La app se dibuja con wgpu sobre el backend **GL**, que
  es el default de v1.4.0 por velocidad de arranque (ver [Backend gráfico](#backend-gráfico-y-wowc_backend)).
  Los drivers de NVIDIA, AMD e Intel lo traen; una VM, una sesión RDP o un Windows Server con el
  driver genérico *GDI Generic* puede no tenerlo.

El primer build necesita internet para bajar los crates de crates.io (`app/Cargo.lock` está
commiteado: los builds reproducibles usan `--locked`).

## Compilar

```powershell
git clone https://github.com/jjmilano/wow-cursors.git
cd wow-cursors
cargo build --release --manifest-path app/Cargo.toml --locked
```

El binario queda en `app\target\release\wow-cursors.exe`. Para desarrollo, `cargo build`
(sin `--release`) deja `app\target\debug\wow-cursors.exe`; se puede correr con `cargo run
--manifest-path app/Cargo.toml` o directo el `.exe`.

Notas:

- El `.exe` **no necesita la carpeta `assets/` al lado**: `app/src/assets.rs` embebe
  `app/assets/` (librería, frames y fuentes) con `include_dir`, y `app/src/theme.rs` carga las
  caras de Cinzel y Lato desde esos bytes.
- Como dependencias de Rust usa `windows-sys`, `winreg` y `winresource`; no hay runtime aparte
  que instalar. Lo único que el binario necesita del sistema es un **controlador de video con
  OpenGL 3.3** (o el fallback que se describe abajo).
- El icono y los metadatos del `.exe` los pone `winresource` en build time.

### Backend gráfico y `WOWC_BACKEND`

La app usa **eframe/egui con wgpu**. Antes, el default de eframe inicializaba Vulkan, DX12 y GL
antes de crear la ventana: ~725 ms solo en eso. Desde v1.4.0 la app fija **GL** por defecto, que es
el backend más rápido en Windows para esta UI: la mediana de arranque baja de ~937 ms a ~447 ms
(−43%) y la memoria privada de ~371 MB a ~117 MB. El primer frame sale pixel-idéntico.

La variable de entorno `WOWC_BACKEND` elige el backend:

| Valor | Backend |
|---|---|
| sin valor, `gl` o un valor desconocido | **GL** (default de v1.4.0): necesita OpenGL 3.3 |
| `auto` | el default de eframe (wgpu elige entre Vulkan/DX12/GL) |
| `vulkan` | Vulkan forzado |
| `dx12` | DirectX 12 forzado |

**Fallback:** si GL no arranca (máquina sin OpenGL 3.3, típico de VM/RDP), la app imprime en stderr
*"No pude abrir la GUI con OpenGL; reintento con el backend automático (…)."* y se **relanza sola**
con `WOWC_BACKEND=auto`, reenviando los argumentos (incluido `--screenshot`). Con `auto` no hay
reintento, para no entrar en un bucle; si el backend automático también falla, el error se reporta
una sola vez.

## Tests, formato y lints

Lo mismo que corre el CI, desde la raíz del repo:

```powershell
cargo fmt --all --manifest-path app/Cargo.toml --check
cargo clippy --manifest-path app/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path app/Cargo.toml --all-targets --locked
```

Hoy la suite son **198 tests unitarios** en `app/src/` y **38 tests de integración de la CLI** en
`app/tests/cli.rs`, más **4 tests ignorados** (`#[ignore]`: 1 unitario y 3 de la CLI, capturas
offscreen que necesitan un escritorio real). Los números salen de `cargo test --locked`; al agregar
tests, actualizá esta línea.

La suite combina:

- **tests unitarios** dentro de `app/src/` (formato `.cur`/`.ani`, validación de la librería y del
  mapeo de roles, comparación de versiones, parseo del JSON de config y de `.cur`/`.ani`,
  transacciones del registro, fechas del backup...);
- **tests de integración de la CLI** en `app/tests/cli.rs`, que ejecutan el binario de verdad con
  `APPDATA`/`LOCALAPPDATA` temporales (`--version`, `--help`, `--list`, `--export`, argumentos
  inválidos y `config.json` corrupta). No corren `--apply` ni `--restore`, así que no tocan el
  registro real.

## CI

- **`.github/workflows/ci.yml`** corre en cada push a `main`, en PRs y a mano. Dos jobs:
  - **Build y tests (Windows x64)**: instala la toolchain de `rust-toolchain.toml`, verifica la
    coherencia toolchain/MSRV, corre `fmt`, `clippy -D warnings`, tests, `cargo build --release
    --locked`, un **smoke test del exe release** con `APPDATA`/`LOCALAPPDATA` temporales
    (`--version`, flags de `--help`, `--list`, `--export` de 17 archivos) y sube el `.exe` como
    artifact `wow-cursors-win64` en push a `main`/tags.
  - **Auditoría de dependencias (`cargo-deny`)**: `check advisories bans licenses sources` con
    `deny.toml` (advisories de RustSec, allow-list de licencias, duplicados y orígenes).
- **`.github/workflows/release.yml`** corre al pushear un tag `v*`. Valida que el tag sea
  `vX.Y.Z`, que coincida con `version` de `app/Cargo.toml` y que el commit esté en `main`;
  repite fmt/clippy/tests, compila, verifica que `--version` imprima exactamente
  `WoW Cursors vX.Y.Z`, empaqueta **dos veces** con `tools/package.ps1 -SkipBuild` y exige que los
  dos zips sean **byte-idénticos** (mismo SHA-256); si no, falla. Después publica el zip y
  `SHA256SUMS` en GitHub Releases.

## Empaquetar el zip de release

```powershell
pwsh -NoProfile -File tools/package.ps1
```

Compila en release (salvo `-SkipBuild`) y arma `dist\wow-cursors-<versión>-win64.zip` con:

- `wow-cursors.exe`;
- `README.md`, `LICENSE` y `THIRD-PARTY-NOTICES.md`;
- `SHA256SUMS.txt` (SHA-256 del `.exe`);
- `docs/` (sin `docs/ui/`, que es material de trabajo del diseño);
- `licenses/OFL-Cinzel.txt` y `licenses/OFL-Lato.txt`, copiados de `app/assets/fonts/` porque las
  fuentes van embebidas en el binario y la SIL OFL 1.1 exige distribuir su texto.

El script **falla** si falta cualquiera de esos archivos en el stage o en el zip, y prohíbe que se
cuelen `preview/`, `app/`, `tools/`, `docs/ui/` o `.pdb`. Los timestamps dentro del zip son fijos
(2000-01-01) para que dos empaquetados del mismo binario den el mismo SHA-256.

Opciones:

| Flag | Qué hace |
|---|---|
| `-SkipBuild` | Usa el `.exe` ya compilado en `app\target\release\`. |
| `-DryRun` | Imprime el plan (incluido el estado de cada licencia) sin escribir nada. |
| `-Version x.y.z` | Empaqueta otra versión sin tocar `app/Cargo.toml`. |
| `-OutDir <carpeta>` | Cambia el destino (por defecto `dist\`). |

En Windows PowerShell 5.1 usá `powershell -NoProfile -File tools/package.ps1` en lugar de `pwsh`.

## Capturas de QA

El binario tiene un modo captura que renderiza la ventana **fuera de pantalla, sin foco** y escribe
un PNG: `--screenshot <png> [--size WxH]` (ver
[USAGE.md](USAGE.md#modo-captura---screenshot)). Para generar capturas en lote está `tools/shot.ps1`:

```powershell
# compila debug si hace falta y saca una captura de 1280x800
.\tools\shot.ps1 1280x800 preview/ui/shot.png

# tres tamaños (1280x800, 960x640 y 860x540) en una sola corrida
.\tools\shot.ps1 -All -Prefix preview/ui/after
```

No roba el mouse ni el teclado: se puede seguir usando la máquina mientras corre. Las capturas del
README (`docs/app.png`) se generan así.

## Dependencias y licencias

- El lock está en `app/Cargo.lock` y se instala con `--locked` en CI y release.
- Para auditar: `cargo deny check advisories bans licenses sources` (usa `deny.toml` en la raíz).
  La allow-list de licencias acepta solo licencias permisivas (MIT, Apache-2.0, BSD, ISC, Zlib,
  BSL-1.0, Unlicense, 0BSD, Unicode-3.0, OFL-1.1 y Ubuntu-font-1.0). Si agregás una dependencia con
  otra licencia, hay que justificarla en `deny.toml` además de actualizar los avisos.
- **`THIRD-PARTY-NOTICES.md`** (raíz, va en el zip) tiene el resumen de componentes, la tabla de
  dependencias directas, el arte del set de cursores y los **textos completos** de las licencias de
  fuentes (OFL 1.1 de Cinzel y Lato, Hack, Noto Emoji, Ubuntu Font Licence, emoji-icon-font).
- **`docs/licenses/CRATES.md`** tiene la tabla completa de paquetes del lock. Se regenera desde
  `cargo metadata` cuando cambia `Cargo.lock`:

  ```powershell
  cargo metadata --manifest-path app/Cargo.toml --locked --format-version 1 > $env:TEMP\meta.json
  ```

  y volcando `packages[]` (nombre, versión, campo `license`) ordenado por nombre en la tabla
  `Paquete | Versión | Licencia`. Es la misma fuente que usa `cargo deny`.

## Actualizar la versión y publicar

1. Subí `version` en `app/Cargo.toml` (`x.y.z`).
2. Si cambia la toolchain, actualizá también `rust-toolchain.toml` **y** `rust-version` (tienen que
   coincidir; el CI lo chequea).
3. Sacá los avisos de licencia si cambió algo de terceros (`THIRD-PARTY-NOTICES.md` y
   `docs/licenses/CRATES.md`).
4. Commit y push a `main`; el CI tiene que quedar verde.
5. Creá el tag `vX.Y.Z` sobre el commit de `main` y pushealo: `git push origin vX.Y.Z`. Eso dispara
   `release.yml`, que valida versión y commit, empaqueta y publica el zip con su SHA-256.

## Estructura de `app/src`

| Archivo | Qué hace |
|---|---|
| `main.rs` | App de egui, CLI (`run_cli`), aplicar/restaurar, chequeo de updates, modo captura. |
| `assets.rs` | Carga/guarda `config.json` (con rescate de configs parciales), `include_dir` de assets, import de `.cur`/`.ani`, escrituras atómicas. |
| `model.rs` | Tipos de la librería (`Library`, `Entry`, `RoleDef`), `Config` y `Backup`. |
| `winsys.rs` | Registro de Windows (apply/restore transaccional, snapshot/backup), `SPI_SETCURSORS`, autostart, backup del esquema. |
| `theme.rs` | Paleta, tipografías (Cinzel/Lato embebidas), dibujo de iconos y estilos. |
| `curwriter.rs` | Generación de `.cur` (multi-tamaño) y `.ani` (frames, delays) desde PNG. |
| `shot.rs` | Modo `--screenshot`: parseo de `--size` y captura offscreen. |
| `ui/` | La interfaz: `chrome` (header), `rail`, `detail`, `picker`, `footer`, `modals`, `widgets`, `layout` (breakpoints y modelo del layout), `textures.rs` (las 18 texturas 9-slice) y `a11y.rs` (AccessKit, foco y regiones vivas). |

## Assets de entrada

- `app/assets/library.json`: roles, cursores, presets y recomendados.
- `app/assets/frames/`: PNG de cada frame.
- `app/assets/ui/png/`: las 18 texturas 9-slice de la UI (se generan 2× y se embeben con `include_bytes!`;
  el generador es `tools/gen_ui_textures.py`; iterar el arte es `python tools/gen_ui_textures.py`
  y `manifest.json` viaja junto a los PNG).
- `app/assets/fonts/`: `cinzel-regular.ttf`, `cinzel-semibold.ttf`, `lato-regular.ttf`,
  `lato-bold.ttf` + `OFL-Cinzel.txt` y `OFL-Lato.txt` (textos que se copian al zip).
- Los scripts de `tools/` (`build.py`, `make_assets.py`, `validate.py`, `verify.py`, `curlib.py`,
  `png2cur.py`...) generan y validan assets; no hacen falta para compilar la app.
