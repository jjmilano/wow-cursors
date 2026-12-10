# Uso de WoW Cursors

Guía de referencia de la app y de la línea de comandos. Para la presentación general y la
instalación, ver el [README](../README.md); para el detalle de cada rol, [ROLES.md](ROLES.md).

La app y el `.exe` de la CLI son **el mismo binario**: sin argumentos abre la ventana; con un
comando ejecuta y sale sin abrir nada. La versión se muestra en el pie de la ventana y con
`--version`.

## La app

### La ventana

La ventana tiene cinco zonas, con el marco de piedra y oro del tema *Hierro y oro*:

- **Header** (arriba): el wordmark **WoW Cursors**, la tira de **presets** (**WoW completo** y
  **Suave (sin animaciones)**) y, a la derecha, el aviso de actualización (si hay una nueva), el
  botón **Ayuda** (F1) y el menú **⋯**.
- **Rail** (izquierda): los 17 roles de Windows con su cursor y un chip de estado leído del registro
  (no de lo que cree la app): `activo` (verde), `pendiente` (amarillo) o `no instalado` (gris).
- **Detalle** (centro): el rol elegido, con preview grande, hotspot, zoom **− 6× +**, tira de
  cuadros si el cursor es animado y el botón **Restablecer**, más la ficha con el rol, el archivo y
  el cursor asignado.
- **Selector** (derecha): la búsqueda y las pestañas **Todos**, **Animados**, **Recomendados**,
  **WoW** y **Propios**. Arriba se destacan los recomendados para el rol elegido; abajo está la
  grilla completa. Un clic o **Enter** asigna el cursor al rol.
- **Footer** (abajo): **Aplicar N cambios** (el CTA principal), el estado del esquema (incluido el
  aviso de cambios pendientes), el checkbox **Reaplicar al iniciar sesión** y **Restaurar**.

El menú **⋯** del header tiene **Importar…**, **Abrir carpeta de cursores**, **Reparar archivos**,
**Buscar actualización ahora** y el tilde **Buscar actualizaciones al iniciar**.

La ventana abre a 1280×800 (o al tamaño que entre en tu pantalla) y el layout se adapta: a 1180 px
se angostan el rail y el detalle, a 1120 el footer pasa a dos filas y a 620 las pestañas se vuelven
compactas (con un fundido y chevrons laterales). Si el alto no alcanza para el estante completo más
una fila de grilla —por ejemplo a 860×540—, el estante de **Recomendados** se colapsa en un header
accionable **RECOMENDADOS · N** con el botón **Mostrar** / **Ocultar**. El tamaño mínimo es 860×540.

Con el teclado, **Tab** recorre header → rail → detalle → selector → footer (y dentro de cada zona
sus controles); **F1** abre esta ayuda desde cualquier pantalla, salvo dentro de un campo de texto o
con un modal abierto.

### Aplicar

Elegir un cursor, cargar un preset o restablecer un rol **solo cambia la asignación guardada** en
`%APPDATA%\WoWCursors\config.json`. Para que Windows los use hay que **Aplicar** (o
`--apply`). El botón muestra cuántos cambios hay pendientes; si no hay nada del pack instalado
dice **Instalar los 17 cursores**.

Aplicar hace, en este orden:

1. genera los 17 archivos en `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\`
   (`wow-<rol>-<cursor>.cur` o `.ani` según el cursor);
2. si todavía no hay backup, guarda un snapshot del esquema previo (los 17 valores, el nombre del
   esquema y el registro de esquemas) en `config.json`;
3. escribe las rutas en `HKCU\Control Panel\Cursors` y registra el esquema *WoW Cursors* en
   *Schemes* — de forma transaccional: si Windows rechaza algo, el registro vuelve como estaba;
4. recarga los cursores con `SystemParametersInfo(SPI_SETCURSORS)`;
5. borra los `.cur`/`.ani` huérfanos que quedaron de asignaciones viejas.

Si falla algo antes de terminar, se revierten los archivos y el registro, y la app muestra el
error. Si el registro quedó bien pero Windows no recargó los cursores, el pie dice **Aplicado sin
recarga** (no *Todo aplicado*): el esquema vale igual en el próximo inicio de sesión.

### Estados del pie

El estado del pie sale de lo que realmente pasó, no de lo que la app intentó. Nunca dice **Todo
aplicado** si Windows no recargó los cursores ni si la restauración falló:

| Estado en el pie | Significado |
|---|---|
| **Nada instalado** | Ningún rol apunta al pack. Elegí un rol a la izquierda y un cursor de la derecha para empezar. |
| **N cambios sin aplicar** | Hay asignaciones guardadas en `config.json` que Windows todavía no usa. Apretá **Aplicar**. |
| **Todo aplicado** | Los 17 valores del registro apuntan a los archivos del pack y Windows recargó los cursores. Debajo muestra la versión. |
| **Aplicado sin recarga** | El registro se escribió bien, pero `SPI_SETCURSORS` no tomó el cambio. Cerrá y abrí una app (o cerrá sesión) para verlos. |
| **No se aplicó nada** | Falló la escritura del registro o un archivo no era válido; se revirtió todo y tus cursores anteriores siguen intactos. |
| **Restaurado** | Windows volvió a tu esquema anterior (o a los punteros por defecto si no había backup y usaste `--force`). |
| **No se restauró nada** | La restauración no se hizo: al backup le faltan archivos, no se pudo leer el registro o falló la escritura. Windows sigue como estaba. |
| **Restaurando…** | Estado reservado para la restauración asíncrona; con el restore actual, que es sincrónico, el pie pasa directo a **Restaurado**. |
| **Cursor importado** / **No se importó** | Resultado de **⋯ → Importar…** o de arrastrar un archivo: se guardó (y aparece en **Propios**) o se rechazó con el motivo. |
| **Hubo un problema** | Un error que no encaja en los anteriores. El detalle está en el tooltip del estado. |

Los errores de **Aplicar** y **Restaurar** además aparecen como región viva para los lectores de
pantalla y en el tooltip del pie.

### Presets

- **WoW completo**: el mapeo de la tabla del [README](../README.md#los-17-roles), con animaciones
  en Working in Background (`gauntlet-working`), Busy (`gauntlet-cast`) y Link Select
  (`openhand-pulse`).
- **Suave (sin animaciones)**: el mismo mapeo sin ningún cursor animado.

Un preset cambia los 17 roles de una y no se aplica solo: después hay que **Aplicar**.

### Restablecer un rol

**Restablecer**, arriba del preview, vuelve al cursor por defecto de la librería para el rol
elegido. Pide confirmación en dos pasos: el primer clic lo deja en **¿Restablecer?** y hay unos
segundos para confirmar; si no, vuelve a **Restablecer**. Después, **Aplicar**.

El checkbox **Hotspot** marca en el preview el píxel que Windows usa como punta del cursor, y el
zoom **− 6× +** agranda el dibujo para revisar detalles. En los cursores animados, la tira de
cuadros de abajo se puede clickear para fijar un frame.

### Importar cursores propios

Abrí **⋯ → Importar…** y elegí el archivo en el diálogo nativo de Windows, o arrastrá un `.cur` o
un `.ani` a la ventana (mientras arrastrás aparece un overlay de drop). Los dos caminos hacen lo
mismo. Se acepta:

- `.cur` con imágenes DIB de 24 o 32 bpp (si trae varios tamaños, se usa la imagen más grande);
- `.ani` en formato RIFF ACON.

Límites: 8 MB por archivo, hasta 240 frames, 4 millones de píxeles en total y 256 px por lado. Si el
archivo no cumple, la app lo rechaza con **No se importó: …** y el motivo (formato, tamaño, frames o
píxeles) y no guarda nada. Si pasa, convierte los frames a PNG en
`%APPDATA%\WoWCursors\user_frames\`, guarda la entrada en `config.json` y el cursor aparece en
el filtro **Propios**. Conserva hotspot y delay del archivo original y **no modifica tu archivo**. Al
Aplicar se genera el `.cur` o `.ani` final.

Antes de parsear el archivo, la app valida los límites que declara el `.ani` (hasta **240 pasos** por
animación): así un archivo chico no puede hacer que la app reserve memoria de más. Al cargar la
librería y la configuración también hay topes de seguridad: `config.json` y `library.json` de hasta
**4 MiB**, PNG de frames de hasta **1024×1024** y **4 Mpx**, y las rutas de frames solo pueden ser
relativas y empezar con `frames/` o `user/` — se rechazan rutas absolutas, UNC y cualquier `..`.

### Exportar

```powershell
.\wow-cursors.exe --export C:\Backup\cursores-wow
```

Escribe los 17 `.cur`/`.ani` con la asignación actual, **sin tocar el registro**. La carpeta se
crea si no existe. Sirve para backup, para compartir el pack o para asignarlos a mano en *Panel de
control → Mouse → Punteros* en otra máquina. Desde la app, **Exportar** hace lo mismo.

### Restaurar Windows

**Restaurar** en el pie **siempre pide confirmación**; el modal muestra la fecha en que se capturó
el backup (si hay) y avisa que también se apaga **Reaplicar al iniciar sesión**. Al confirmar:

- valida primero el backup: si apunta a archivos que ya no existen, **no toca nada** y lo avisa;
  desde la app no se restaura parcial (eso es `--restore --force` por CLI);
- apaga **Reaplicar al iniciar sesión**;
- vuelve el registro al esquema previo (o a los punteros por defecto de Windows si no hay backup);
- si la restauración falla, vuelve a prender el autostart;
- si la restauración fue completa, **borra el backup** de `config.json` (ya se consumió); si fue
  parcial, lo conserva para reintentar.

Si el backup está incompleto o el registro no se puede escribir, la restauración **no se hace** y el
pie lo dice: **No se restauró nada**, con el motivo en el tooltip. Si el registro quedó bien pero
Windows no recargó los cursores, el pie muestra **Restaurado** con el aviso de recarga, no un
"listo" a medias.

Restaurar **no borra** los archivos generados: quedan huérfanos y los limpia **Reparar archivos**
(o los borrás a mano). Para desinstalar del todo: Restaurar primero, después borrar el `.exe` y,
si querés, las carpetas de datos.

### Reaplicar al iniciar sesión

El checkbox del pie escribe un valor en
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` que corre `wow-cursors.exe --apply` al
entrar a Windows. Es útil si una actualización de Windows, un tema o un pack de cursores te pisa el
esquema.

Si movés el `.exe`, la ruta del autostart queda vieja: destildá y volvé a tildar el checkbox desde
la nueva ubicación. Restaurar Windows lo apaga solo.

También se puede usar el **Programador de tareas** con `--apply` en vez del autostart.

### Reparar archivos

**⋯ → Reparar archivos** borra los `.cur`/`.ani` huérfanos de la carpeta de instalación y avisa
si el registro apunta a archivos que no existen:

> Reparación: borré 0 huérfano(s). Faltan 2 archivo(s) que el registro apunta: Wait -> ...; Hand -> ...

Si hay faltantes, volvé a **Aplicar** para regenerarlos. La limpieza de huérfanos también corre en
cada Aplicar.

### Buscar actualizaciones

**⋯ → Buscar actualización ahora** consulta
`https://api.github.com/repos/jjmilano/wow-cursors/releases/latest` con `curl.exe` (timeout de
8 s y límite de tamaño). Si hay una versión nueva avisa con el tag; si estás al día, *"Estás al día
(vX.Y.Z)"*. El chequeo automático corre unos segundos después de abrir, salvo que destildes
**Buscar actualizaciones al iniciar** en el mismo menú (**⋯**). Solo avisa: no descarga ni instala
nada. Qué se envía y cómo apagarlo: [Privacidad](../README.md#privacidad).

### Cerrar

Si hay cambios sin aplicar, la app pregunta antes de cerrar. Cerrar la ventana **no deshace** lo ya
aplicado: el esquema quedó en el registro.

## Línea de comandos

```
  --apply              aplica la configuración actual
  --restore [--force] [--dry-run]
                       vuelve a tu esquema de Windows; --force restaura sólo
                       los roles cuyo archivo existe (o los punteros por
                       defecto si no hay backup); --dry-run no toca nada
  --list               muestra rol -> cursor asignado y estado
  --export <carpeta>   escribe los .cur/.ani sin tocar el registro
  --screenshot <png>   captura la UI sin abrir ventana visible [--size 1280x800]
  --version            muestra la versión
  --help               muestra esta ayuda
```

El **primer argumento** elige el comando. Un argumento desconocido imprime el uso corto en stderr y
sale con **2**: nunca abre la ventana; **un argumento de más también es error de uso** (cada comando
acepta solo los suyos: `--list foo`, `--export a b` o `--restore --force --dry-run --x` salen con
2). `--version` también acepta `-V` y `--help` acepta `-h`.

### Comandos

| Comando | Qué hace | Sale con |
|---|---|---|
| `wow-cursors.exe` | Abre la app. | — |
| `--apply` | Aplica la configuración actual: genera los archivos, guarda el backup si falta, escribe el registro y recarga los cursores. Es lo que corre el autostart. | 0 si quedó aplicado; 1 si no pudo |
| `--restore` | Vuelve al esquema anterior. Sin backup y sin esquema del pack no hace nada; con esquema del pack y sin backup pide `--force`. | 0 si restauró (o no había nada); 2 si falta `--force`; 1 si falló |
| `--restore --force` | Restaura aunque falte el backup: si el backup está incompleto, vuelve solo los roles cuyo archivo existe y deja el resto como está; si no hay backup, deja los punteros por defecto de Windows. | 0/1 |
| `--restore --dry-run` | Muestra qué haría `--restore` **sin tocar el registro ni ningún archivo**, incluido si apagaría *Reaplicar al iniciar sesión*. Acepta `--force` para simular la restauración parcial. | 0 si podría restaurar; 1 si no |
| `--list` | Tabla **rol → cursor asignado → estado** (`activo`/`pendiente`/...), calculada del registro igual que los chips de la app. | 0 |
| `--export <carpeta>` | Escribe los 17 `.cur`/`.ani` con la asignación actual, sin tocar el registro. Crea la carpeta si no existe. | 0; 2 si falta la carpeta; 1 si falló |
| `--version` / `-V` | Imprime `WoW Cursors v<versión>` (la de `app/Cargo.toml`). | 0 |
| `--help` / `-h` | Imprime la versión y el uso (los comandos de arriba). No lista los códigos de salida. | 0 |
| `--screenshot <png>` | Captura la UI a un PNG **sin abrir una ventana visible** (ver abajo). | 0 si escribió el PNG; 2 si la sintaxis es inválida |

### Códigos de salida

| Código | Significado |
|---|---|
| `0` | Todo bien. |
| `1` | Error de ejecución: no se pudo escribir algún archivo, el registro o la configuración; o `--restore`/`--dry-run` no pudo restaurar. |
| `2` | Error de uso: argumento desconocido o de más, falta la carpeta de `--export`, sintaxis inválida de `--screenshot`, o `--restore` sin backup cuando hace falta `--force`. |

### Modo captura (`--screenshot`)

```powershell
.\wow-cursors.exe --screenshot docs/app.png
.\wow-cursors.exe --screenshot preview/ui/shot.png --size 960x640
```

- Abre la app en una ventana **fuera de pantalla** (posición `-4000,-4000`), **oculta, sin foco y
  sin botón en la barra de tareas**: no te roba el mouse ni el teclado mientras corre.
- Deja correr unos frames para que las fuentes y las texturas estén cargadas, pide la captura al
  backend de egui, escribe el PNG RGBA y sale solo.
- Tamaño por defecto `1280x800`; `--size WxH` acepta de `860x540` a `4096x4096`. El tamaño es en
  **puntos lógicos** (como la ventana de la app), no en píxeles físicos.
- Acepta la ruta con carpetas relativas; el directorio tiene que existir (la app no crea carpetas
  para la captura).
- Al terminar imprime `captura <WxH> px (pedido <WxH> pt) -> <ruta>` en stderr.
- Es un modo de QA: no aplica nada, no lee ni escribe la configuración del usuario salvo el PNG.
  Para capturas en lote está `tools/shot.ps1` (ver [BUILD.md](BUILD.md#capturas-de-qa)).

### Ejemplos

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

# captura para la documentación
.\wow-cursors.exe --screenshot docs/app.png
```

> Ojo con `--restore --force`: si el esquema activo es del pack y no hay backup, deja los punteros
> **por defecto de Windows**. Los cursores que tenías antes no se pueden recuperar desde la app.

## Dónde queda todo

Todo en tu usuario; la app no pide permisos de administrador y no instala servicios.

| Qué | Dónde |
|---|---|
| Cursores generados | `%LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors\wow-<rol>-<cursor>.cur` o `.ani` |
| Config, asignación y backup | `%APPDATA%\WoWCursors\config.json` |
| Frames de cursores importados | `%APPDATA%\WoWCursors\user_frames\` |
| Esquema activo | `HKCU\Control Panel\Cursors` (17 valores + nombre del esquema) |
| Esquema registrado | `HKCU\Control Panel\Cursors\Schemes`, valor `WoW Cursors` |
| Autostart (si está tildado) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valor `WoWCursors` |

Los cursores se escriben como `REG_EXPAND_SZ` con la ruta completa, para que Windows los resuelva
aunque cambie la letra del disco. Los archivos y la configuración se escriben de forma atómica: si
algo falla no queda un archivo a medias.

Si `config.json` está corrupto, la app lo archiva al lado como `config.json.bad` (y
`.bad.1`, `.bad.2`... sin pisar los anteriores) y arranca con la configuración por defecto.

### El backup

Se captura **una sola vez**, la primera vez que aplicás y siempre que el esquema activo no sea ya
*WoW Cursors*: es tu punto de restauración original. **No se recaptura** ni se pisa; si tiene más
de 30 días la app lo conserva y avisa que es viejo. Una restauración completa lo consume (se borra
de `config.json`); una parcial lo conserva.

Para una copia aparte usá **Exportar** o copiá `config.json` con la app cerrada.

## Restaurar Windows sin la app

*Panel de control → Mouse → Punteros → Esquema* → **Windows predeterminado** (o *Ninguno*) →
Aplicar. Con la app: **Restaurar** (o `--restore`) usa el backup si existe; `--restore --force`
es la última opción cuando ya no hay backup.

Si borraste el `.exe` o la carpeta de datos sin restaurar, el registro sigue apuntando a archivos
que no existen y Windows cae al cursor por defecto rol por rol. El esquema predeterminado del Panel
de control siempre te saca de ahí.

## Problemas conocidos

La mayoría están en el README: [Solución de problemas](../README.md#solución-de-problemas). Los
casos raros de cada rol (y por qué algunos casi nunca se ven) están en
[ROLES.md](ROLES.md#casos-raros).

### La app no abre o queda en una pantalla en blanco

La app dibuja con **OpenGL 3.3**; el detalle técnico está en
[BUILD.md](BUILD.md#backend-gráfico-y-wowc_backend). Si el controlador no lo soporta (VM, RDP,
Windows Server con *GDI Generic*), GL falla y la app **se relanza sola** con el backend automático,
avisando por stderr *"No pude abrir la GUI con OpenGL; reintento con el backend automático (…)."*

Si aun así no abre, forzá el backend desde PowerShell:

```powershell
$env:WOWC_BACKEND = 'auto'
.\wow-cursors.exe
```

`auto` deja que wgpu elija; `vulkan` y `dx12` fuerzan ese backend. Para dejarlo fijo, definí la
variable de entorno de usuario `WOWC_BACKEND` con el valor que funcione (sin variable, el default
es GL).

## Licencias

El código es MIT ([LICENSE](../LICENSE)). Las fuentes y el arte de terceros que se distribuyen con
el binario tienen sus propios avisos: [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md) y
[docs/licenses](licenses/CRATES.md).
