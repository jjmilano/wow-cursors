# Historial de cambios

La versión de cada release está en `app/Cargo.toml`, en el tag de Git y en la app (pie de la ventana
o `--version`).

## v1.4.0

Rediseño de la interfaz, accesibilidad, import de cursores y calidad de release.

### Arranque y backend

- La app fija el backend **GL** de wgpu en vez del default de eframe (que inicializaba Vulkan, DX12
  y GL, ~725 ms solo en eso): la mediana de arranque baja de ~937 ms a ~447 ms (**−43 %**) y la
  memoria privada de ~371 MB a ~117 MB, con el primer frame pixel-idéntico.
- Variable **`WOWC_BACKEND`**: sin valor o `gl` usa GL, `auto` deja el default de eframe y
  `vulkan` / `dx12` fuerzan ese backend.
- Si GL no arranca (máquina sin OpenGL 3.3, típico de VM/RDP), la app avisa por stderr y **se
  relanza sola** con `WOWC_BACKEND=auto` reenviando los argumentos, sin entrar en un bucle.

### Interfaz rediseñada (estilo Warcraft III)

- La app se rediseñó completa con el tema **Hierro y oro**: fondo oscuro, oro viejo, esquinas en
  chaflán de 45°, bisel de 1-2 px y radio 0, en vez del formulario gris de la versión anterior.
- **Anatomía nueva**: header de 64 pt con el wordmark en Cinzel y los chips de preset en la misma
  barra, rail de roles a la izquierda, detalle del rol al centro, selector de cursores a la derecha,
  footer con el CTA de aplicar y el estado vivo, y cuatro modales (bienvenida, restaurar, ayuda y
  cierre con cambios sin aplicar).
- **18 texturas 9-slice propias** (paneles de piedra, marcos dorados, botones normal/hover/pressed/
  disabled, botón primario, campo hundido, tabs, filas, placa de título, divisor ornado, scrollbar y
  baldosa de piedra) dibujadas por el proyecto y con licencia MIT, embebidas en el `.exe`. Se
  generan 2× para pantallas HiDPI y se estiran entre 0,6× y 1,25× sin perder el borde; el generador
  (`tools/gen_ui_textures.py`) y el set original con `manifest.json` quedan en el repo.
- Un solo componente de tarjeta y uno de botón: la misma anatomía en el estante de recomendados, la
  grilla y el detalle, y el mismo chaflán en todos los controles.
- El filtro de cursores importados pasa a llamarse **Propios**.

### Accesibilidad

- **AccessKit** habilitado: lectores de pantalla (Narrator, NVDA) reciben rol, nombre y estado de
  cada control; los modales se anuncian como diálogo y la confirmación de restaurar como alerta.
- **Regiones vivas** (polite/assertive) que anuncian el resultado de Aplicar, Restaurar e Importar
  sin robar el foco.
- **Foco visible** y orden de tabulación real en header, rail, detalle, selector y footer; targets
  interactivos de **28×28 pt como mínimo**, verificado con invariantes de compilación
  (`const assert!`) además de en runtime.
- Teclado completo: flechas, Home/End, PageUp/PageDown, Enter y Space; el foco se restaura al cerrar
  cada modal. **F1** abre la ayuda desde cualquier pantalla, salvo dentro de un campo de texto o con
  un modal abierto.
- El botón de **limpiar búsqueda** tiene nombre accesible *(Limpiar búsqueda)* y se activa con Enter
  y Space; el **rail** se expone como `ListBox` y el orden de Tab es header → rail → detalle →
  selector → footer.
- Contraste revisado contra WCAG AA en texto, placeholders y estados deshabilitados.

### Layout responsivo y DPI

- Tres cortes de layout: a **1180 px** el rail pasa de 360 a 300 y el detalle de 352 a 312; a
  **1120 px** el footer pasa a dos filas (58 → 90); a **620 px** las tabs se vuelven compactas, con
  fundido y chevrons laterales.
- A **860×540** el estante de Recomendados se colapsa en un header accionable **RECOMENDADOS · N** +
  **Mostrar**, para que entre una fila completa de la grilla sin scroll.
- El borde derecho de la grilla cae exacto en los tres tamaños de referencia: sin corte de medio
  píxel ni columna fantasma.
- Verificado a **1280×800, 960×640 y 860×540** con `--screenshot --size`, incluyendo el picker a
  pantalla completa en la ventana angosta.
- DPI por monitor (v2) con saneo del valor del sistema; el dibujo de cursores hace snap a píxel
  físico y las texturas escalan por DPI, así que no queda borroso al 125% ni al 200%.

### Importar cursores

- **Diálogo nativo de Windows** (`GetOpenFileNameW`) desde **⋯ → Importar…**, además del
  **drag&drop** (con overlay mientras se arrastra). Los dos caminos comparten el mismo pipeline y la
  misma validación.
- Validación explícita antes de aceptar: `.cur` (DIB de 24 o 32 bpp) y `.ani` (RIFF ACON), hasta
  8 MB, 240 frames, 4 Mpx y 256 px por lado; si no pasa, se muestra **No se importó: …** con el
  motivo y no se guarda nada.
- Los **240 pasos** que puede declarar un `.ani` se validan **antes de parsear**, así un archivo
  chico no puede amplificar la memoria que reserva la app. Topes de seguridad al cargar:
  `config.json` y `library.json` de hasta **4 MiB**, PNG de frames de hasta **1024×1024** y
  **4 Mpx**, y frames solo desde rutas relativas `frames/` o `user/` (se rechazan absolutas, UNC
  y `..`).
- Conserva el hotspot y el delay del archivo original, deja los frames en
  `%APPDATA%\WoWCursors\user_frames\` y no modifica el archivo del usuario.

### Licencias y distribución

- Se agrega **`THIRD-PARTY-NOTICES.md`** en la raíz, con la tabla de dependencias directas, el arte
  del set de cursores (procedencia y atribución) y los **textos completos** de las licencias de las
  fuentes embebidas.
- El zip de release ahora incluye `THIRD-PARTY-NOTICES.md` y `licenses/OFL-Cinzel.txt` +
  `licenses/OFL-Lato.txt` (SIL OFL 1.1), copiados de `app/assets/fonts/`. `tools/package.ps1`
  falla si falta alguno.
- Tabla completa de crates del lock en `docs/licenses/CRATES.md`.
- `LICENSE` separa el código (MIT) del arte de terceros y de las fuentes, y remite a los avisos.

### Línea de comandos

- Nuevo modo **`--screenshot <png> [--size WxH]`**: renderiza la UI en una ventana fuera de pantalla,
  oculta y sin foco, escribe el PNG y sale. Pensado para QA y para las capturas de la documentación,
  sin robar el mouse. Tamaño de `860x540` a `4096x4096`, por defecto `1280x800`.
- `--restore` acepta **`--dry-run`**: cuenta qué haría (incluido si apagaría *Reaplicar al iniciar
  sesión*) sin tocar el registro ni ningún archivo.
- `--restore --force` restaura de forma **parcial** cuando al backup le faltan archivos: vuelve solo
  los roles cuyo archivo existe y deja el resto como está, en vez de abortar todo.
- `--help` imprime la versión y el uso real; un argumento desconocido **o de más** sale con 2 sin
  abrir la ventana: cada comando acepta solo sus propios argumentos.

### Restaurar y backup

- El backup del esquema previo **ya no se recaptura** cuando envejece: es el punto de restauración
  original del usuario. Si tiene más de 30 días se conserva y se avisa.
- Restaurar **valida el backup antes de apagar** el autostart: si no puede restaurar, no toca nada (y
  si la escritura del registro falla, vuelve a prender el autostart).
- Una restauración completa **consume** el backup; una parcial lo conserva para reintentar.
- `config.json` parcial o con campos raros ya no se descarta entero: se rescata la asignación y el
  backup, y solo si está corrupto se archiva como `config.json.bad`.
- Aplicar es transaccional de punta a punta: archivos, config y registro se escriben con rollback.
- El backup guarda **crudo** el valor del registro cuando no es UTF-16 válido (campos aditivos
  `values_raw` y `default_name_raw`), así la restauración es lossless; los backups viejos sin esos
  campos se restauran igual que antes.

### Calidad y release

- `cargo-deny` (`deny.toml`) audita advisories, licencias (allow-list permisiva), duplicados y
  orígenes en CI.
- CI: coherencia entre `rust-toolchain.toml` y `rust-version`, `fmt`, `clippy -D warnings`,
  tests, build release y smoke test del exe release con un perfil temporal.
- Release: valida tag/versión/commit en `main`, exige que `--version` coincida exactamente con el
  tag y empaqueta dos veces para verificar que el zip sea **byte-idéntico** (reproducible).
- Dependabot para dependencias de Cargo y GitHub Actions.

### Pruebas

- Hoy son **198 tests unitarios** en `app/src` y **38 tests de integración** de la CLI
  (`app/tests/cli.rs`), más **4 ignorados** (1 unitario y 3 de la CLI: capturas offscreen que
  necesitan un escritorio real), además de los de soporte de UI: validación de import, parseo de
  `.cur`/`.ani`, escritura de cursores, saneo de DPI, invariantes de target y layout, y códigos de
  salida.
- El runner de tests corre sin ventana y sin tocar el registro real (perfil y carpetas temporales).

## v1.3.0

- **Restaurar más seguro**: pide confirmación, muestra la fecha del backup y avisa que apaga
  **Reaplicar al iniciar sesión**.
- **Backup con fecha**: se guarda cuándo se capturó.
- **Escrituras atómicas**: los archivos y el registro se escriben con rollback si algo falla, y los
  errores se muestran en pantalla.
- **Update check más cuidadoso y opcional**: `curl` con timeout y límite de tamaño, y un tilde en el
  menú **⋯** para apagarlo.
- **Accesibilidad y teclado**: foco visible, lectores de pantalla y teclado completo (flechas,
  Home/End, PageUp/PageDown).
- **Pie adaptativo** (dos filas si la ventana es angosta) y **preview fiel** (hotspot y delay reales
  del cursor).
- **Hotspots corregidos** en las manos abiertas y en las flechas con la punta en la esquina.
- **CLI más predecible**: códigos de salida documentados y uso ante argumentos inválidos, más tests de
  integración de la CLI y CI con formato + clippy.

## v1.2.0

- Rediseño de la interfaz en tres columnas: roles, detalle con preview y selector de cursores.
- Presets **WoW completo** y **Suave**, chips con el estado real del registro, backup/restaurar,
  reparar archivos, import por drag&drop, export, autostart y chequeo de actualizaciones.
- Cursores multi-tamaño (16/24/32/48 px) y `.ani` con cada frame en esos tamaños.
- CI en GitHub Actions.

## v1.1.0

- La app en Rust/egui y los cursores recomendados por rol.

## v1.0.0

- El pack de `.cur`/`.ani` y el instalador por script.
