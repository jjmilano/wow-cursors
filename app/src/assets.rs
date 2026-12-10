//! Carga de la libreria de arte (assets/library.json + PNGs) y texturas.
//! La libreria se puede usar desde disco (junto al .exe, para poder actualizar
//! arte sin recompilar) o embebida en el binario (asi el .exe funciona solo).

use crate::model::{Backup, Config, Entry, Frame, Library};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

static EMBEDDED_LIBRARY: &str = include_str!("../assets/library.json");
static EMBEDDED_FRAMES: include_dir::Dir<'_> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/frames");

// ---------------------------------------------------------------------------
// P2-2 (auditoria de seguridad v1.4.0): politica de rutas de frames, tope de
// lectura de los JSON y limites del decodificador PNG.
// ---------------------------------------------------------------------------

/// Prefijo de los frames de la libreria, junto al .exe o embebidos.
const FRAME_PREFIX_LIB: &str = "frames/";
/// Prefijo de los PNG que importa el usuario (%APPDATA%/WoWCursors/user_frames).
const FRAME_PREFIX_USER: &str = "user/";

/// Tope de lectura de library.json y config.json (P2-2/P3-2). Un JSON real pesa
/// pocos KB: 4 MiB deja lugar a cientos de entradas custom sin permitir que un
/// archivo enorme agote la memoria al cargarlo.
const MAX_JSON_BYTES: u64 = 4 * 1024 * 1024;

/// Lado maximo de un PNG de frame (P2-2). El .cur/.ani que genera la app admite
/// 1..=256, asi que 1024 deja aire para frames viejos y corta un PNG de 5000x5000
/// mirando solo su cabecera, sin descomprimirlo.
const MAX_FRAME_DIM: u32 = 1024;

/// Tope de pixeles de un frame (P2-2). Se le pasa al decodificador como tope de
/// memoria (4 bytes por pixel RGBA = 16 MiB) y se revalida despues de decodificar.
const MAX_FRAME_PIXELS: usize = 4_000_000;

/// Memoria maxima que puede reservar el decodificador para un frame: 4 Mpx RGBA.
const MAX_FRAME_ALLOC: u64 = (MAX_FRAME_PIXELS as u64) * 4;

/// Frames maximos de una entrada custom: mas que esto no lo puede escribir un
/// .cur/.ani de la app (curwriter::MAX_FRAMES), asi que una config con miles de
/// frames solo sirve para hacer trabajar de mas a la UI.
const MAX_ENTRY_FRAMES: usize = 256;

/// Separa una referencia de frame en (prefijo, archivo) solo si es relativa y
/// segura (P2-2). Acepta exclusivamente "frames/<archivo>" o "user/<archivo>".
/// Rechaza rutas absolutas (C:\\... o /etc/...), UNC (\\server\share\...),
/// componentes vacios y cualquier '..' que intente salir de la carpeta.
fn split_frame_rel(rel: &str) -> Option<(&'static str, &str)> {
    let (prefix, rest) = match rel.strip_prefix(FRAME_PREFIX_LIB) {
        Some(r) => (FRAME_PREFIX_LIB, r),
        None => (FRAME_PREFIX_USER, rel.strip_prefix(FRAME_PREFIX_USER)?),
    };
    if rest.is_empty()
        || rest == "."
        || rest == ".."
        || rest.contains('/')
        || rest.contains('\\')
        || rest.contains(':')
        || rest.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some((prefix, rest))
}

/// Raíz de los assets, calculada una sola vez por proceso (BE-28).
///
/// Antes llamaba a `std::env::current_exe()` en cada consulta (lo hace la UI al
/// cargar la librería y los frames); la ruta del .exe no cambia mientras vivimos.
/// Se reusa el cache de winsys (`exe_actual`, OnceLock).
pub fn asset_root() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(compute_asset_root).clone()
}

fn compute_asset_root() -> PathBuf {
    // 1) junto al .exe   2) carpeta del proyecto (cargo run)   3) cwd
    if let Some(exe) = crate::winsys::exe_actual() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join("assets"), dir.join("..").join("assets")] {
                if cand.join("library.json").exists() {
                    return cand;
                }
            }
        }
    }
    if let Some(m) = option_env!("CARGO_MANIFEST_DIR") {
        let p = Path::new(m).join("assets");
        if p.join("library.json").exists() {
            return p;
        }
    }
    PathBuf::from("assets")
}

pub fn embedded_library() -> Result<Library, String> {
    serde_json::from_str(EMBEDDED_LIBRARY)
        .map_err(|e| format!("library.json embebida invalida: {}", e))
}

fn empty_library(note: &str) -> Library {
    Library {
        version: 0,
        name: format!("ERROR: {}", note),
        roles: vec![],
        entries: vec![],
        presets: vec![],
    }
}

/// Carga la libreria y devuelve un aviso si el library.json de disco no sirvio y
/// hubo que usar la embebida. Asi una edicion rota del JSON no deja la app vacia
/// (y no puede terminar borrando los cursores instalados).
pub fn load_library_checked() -> (Library, Option<String>) {
    load_library_at(&asset_root().join("library.json"))
}

/// Carga la libreria desde path aplicando el tope de lectura de P2-2. Si el
/// archivo es demasiado grande no se parsea: se usa la embebida y se devuelve el
/// aviso para que la UI lo muestre (build_app lo suma a sus warnings).
fn load_library_at(path: &Path) -> (Library, Option<String>) {
    match read_json_capped(path, MAX_JSON_BYTES) {
        CappedRead::Content(raw) => match serde_json::from_str::<Library>(&raw) {
            Ok(lib) => (lib, None),
            Err(e) => {
                let note = format!(
                    "{} no es una libreria valida ({}); uso la embebida",
                    path.display(),
                    e
                );
                match embedded_library() {
                    Ok(lib) => (lib, Some(note)),
                    Err(e2) => (empty_library(&e2), Some(e2)),
                }
            }
        },
        CappedRead::TooLarge(len) => {
            let note = format!(
                "{} pesa {} MiB (maximo {} MiB); uso la libreria embebida",
                path.display(),
                len / (1024 * 1024),
                MAX_JSON_BYTES / (1024 * 1024)
            );
            match embedded_library() {
                Ok(lib) => (lib, Some(note)),
                Err(e) => (empty_library(&e), Some(e)),
            }
        }
        CappedRead::Missing => match embedded_library() {
            Ok(lib) => (lib, None),
            Err(e) => (empty_library(&e), Some(e)),
        },
    }
}

/// Resultado de leer un JSON con tope de bytes (P2-2). Solo un archivo con
/// contenido valido se parsea: Missing conserva el comportamiento de siempre
/// (primer arranque o archivo ilegible) y TooLarge es un archivo que la app no
/// escribio y no debe cargar.
enum CappedRead {
    Content(String),
    Missing,
    TooLarge(u64),
}

/// Lee un archivo de texto sin permitir que crezca mas de max bytes: se lee como
/// mucho max+1 y, si se llego al tope, se rechaza sin parsear. Cubre tanto un
/// archivo enorme en disco como uno que crezca despues de mirar el tamano.
fn read_json_capped(p: &Path, max: u64) -> CappedRead {
    let f = match std::fs::File::open(p) {
        Ok(f) => f,
        Err(_) => return CappedRead::Missing,
    };
    let mut raw = String::new();
    if f.take(max.saturating_add(1))
        .read_to_string(&mut raw)
        .is_err()
    {
        return CappedRead::Missing;
    }
    if raw.len() as u64 > max {
        CappedRead::TooLarge(raw.len() as u64)
    } else {
        CappedRead::Content(raw)
    }
}

#[cfg(test)]
pub fn load_library() -> Result<Library, String> {
    let (lib, note) = load_library_checked();
    match (lib.roles.is_empty(), note) {
        (true, Some(e)) => Err(e),
        _ => Ok(lib),
    }
}

/// Decodifica un PNG de frame respetando los limites de P2-2: dimensiones
/// maximas y memoria maxima. El limite de tamano lo aplica el decodificador de
/// PNG al leer la cabecera, antes de descomprimir, asi un 5000x5000 se rechaza
/// sin reservar cientos de MiB.
fn decode_png<R: std::io::BufRead + std::io::Seek>(reader: R, what: &str) -> Result<Frame, String> {
    // Limits es #[non_exhaustive]: no se puede construir con struct literal,
    // asi que se parte del default y se pisan los tres topes que importan.
    #[allow(clippy::field_reassign_with_default)]
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_FRAME_DIM);
    limits.max_image_height = Some(MAX_FRAME_DIM);
    limits.max_alloc = Some(MAX_FRAME_ALLOC);
    let mut img_reader = image::ImageReader::with_format(reader, image::ImageFormat::Png);
    img_reader.limits(limits);
    let img = img_reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => format!(
            "{}: PNG demasiado grande (maximo {}x{} y {} Mpx)",
            what,
            MAX_FRAME_DIM,
            MAX_FRAME_DIM,
            MAX_FRAME_PIXELS / 1_000_000
        ),
        e => format!("{}: {}", what, e),
    })?;
    let img = img.to_rgba8();
    let px = (img.width() as usize).saturating_mul(img.height() as usize);
    if px == 0 || px > MAX_FRAME_PIXELS {
        return Err(format!(
            "{}: PNG de {}x{} fuera del maximo ({}x{} y {} Mpx)",
            what,
            img.width(),
            img.height(),
            MAX_FRAME_DIM,
            MAX_FRAME_DIM,
            MAX_FRAME_PIXELS / 1_000_000
        ));
    }
    Ok(Frame {
        w: img.width(),
        h: img.height(),
        px: img.into_raw(),
    })
}

fn decode_png_bytes(bytes: &[u8], what: &str) -> Result<Frame, String> {
    decode_png(std::io::Cursor::new(bytes), what)
}

fn decode_png_file(path: &Path) -> Result<Frame, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    decode_png(std::io::BufReader::new(f), &path.display().to_string())
}

/// Carga el frame `rel` de una entrada. La ruta se valida antes de tocar el
/// disco (P2-2): solo frames/<archivo> o user/<archivo> relativos y sin '..',
/// asi una entrada custom hostil no puede leer una ruta absoluta ni una UNC.
pub fn load_frame(roots: &Path, rel: &str) -> Result<Frame, String> {
    let (prefix, file) = split_frame_rel(rel).ok_or_else(|| {
        format!(
            "frame '{}' rechazado: la ruta debe ser relativa y empezar con '{}' o '{}'",
            rel, FRAME_PREFIX_LIB, FRAME_PREFIX_USER
        )
    })?;
    // 1) junto a los assets (caso normal de la libreria).
    let p = roots.join(prefix).join(file);
    if p.exists() {
        return decode_png_file(&p);
    }
    // 2) embebido en el binario.
    if prefix == FRAME_PREFIX_LIB {
        if let Some(f) = EMBEDDED_FRAMES.get_file(file) {
            return decode_png_bytes(f.contents(), file);
        }
    }
    // 3) carpeta de frames importados por el usuario.
    if prefix == FRAME_PREFIX_USER {
        let up = user_frames_dir().join(file);
        if up.exists() {
            return decode_png_file(&up);
        }
    }
    Err(format!(
        "no encontre el frame {} (busque en {})",
        rel,
        roots.display()
    ))
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("WoWCursors")
}

pub fn user_frames_dir() -> PathBuf {
    config_dir().join("user_frames")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> Config {
    load_config_at(&config_dir())
}

/// Carga `config.json` desde `dir` (recibe el directorio para poder testearla).
///
/// Política ante archivos raros (BE-03/BE-22), en este orden:
///
/// 1. **Parseo tolerante.** Todos los campos conocidos de `Config`/`Entry` tienen
///    `#[serde(default)]` y `serde` ignora los desconocidos, así que un JSON
///    parcial o escrito por otra versión no pierde backup/assign/last_applied.
/// 2. **Rescate campo por campo.** Si el parseo tipado falla igual (un `assign`
///    con valores no-string, un `last_applied` numérico, un `backup` con forma
///    rara), no se descarta todo: se rescata lo que se pueda (backup, assign,
///    last_applied, flags y las entradas custom que parseen). Perder una entrada
///    rota es aceptable; perder el backup del usuario no.
/// 3. **Evidencia preservada.** Cuando hubo que rescatar, el original se archiva
///    con nombre único (`config.json.bad`, `.bad.1`, `.bad.2`, ...) para no
///    pisar el `.bad` de una corrupción anterior.
/// 4. **Migración no destructiva.** Una config sin `schema_version` se lee como
///    esquema 1 y se sube al actual agregando defaults; nunca se borran campos.
fn load_config_at(dir: &Path) -> Config {
    let p = dir.join("config.json");
    let raw = match read_json_capped(&p, MAX_JSON_BYTES) {
        CappedRead::Content(s) => s,
        // Sin config (primer arranque) o ilegible: default. Un archivo que no se
        // puede leer por permisos no es corrupción, no se archiva.
        CappedRead::Missing => return Config::default(),
        CappedRead::TooLarge(len) => {
            // P2-2: un config.json de varios MiB no lo escribio la app. No se
            // parsea (leerlo entero es el DoS) y se archiva como corrupción, igual
            // que un JSON invalido, para que el proximo arranque sea limpio.
            eprintln!(
                "{} pesa {} bytes (maximo {}); lo archivo como corrupcion",
                p.display(),
                len,
                MAX_JSON_BYTES
            );
            let _ = archive_corrupt_config(&p);
            return Config::default();
        }
    };
    let (cfg, rescued) = parse_config(&raw);
    if rescued {
        let _ = archive_corrupt_config(&p);
    }
    cfg
}

/// Parsea `config.json`. Devuelve `(config, rescatada)`: `rescatada == true`
/// significa que el JSON no tenía la forma esperada y hubo que rescatar campo
/// por campo (el rescatado también es usable, con los campos que no se pudieron
/// leer en su default). En ambos casos el `Config` devuelto está normalizado y
/// migrado al esquema actual.
fn parse_config(raw: &str) -> (Config, bool) {
    match serde_json::from_str::<Config>(raw) {
        Ok(cfg) => (sanitize_config(cfg).migrate(), false),
        Err(_) => (sanitize_config(rescue_config(raw)).migrate(), true),
    }
}

/// Igual que `parse_config` pero sin distinguir si hubo rescate: lo usan el
/// merge de guardado y los tests.
fn parse_config_lenient(raw: &str) -> Config {
    parse_config(raw).0
}

/// Arma un `Config` con lo que se pueda rescatar de un JSON que no parseó como
/// `Config` (BE-03). Si ni siquiera es un objeto JSON no hay nada que rescatar.
fn rescue_config(raw: &str) -> Config {
    let value: serde_json::Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return Config::default(),
    };
    let obj = match value.as_object() {
        Some(o) => o,
        None => return Config::default(),
    };
    let mut cfg = Config::default();
    if let Some(v) = obj.get("schema_version").and_then(|v| v.as_u64()) {
        cfg.schema_version = v.min(u32::MAX as u64) as u32;
    }
    cfg.assign = salvage_string_map(obj.get("assign"));
    if let Some(s) = obj.get("last_applied").and_then(|v| v.as_str()) {
        cfg.last_applied = s.to_string();
    }
    cfg.backup = salvage_backup(obj.get("backup"));
    if let Some(b) = obj.get("autostart").and_then(|v| v.as_bool()) {
        cfg.autostart = b;
    }
    if let Some(b) = obj.get("check_updates").and_then(|v| v.as_bool()) {
        cfg.check_updates = b;
    }
    if let Some(arr) = obj.get("custom_entries").and_then(|v| v.as_array()) {
        cfg.custom_entries = arr
            .iter()
            .filter_map(|v| serde_json::from_value::<Entry>(v.clone()).ok())
            .collect();
    }
    cfg
}

fn salvage_string_map(value: Option<&serde_json::Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = value.and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                out.insert(k.clone(), s.to_string());
            }
        }
    }
    out
}

fn salvage_backup(value: Option<&serde_json::Value>) -> Option<Backup> {
    let obj = value?.as_object()?;
    let backup = Backup {
        default_name: obj
            .get("default_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        values: salvage_string_map(obj.get("values")),
        // BE-24: si hubo que rescatar el config, la copia cruda (rutas no-UTF16)
        // se pierde y el restore cae al texto de `values`, como antes del fix.
        ..Default::default()
    };
    // Un backup sin nombre ni valores no sirve para restaurar y haría creer a la
    // app que ya hay backup: mejor ninguno.
    if backup.default_name.is_empty() && backup.values.is_empty() {
        None
    } else {
        Some(backup)
    }
}

/// Normaliza lo cargado para que una entrada custom vieja o incompleta degrade
/// ELLA sola en vez de tirar la config o bloquear los applies (BE-06). El
/// backup/assign/last_applied no se tocan.
fn sanitize_config(mut cfg: Config) -> Config {
    cfg.custom_entries = cfg
        .custom_entries
        .into_iter()
        .filter_map(sanitize_custom_entry)
        .collect();
    cfg
}

/// Devuelve la entrada normalizada o `None` si no tiene lo mínimo para existir
/// (id y al menos un frame seguro).
///
/// P2-2: los frames de una entrada custom salen de config.json, un archivo que
/// puede contener cualquier cosa, así que se validan con la misma política que
/// `load_frame` (solo `frames/...` o `user/...`, relativos y sin `..`) antes de
/// que main.rs los use para leer del disco. También se recorta la cantidad: una
/// entrada con miles de frames no la puede generar la app y solo hace trabajar
/// de más a la UI.
fn sanitize_custom_entry(mut e: Entry) -> Option<Entry> {
    e.frames.retain(|f| split_frame_rel(f).is_some());
    e.frames.truncate(MAX_ENTRY_FRAMES);
    if e.id.trim().is_empty() || e.frames.is_empty() {
        return None;
    }
    e.nframes = e.frames.len();
    e.animated = e.frames.len() > 1;
    if e.delays.len() != e.frames.len() {
        e.delays.clear();
    }
    if e.delay == 0 {
        e.delay = 120;
    }
    if !(1..=256).contains(&e.width) {
        e.width = 32;
    }
    if !(1..=256).contains(&e.height) {
        e.height = 32;
    }
    let w = e.width as i32;
    let h = e.height as i32;
    e.hotspot = [e.hotspot[0].clamp(0, w - 1), e.hotspot[1].clamp(0, h - 1)];
    Some(e)
}

/// Archiva (rename) un `config.json` corrupto al lado, sin pisar un `.bad`
/// anterior: `config.json.bad`, `config.json.bad.1`, `.bad.2`, ... (BE-03).
/// Devuelve la ruta archivada o `None` si no se pudo.
fn archive_corrupt_config(p: &Path) -> Option<PathBuf> {
    let name = p.file_name()?.to_string_lossy().to_string();
    for i in 0u32..1000 {
        let candidate = if i == 0 {
            p.with_file_name(format!("{}.bad", name))
        } else {
            p.with_file_name(format!("{}.bad.{}", name, i))
        };
        if candidate.exists() {
            continue;
        }
        return match std::fs::rename(p, &candidate) {
            Ok(()) => Some(candidate),
            Err(_) => None,
        };
    }
    None
}

/// Nombre de archivo temporal unico por proceso e intento (dos instancias de la
/// app no se pisan el tmp a mitad de la escritura).
fn save_tmp_path(p: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = format!(
        "{}.{}-{}-{}.tmp",
        p.file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "config.json".to_string()),
        std::process::id(),
        n,
        secs
    );
    p.with_file_name(name)
}

/// Modo de guardado (BE-22): que "no borrar el backup del disco" sea una
/// decisión explícita de la llamada y no un bool suelto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveMode {
    /// Un guardado normal nunca deja al usuario sin backup: si en memoria no hay
    /// backup y el disco sí tiene uno, se conserva el del disco. Protege de una
    /// instancia desincronizada.
    MergeBackup,
    /// Escribe exactamente lo que hay en memoria. Es el ÚNICO modo que puede
    /// borrar el backup del disco: lo usa "Restaurar Windows" cuando el backup
    /// ya se consumió (si no, un merge lo resucitaría para siempre).
    Exact,
}

fn save_config_at(dir: &Path, cfg: &Config, mode: SaveMode) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("no pude crear {}: {}", dir.display(), e))?;
    let p = dir.join("config.json");
    let mut to_write = cfg.clone();
    // Migración no destructiva al guardar: nunca se persiste un esquema viejo.
    if to_write.schema_version < crate::model::CURRENT_SCHEMA_VERSION {
        to_write.schema_version = crate::model::CURRENT_SCHEMA_VERSION;
    }
    if mode == SaveMode::MergeBackup && to_write.backup.is_none() {
        // Parseo tolerante del disco: un config.json parcial sigue aportando su
        // backup en vez de descartarlo por algún campo raro. Con tope de bytes
        // (P2-2): si el archivo es hostil y enorme, se ignora el merge.
        if let CappedRead::Content(raw) = read_json_capped(&p, MAX_JSON_BYTES) {
            if let Some(disk) = parse_config_lenient(&raw).backup {
                to_write.backup = Some(disk);
            }
        }
    }
    let json = serde_json::to_string_pretty(&to_write).map_err(|e| e.to_string())?;
    write_durable(&p, json.as_bytes())
}

/// Escribe `bytes` en `path` de forma atómica y durable (BE-02): tmp único en el
/// mismo directorio, `write_all` + `sync_all` y recién ahí el rename. El sync
/// asegura que un corte de luz entre la escritura y el rename no deje un
/// `config.json` truncado; el rename sigue siendo lo que publica el archivo.
/// Ante cualquier error se borra el tmp para no dejarlo tirado.
fn write_durable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = save_tmp_path(path);
    let written = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude escribir {}: {}", tmp.display(), e));
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude reemplazar {}: {}", path.display(), e));
    }
    Ok(())
}

/// Guarda config.json de forma atómica y durable y devuelve el error si no pudo.
/// Nunca borra un backup existente en disco: una instancia con backup viejo en
/// memoria (o sin backup) no puede dejar sin backup a la app.
pub fn try_save_config(cfg: &Config) -> Result<(), String> {
    save_config_at(&config_dir(), cfg, SaveMode::MergeBackup)
}

/// Igual que try_save_config pero SÍ permite persistir backup=None. La usa solo
/// "Restaurar Windows": ahí el backup se consumió y hay que borrarlo del disco.
pub fn try_save_config_clearing_backup(cfg: &Config) -> Result<(), String> {
    save_config_at(&config_dir(), cfg, SaveMode::Exact)
}

pub fn save_config(cfg: &Config) {
    if let Err(e) = try_save_config(cfg) {
        eprintln!("No pude guardar la configuracion: {}", e);
    }
}

/// Ruta de un frame de usuario dentro de `dir`, sólo si es relativa y segura
/// (nada de `..`, subcarpetas ni rutas absolutas): los frames custom se
/// referencian como `user/<archivo>.png` y nunca deben poder apuntar afuera.
#[allow(dead_code)] // BE-29 (P3): hoy sólo la usan tests; falta cablear el borrado de entradas custom.
fn frame_path_in(dir: &Path, rel: &str) -> Option<PathBuf> {
    // Misma política que load_frame (P2-2), pero solo para frames de usuario:
    // es la carpeta de la que esta cadena borra archivos.
    let (prefix, rest) = split_frame_rel(rel)?;
    if prefix != FRAME_PREFIX_USER {
        return None;
    }
    Some(dir.join(rest))
}

/// Frames de `entry` que ninguna otra entrada usa (BE-29). Se compara por id,
/// así el llamador puede pasar las entradas restantes o la lista completa.
#[allow(dead_code)] // BE-29: ver frame_path_in.
fn frames_only_used_by(dir: &Path, entry: &Entry, others: &[Entry]) -> Vec<PathBuf> {
    let compartidos: BTreeSet<&str> = others
        .iter()
        .filter(|e| e.id != entry.id)
        .flat_map(|e| e.frames.iter().map(|f| f.as_str()))
        .collect();
    let mut out = Vec::new();
    for rel in &entry.frames {
        if compartidos.contains(rel.as_str()) {
            continue;
        }
        if let Some(p) = frame_path_in(dir, rel) {
            out.push(p);
        }
    }
    out
}

/// Borra los PNG de una entrada custom que se está eliminando (BE-29).
/// Best-effort: no falla si el frame no existe y no toca frames compartidos con
/// otras entradas. Devuelve avisos de los borrados que fallaron por algo que no
/// sea "no existía". `entries` puede ser la lista completa (la propia entrada se
/// ignora por id) o la de las restantes.
#[allow(dead_code)] // BE-29 (P3): API para que la UI/main.rs borre una entrada custom; hoy sólo la usan tests.
pub fn remove_custom_entry_frames(entry: &Entry, entries: &[Entry]) -> Vec<String> {
    remove_custom_entry_frames_in(&user_frames_dir(), entry, entries)
}

#[allow(dead_code)] // BE-29: ver remove_custom_entry_frames.
fn remove_custom_entry_frames_in(dir: &Path, entry: &Entry, entries: &[Entry]) -> Vec<String> {
    let mut avisos = Vec::new();
    for p in frames_only_used_by(dir, entry, entries) {
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => avisos.push(format!("no pude borrar {}: {}", p.display(), e)),
        }
    }
    avisos
}

pub fn find<'a>(lib: &'a Library, id: &str) -> Option<&'a Entry> {
    lib.entries.iter().find(|e| e.id == id)
}

/// Nombre del archivo que se genera en WoWCursors para un rol+entrada.
/// Incluye el id de la entrada: un mismo rol puede tener varios cursores
/// (ej. `wow-arrow-gauntlet.cur` vs `wow-arrow-openhand.cur`), asi el registro
/// alcanza para identificar cual esta instalado sin adivinar por contenido.
pub fn cursor_filename(role_id: &str, entry: &Entry) -> String {
    let ext = if entry.frames.len() > 1 { "ani" } else { "cur" };
    format!(
        "wow-{}-{}.{}",
        role_id.to_lowercase(),
        file_id(&entry.id),
        ext
    )
}

/// Id de cursor seguro para usar en un nombre de archivo.
fn file_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// Escribe un PNG de frame de forma atómica y durable (P3-6): se codifica en
/// memoria y se publica con `write_durable` (tmp + rename). Si falla a mitad de
/// camino no queda un PNG truncado ni un tmp huérfano apuntado por la config.
pub fn write_png_frame(frame: &Frame, path: &Path) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let buf = image::RgbaImage::from_raw(frame.w, frame.h, frame.px.clone())
        .ok_or_else(|| "tamano de frame invalido".to_string())?;
    let mut png = Vec::new();
    buf.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("{}: {}", path.display(), e))?;
    write_durable(path, &png)
}

/// Validacion estructural de la libreria (ids, referencias, hotspots). Devuelve avisos.
pub fn validate(lib: &Library) -> Vec<String> {
    let mut errs = Vec::new();
    if lib.roles.is_empty() {
        errs.push("la libreria no tiene roles".to_string());
    }
    if lib.entries.is_empty() {
        errs.push("la libreria no tiene cursores".to_string());
    }
    let entry_ids: BTreeSet<&str> = lib.entries.iter().map(|e| e.id.as_str()).collect();
    if entry_ids.len() != lib.entries.len() {
        errs.push("hay cursores con id repetido".to_string());
    }
    let role_ids: BTreeSet<&str> = lib.roles.iter().map(|r| r.id.as_str()).collect();
    if role_ids.len() != lib.roles.len() {
        errs.push("hay roles con id repetido".to_string());
    }
    let preset_ids: BTreeSet<&str> = lib.presets.iter().map(|p| p.id.as_str()).collect();
    if preset_ids.len() != lib.presets.len() {
        errs.push("hay presets con id repetido".to_string());
    }
    for r in &lib.roles {
        if !entry_ids.contains(r.default.as_str()) {
            errs.push(format!("rol {}: default '{}' no existe", r.id, r.default));
        }
        for rec in &r.recs {
            if !entry_ids.contains(rec.as_str()) {
                errs.push(format!("rol {}: recomendado '{}' no existe", r.id, rec));
            }
        }
    }
    for p in &lib.presets {
        for (role, eid) in &p.assign {
            if !role_ids.contains(role.as_str()) {
                errs.push(format!("preset {}: rol '{}' no existe", p.id, role));
            }
            if !entry_ids.contains(eid.as_str()) {
                errs.push(format!(
                    "preset {} rol {}: cursor '{}' no existe",
                    p.id, role, eid
                ));
            }
        }
    }
    for e in &lib.entries {
        if e.frames.is_empty() {
            errs.push(format!("cursor {}: sin frames", e.id));
        }
        if e.nframes == 0 || e.nframes != e.frames.len() {
            errs.push(format!(
                "cursor {}: nframes ({}) no coincide con frames ({})",
                e.id,
                e.nframes,
                e.frames.len()
            ));
        }
        if !e.delays.is_empty() && e.delays.len() != e.frames.len() {
            errs.push(format!(
                "cursor {}: delays ({}) no coincide con frames ({})",
                e.id,
                e.delays.len(),
                e.frames.len()
            ));
        }
        // Dimensiones declaradas: el .cur/.ani que se genera las usa y Windows
        // espera 1..=256 (curwriter tambien rechaza el resto).
        if !(1..=256).contains(&e.width) || !(1..=256).contains(&e.height) {
            errs.push(format!(
                "cursor {}: tamaño declarado invalido ({}x{})",
                e.id, e.width, e.height
            ));
        }
        let w = e.width.max(1) as i32;
        let h = e.height.max(1) as i32;
        if e.hotspot[0] < 0 || e.hotspot[0] >= w || e.hotspot[1] < 0 || e.hotspot[1] >= h {
            errs.push(format!("cursor {}: hotspot fuera de rango", e.id));
        }
    }
    errs
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_library_is_valid() {
        let lib = load_library().expect("library.json embebida");
        assert_eq!(lib.roles.len(), 17);
        assert!(validate(&lib).is_empty(), "avisos: {:?}", validate(&lib));
    }

    #[test]
    fn cursor_filenames_are_unique_per_role() {
        let lib = load_library().expect("library.json embebida");
        for role in &lib.roles {
            let names: BTreeSet<String> = lib
                .entries
                .iter()
                .map(|e| cursor_filename(&role.id, e))
                .collect();
            assert_eq!(
                names.len(),
                lib.entries.len(),
                "rol {}: nombres repetidos",
                role.id
            );
            for n in &names {
                assert!(
                    n.starts_with("wow-") && (n.ends_with(".cur") || n.ends_with(".ani")),
                    "nombre raro: {}",
                    n
                );
            }
        }
    }

    /// Directorio temporal único por test (no toca el APPDATA real).
    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "wowcursors-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn entry_de_prueba(id: &str, frames: &[&str]) -> Entry {
        Entry {
            id: id.to_string(),
            label: id.to_string(),
            desc: String::new(),
            group: "custom".to_string(),
            hotspot: [0, 0],
            frames: frames.iter().map(|f| f.to_string()).collect(),
            delay: 120,
            delays: vec![],
            animated: false,
            nframes: frames.len(),
            width: 32,
            height: 32,
        }
    }

    fn config_con_backup() -> Config {
        let mut values = BTreeMap::new();
        values.insert("Arrow".to_string(), "aero_arrow.cur".to_string());
        Config {
            backup: Some(Backup {
                default_name: "Windows Default".to_string(),
                values,
                captured_at: Some("2026-12-09T22:15:00Z".to_string()),
                ..Default::default()
            }),
            ..Config::default()
        }
    }

    #[test]
    fn config_parcial_conserva_backup_y_assign() {
        // JSON válido al que le faltan casi todos los campos y además trae un
        // campo desconocido (versión futura): no se pierde lo que sí está.
        let raw = r#"{
            "backup": {"default_name": "Windows Default", "values": {"Arrow": "aero_arrow.cur"}},
            "assign": {"Arrow": "wow-arrow-gauntlet"},
            "campo_de_una_version_futura": {"x": 1}
        }"#;
        let cfg = parse_config_lenient(raw);
        let backup = cfg.backup.expect("el backup no se pierde");
        assert_eq!(backup.default_name, "Windows Default");
        assert_eq!(
            backup.values.get("Arrow").map(String::as_str),
            Some("aero_arrow.cur")
        );
        assert_eq!(
            cfg.assign.get("Arrow").map(String::as_str),
            Some("wow-arrow-gauntlet")
        );
        assert_eq!(cfg.schema_version, crate::model::CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn config_con_entrada_custom_incompleta_conserva_el_backup() {
        // Entrada sin nframes/delay/width: el parseo tolerante la completa con
        // defaults en vez de invalidar toda la config (y con ella el backup).
        let raw = r#"{
            "backup": {"default_name": "Windows Default", "values": {}},
            "custom_entries": [{"id": "custom-1", "label": "x", "frames": ["user/custom-1-0.png"]}]
        }"#;
        let cfg = parse_config_lenient(raw);
        assert!(cfg.backup.is_some());
        assert_eq!(cfg.custom_entries.len(), 1);
        let e = &cfg.custom_entries[0];
        assert_eq!(e.nframes, 1);
        assert_eq!(e.delay, 120);
        assert_eq!((e.width, e.height), (32, 32));
    }

    #[test]
    fn entrada_custom_invalida_se_descarta_sin_perder_la_config() {
        let raw = r#"{
            "backup": {"default_name": "Windows Default", "values": {}},
            "custom_entries": [
                {"id": "", "frames": ["user/x.png"]},
                {"id": "custom-2", "frames": []},
                {"id": "custom-3", "frames": ["user/x.png"]}
            ]
        }"#;
        let cfg = parse_config_lenient(raw);
        assert!(cfg.backup.is_some(), "la config sobrevive a entradas rotas");
        assert_eq!(cfg.custom_entries.len(), 1);
        assert_eq!(cfg.custom_entries[0].id, "custom-3");
    }

    #[test]
    fn config_corrupta_rescata_campos_y_archiva_sin_pisar_el_bad() {
        let dir = temp_dir("rescate");
        // last_applied numérico: el parseo tipado falla, pero el resto se rescata.
        let original = r#"{
            "backup": {"default_name": "Windows Default", "values": {}},
            "assign": {"Arrow": "wow-arrow-gauntlet"},
            "last_applied": 42
        }"#;
        std::fs::write(dir.join("config.json"), original).unwrap();
        // Corrida anterior ya dejó un .bad: este no se puede pisar.
        std::fs::write(dir.join("config.json.bad"), "VIEJO").unwrap();

        let cfg = load_config_at(&dir);
        assert_eq!(cfg.last_applied, "", "el campo roto cae a su default");
        assert!(cfg.backup.is_some(), "el backup se rescata campo por campo");
        assert_eq!(
            cfg.assign.get("Arrow").map(String::as_str),
            Some("wow-arrow-gauntlet")
        );

        assert_eq!(
            std::fs::read_to_string(dir.join("config.json.bad")).unwrap(),
            "VIEJO"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("config.json.bad.1")).unwrap(),
            original
        );
        assert!(
            !dir.join("config.json").exists(),
            "el corrupto no queda en su lugar"
        );
    }

    #[test]
    fn config_no_json_tambien_archiva_con_nombre_unico() {
        let dir = temp_dir("nojson");
        let original = "{ esto no es json valido";
        std::fs::write(dir.join("config.json"), original).unwrap();
        std::fs::write(dir.join("config.json.bad"), "VIEJO").unwrap();

        let cfg = load_config_at(&dir);
        assert_eq!(cfg.schema_version, crate::model::CURRENT_SCHEMA_VERSION);
        assert!(cfg.backup.is_none());
        assert_eq!(
            std::fs::read_to_string(dir.join("config.json.bad")).unwrap(),
            "VIEJO"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("config.json.bad.1")).unwrap(),
            original
        );
        assert!(!dir.join("config.json").exists());
    }

    #[test]
    fn sin_config_arranca_default_y_no_crea_archivo() {
        let dir = temp_dir("vacio");
        let cfg = load_config_at(&dir);
        assert!(cfg.backup.is_none());
        assert!(cfg.assign.is_empty());
        assert!(
            !dir.join("config.json").exists(),
            "cargar no debe escribir la config"
        );
    }

    #[test]
    fn schema_version_default_es_1_y_migra_al_cargar() {
        // Un JSON viejo (sin el campo) deserializa como esquema 1...
        let directo: Config = serde_json::from_str(r#"{"assign": {}}"#).unwrap();
        assert_eq!(directo.schema_version, 1);
        // ...y al cargarlo se migra al actual sin tocar los datos.
        let migrada = parse_config_lenient(
            r#"{"schema_version": 1, "assign": {"Arrow": "wow-arrow-gauntlet"}}"#,
        );
        assert_eq!(migrada.schema_version, crate::model::CURRENT_SCHEMA_VERSION);
        assert_eq!(
            migrada.assign.get("Arrow").map(String::as_str),
            Some("wow-arrow-gauntlet")
        );
        // Una config de una versión futura no se degrada al leerla.
        let futura = parse_config_lenient(r#"{"schema_version": 99, "assign": {}}"#);
        assert_eq!(futura.schema_version, 99);
    }

    #[test]
    fn guardado_es_durable_y_no_deja_tmp() {
        let dir = temp_dir("guardado");
        save_config_at(&dir, &config_con_backup(), SaveMode::Exact).unwrap();
        let raw = std::fs::read_to_string(dir.join("config.json")).unwrap();
        let en_disco: Config = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            en_disco.schema_version,
            crate::model::CURRENT_SCHEMA_VERSION
        );
        assert_eq!(
            en_disco.backup.expect("backup persistido").default_name,
            "Windows Default"
        );
        let sobrantes: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(sobrantes.is_empty(), "quedaron temporales: {:?}", sobrantes);
    }

    #[test]
    fn clearing_borra_el_backup_y_el_merge_no_lo_resucita() {
        let dir = temp_dir("backup");
        // Un guardado normal con backup lo persiste.
        save_config_at(&dir, &config_con_backup(), SaveMode::MergeBackup).unwrap();
        // Una instancia desincronizada (sin backup en memoria) no lo borra.
        save_config_at(&dir, &Config::default(), SaveMode::MergeBackup).unwrap();
        assert!(
            load_config_at(&dir).backup.is_some(),
            "el merge no debe borrar el backup del disco"
        );
        // Restaurar es el único modo que puede borrarlo...
        save_config_at(&dir, &Config::default(), SaveMode::Exact).unwrap();
        assert!(load_config_at(&dir).backup.is_none());
        // ...y un guardado normal posterior no lo resucita (BE-22).
        save_config_at(&dir, &Config::default(), SaveMode::MergeBackup).unwrap();
        assert!(
            load_config_at(&dir).backup.is_none(),
            "un backup consumido no puede resucitar"
        );
    }

    #[test]
    fn quitar_entrada_custom_borra_solo_sus_frames() {
        let dir = temp_dir("frames");
        for n in ["a.png", "b.png", "c.png"] {
            std::fs::write(dir.join(n), b"png").unwrap();
        }
        let entrada = entry_de_prueba(
            "custom-1",
            &["user/a.png", "user/b.png", "user/inexistente.png"],
        );
        let otra = entry_de_prueba("custom-2", &["user/b.png"]);

        let avisos = remove_custom_entry_frames_in(&dir, &entrada, std::slice::from_ref(&otra));
        assert!(avisos.is_empty(), "avisos: {:?}", avisos);
        assert!(!dir.join("a.png").exists(), "el frame propio se borra");
        assert!(
            dir.join("b.png").exists(),
            "el frame compartido se conserva"
        );
        assert!(dir.join("c.png").exists(), "un PNG ajeno no se toca");

        // Con la lista completa también funciona: se ignora la entrada por id.
        std::fs::write(dir.join("d.png"), b"png").unwrap();
        let mut con_d = entrada.clone();
        con_d.frames.push("user/d.png".to_string());
        let completa = [entrada.clone(), otra.clone()];
        let avisos = remove_custom_entry_frames_in(&dir, &con_d, &completa);
        assert!(avisos.is_empty(), "avisos: {:?}", avisos);
        assert!(
            !dir.join("d.png").exists(),
            "el frame propio se borra con la lista completa"
        );

        // Directorio inexistente: best-effort, no falla ni avisa.
        let avisos = remove_custom_entry_frames_in(&dir.join("no_existe"), &entrada, &[]);
        assert!(avisos.is_empty());

        // Rutas que intentan salir de user_frames se ignoran.
        assert!(frame_path_in(&dir, "user/../config.json").is_none());
        assert!(frame_path_in(&dir, "user/sub/x.png").is_none());
        assert!(frame_path_in(&dir, "frames/a.png").is_none());
        assert_eq!(frame_path_in(&dir, "user/a.png"), Some(dir.join("a.png")));
    }

    // ------------------------------------------------------------------
    // P2-2: politica de rutas de frames, tope de JSON y limites del PNG.
    // ------------------------------------------------------------------

    #[test]
    fn split_frame_rel_solo_acepta_rutas_relativas_de_los_dos_prefijos() {
        for ok in ["frames/a.png", "user/x-0.png", "frames/a_b-c.1.png"] {
            assert!(split_frame_rel(ok).is_some(), "deberia aceptar {}", ok);
        }
        for bad in [
            "",
            "frames/",
            "user/",
            "frames/../x.png",
            "user/..",
            "user/.",
            "frames/a/b.png",
            r"frames\a.png",
            r"C:\Windows\x.png",
            "/etc/passwd",
            r"\\server\share\x.png",
            "user/a:stream.png",
            "otro/a.png",
        ] {
            assert!(split_frame_rel(bad).is_none(), "deberia rechazar {:?}", bad);
        }
        // Un caracter de control tampoco es un nombre de archivo valido.
        let con_control = format!("frames/a{}b.png", char::from(10u8));
        assert!(split_frame_rel(&con_control).is_none());
    }

    #[test]
    fn load_frame_rechaza_absolutas_unc_y_punto_punto() {
        let dir = temp_dir("rutas");
        for bad in [
            r"..\..\Windows\win.ini",
            r"C:\Windows\win.ini",
            r"\\server\share\c.png",
            "/etc/passwd",
            "frames/../config.json",
            "user/../../config.json",
            "frames/sub/x.png",
            "otro/x.png",
            "",
        ] {
            let err = load_frame(&dir, bad).expect_err("deberia rechazar");
            assert!(
                err.contains("rechazado"),
                "mensaje raro para {:?}: {}",
                bad,
                err
            );
        }
    }

    #[test]
    fn load_frame_decodifica_un_png_valido_del_disco() {
        let dir = temp_dir("pngok");
        let p = dir.join("frames").join("f.png");
        let f = Frame {
            w: 2,
            h: 3,
            px: vec![7u8; 2 * 3 * 4],
        };
        write_png_frame(&f, &p).unwrap();
        let back = load_frame(&dir, "frames/f.png").unwrap();
        assert_eq!((back.w, back.h), (2, 3));
        assert!(back.px.iter().all(|b| *b == 7), "pixeles distintos");
    }

    #[test]
    fn load_frame_cae_al_frame_embebido_si_falta_en_disco() {
        let lib = load_library().expect("library.json embebida");
        let rel = lib.entries[0].frames[0].clone();
        let dir = temp_dir("embebido");
        let f = load_frame(&dir, &rel).expect("frame embebido");
        assert_eq!((f.w, f.h), (32, 32), "frame embebido {}", rel);
    }

    #[test]
    fn frame_png_de_5000x5000_se_rechaza_por_la_cabecera() {
        let dir = temp_dir("pnggrande");
        std::fs::create_dir_all(dir.join("frames")).unwrap();
        let png = png_con_dimensiones(5000, 5000);
        std::fs::write(dir.join("frames").join("grande.png"), &png).unwrap();
        let err = load_frame(&dir, "frames/grande.png").expect_err("debe rechazarse");
        assert!(err.contains("demasiado grande"), "mensaje: {}", err);
    }

    #[test]
    fn library_json_enorme_usa_la_embebida() {
        let dir = temp_dir("libgrande");
        let p = dir.join("library.json");
        std::fs::write(&p, "x".repeat(MAX_JSON_BYTES as usize + 1)).unwrap();
        let (lib, note) = load_library_at(&p);
        let note = note.expect("aviso por tamano");
        assert!(
            note.contains("MiB") && note.contains("embebida"),
            "aviso: {}",
            note
        );
        assert_eq!(lib.roles.len(), 17);
        assert_eq!(std::fs::metadata(&p).unwrap().len(), MAX_JSON_BYTES + 1);
    }

    #[test]
    fn config_json_enorme_se_archiva_como_bad() {
        let dir = temp_dir("cfggrande");
        let p = dir.join("config.json");
        let enorme = "x".repeat(MAX_JSON_BYTES as usize + 1);
        std::fs::write(&p, &enorme).unwrap();
        let cfg = load_config_at(&dir);
        assert!(cfg.backup.is_none() && cfg.assign.is_empty());
        assert!(!p.exists(), "el config enorme no queda en su lugar");
        assert_eq!(
            std::fs::read_to_string(dir.join("config.json.bad")).unwrap(),
            enorme
        );
    }

    #[test]
    fn save_merge_ignora_un_config_de_disco_enorme() {
        let dir = temp_dir("cfggrandemerge");
        let p = dir.join("config.json");
        std::fs::write(&p, "x".repeat(MAX_JSON_BYTES as usize + 1)).unwrap();
        save_config_at(&dir, &Config::default(), SaveMode::MergeBackup).unwrap();
        assert!(
            load_config_at(&dir).backup.is_none(),
            "no debe rescatar un backup de un archivo enorme"
        );
        assert!(std::fs::metadata(&p).unwrap().len() < MAX_JSON_BYTES);
    }

    #[test]
    fn sanitize_custom_entry_descarta_frames_inseguros() {
        let dir = temp_dir("sanitize");
        let cfg = Config {
            custom_entries: vec![
                entry_de_prueba(
                    "custom-1",
                    &[
                        r"C:\Windows\win.ini",
                        r"\\server\share\c.png",
                        "user/../config.json",
                        "frames/ok.png",
                    ],
                ),
                entry_de_prueba("custom-2", &["user/../../x.png"]),
                entry_de_prueba("custom-3", &["frames/a.png", "frames/b.png"]),
            ],
            ..Config::default()
        };
        std::fs::write(
            dir.join("config.json"),
            serde_json::to_string(&cfg).unwrap(),
        )
        .unwrap();

        let cfg = load_config_at(&dir);
        assert_eq!(
            cfg.custom_entries.len(),
            2,
            "la entrada sin frames seguros se descarta"
        );
        assert_eq!(cfg.custom_entries[0].id, "custom-1");
        assert_eq!(
            cfg.custom_entries[0].frames,
            vec!["frames/ok.png".to_string()]
        );
        assert_eq!(cfg.custom_entries[0].nframes, 1);
        assert!(!cfg.custom_entries[0].animated);
        assert_eq!(cfg.custom_entries[1].frames.len(), 2);
    }

    #[test]
    fn sanitize_custom_entry_recorta_la_cantidad_de_frames() {
        let dir = temp_dir("muchos");
        let mut e = entry_de_prueba("custom-muchos", &[]);
        e.frames = (0..MAX_ENTRY_FRAMES + 10)
            .map(|i| format!("user/f{}-{}.png", "x", i))
            .collect();
        let cfg = Config {
            custom_entries: vec![e],
            ..Config::default()
        };
        std::fs::write(
            dir.join("config.json"),
            serde_json::to_string(&cfg).unwrap(),
        )
        .unwrap();

        let cfg = load_config_at(&dir);
        assert_eq!(cfg.custom_entries.len(), 1);
        assert_eq!(cfg.custom_entries[0].frames.len(), MAX_ENTRY_FRAMES);
        assert_eq!(cfg.custom_entries[0].nframes, MAX_ENTRY_FRAMES);
    }

    #[test]
    fn write_png_frame_es_atomico_y_no_deja_tmp() {
        let dir = temp_dir("pngtmp");
        let p = dir.join("frames").join("f.png");
        write_png_frame(
            &Frame {
                w: 2,
                h: 2,
                px: vec![0u8; 16],
            },
            &p,
        )
        .unwrap();
        write_png_frame(
            &Frame {
                w: 4,
                h: 1,
                px: vec![9u8; 16],
            },
            &p,
        )
        .unwrap();
        let back = load_frame(&dir, "frames/f.png").unwrap();
        assert_eq!(
            (back.w, back.h),
            (4, 1),
            "debe quedar el ultimo PNG completo"
        );
        let sobrantes: Vec<String> = std::fs::read_dir(dir.join("frames"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(sobrantes.is_empty(), "quedaron temporales: {:?}", sobrantes);
    }

    /// PNG 1x1 valido codificado con el mismo crate, con el IHDR parcheado a las
    /// dimensiones pedidas y el CRC recalculado: permite meter un PNG que el
    /// decodificador rechaza por cabecera sin generar 5000x5000 de verdad.
    fn png_con_dimensiones(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("codificar png");
        // Firma (8) + longitud IHDR (4) + tipo (4) + datos (13) + CRC (4).
        png[16..20].copy_from_slice(&w.to_be_bytes());
        png[20..24].copy_from_slice(&h.to_be_bytes());
        let crc = crc32(&png[12..29]);
        png[29..33].copy_from_slice(&crc.to_be_bytes());
        png
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for b in data {
            crc ^= *b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
}
