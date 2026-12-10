// WoW Cursors - app de escritorio (Rust + egui)
// Elegí un cursor para cada rol de Windows, mirá cómo se ve y aplicalo con un clic.

mod assets;
mod curwriter;
mod model;
mod shot;
mod theme;
mod ui;
mod winsys;

use eframe::egui;
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use model::{Config, Entry, Frame, Library, PresetDef, Status};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::io::Write as _;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const REPO: &str = "jjmilano/wow-cursors";

/// Límites del import de .cur/.ani: un archivo enorme o con cientos de frames
/// podía dejar la app sin memoria y llenar la carpeta de usuario de basura.
const MAX_IMPORT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_IMPORT_FRAMES: usize = 240;
const MAX_IMPORT_PIXELS: usize = 4_000_000;
/// Un backup con más de estos días se considera viejo y se avisa al arrancar.
/// NO se recaptura: el backup es el punto de restauración original del usuario
/// y pisarlo lo dejaba sin forma de volver a sus cursores (BE-04).
const BACKUP_MAX_AGE_DAYS: i64 = 30;

// ---------------------------------------------------------------------------
// Copy del import (V14-SPEC §5): siempre el nombre del archivo, nunca la ruta,
// y "cuadros" (no "frames"). Helpers puros para poder testearlos sin UI.
// ---------------------------------------------------------------------------

/// Lado máximo de un cuadro importado (el copy dice 256×256).
const MAX_IMPORT_DIMENSION: u32 = 256;

/// Extensión .cur/.ani, sin distinguir mayúsculas.
fn import_extension_allowed(path: &Path) -> bool {
    matches!(import_extension(path).as_str(), "cur" | "ani")
}

/// Extensión en minúsculas y sin punto (vacía si el archivo no tiene).
fn import_extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Nombre visible: file_name, nunca path.display() (0 rutas en la UI, §7).
fn import_file_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "el archivo".to_string())
}

/// {x} MB del copy: redondeado para arriba a un decimal. El archivo superó el
/// máximo, así que nunca miente con "8.0 MB; el máximo es 8 MB".
fn import_mb_arriba(bytes: u64) -> f64 {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    (mb * 10.0).ceil() / 10.0
}

fn import_msg_too_big(nombre: &str, bytes: u64) -> String {
    format!(
        "No se importó: {nombre} pesa {:.1} MB; el máximo es {} MB.",
        import_mb_arriba(bytes),
        MAX_IMPORT_BYTES / (1024 * 1024)
    )
}

fn import_msg_invalid_cursor(nombre: &str) -> String {
    format!("No se importó: {nombre} no es un cursor válido (.cur o .ani).")
}

/// ext viene normalizada (sin punto). Sin extensión el copy se adapta para no
/// escribir "Ese archivo es .".
fn import_msg_wrong_extension(ext: &str) -> String {
    if ext.is_empty() {
        "Ese archivo no tiene extensión. Solo puedo importar cursores .cur o .ani.".to_string()
    } else {
        format!("Ese archivo es .{ext}. Solo puedo importar cursores .cur o .ani.")
    }
}

fn import_msg_unreadable(nombre: &str) -> String {
    format!("No se importó: {nombre} no se pudo leer. Probá de nuevo.")
}

fn import_msg_too_many_frames(nombre: &str, n: usize) -> String {
    format!("No se importó: {nombre} tiene {n} cuadros; el máximo es {MAX_IMPORT_FRAMES}.")
}

fn import_msg_bad_dimensions(nombre: &str, w: u32, h: u32) -> String {
    format!(
        "No se importó: {nombre} tiene un cuadro de {w}×{h}; el máximo es {MAX_IMPORT_DIMENSION}×{MAX_IMPORT_DIMENSION}."
    )
}

fn import_msg_too_many_pixels(nombre: &str) -> String {
    format!("No se importó: {nombre} suma demasiados píxeles. Probá con uno más chico.")
}

fn import_msg_save_failed(nombre: &str) -> String {
    format!(
        "No se importó: {nombre} no se pudo guardar. Revisá el espacio libre en disco y probá de nuevo."
    )
}

/// P2-1: un .ani válido puede declarar hasta 1024 pasos (`seq `) y
/// `parse_cursor` clona un Frame por paso, así que un archivo de pocos KB puede
/// pedir cientos de MiB antes de que el límite de frames post-parse lo vea. El
/// validador devuelve el `AniInfo`; si pasa de `MAX_IMPORT_FRAMES` lo cortamos
/// con el mismo copy de "cuántos cuadros" (sin {e}, §5).
fn ani_supera_limites(info: &curwriter::AniInfo) -> Option<usize> {
    if info.frames > MAX_IMPORT_FRAMES {
        return Some(info.frames);
    }
    if info.steps > MAX_IMPORT_FRAMES {
        return Some(info.steps);
    }
    None
}

/// "1 cuadro" / "N cuadros": el §5 escribe el plural del ejemplo (6 cuadros).
fn import_cuadros(n: usize) -> String {
    if n == 1 {
        "1 cuadro".to_string()
    } else {
        format!("{n} cuadros")
    }
}

fn import_msg_ok(nombre: &str, n: usize) -> String {
    format!(
        "Importado: {nombre} ({}). Ya aparece en la lista: elegí el rol y aplicalo.",
        import_cuadros(n)
    )
}

/// Overlay de arrastre (§5).
fn import_msg_drop_hover(nombre: &str) -> String {
    format!("Soltá para importar {nombre}")
}

/// BE-09: el error descriptivo del validador elige cuál de los copy del §5
/// corresponde; el detalle técnico de CurError::Display no va a la UI principal.
fn import_validacion_copia(nombre: &str, err: &curwriter::CurError) -> String {
    match err {
        curwriter::CurError::TooManyFrames { count, .. } => {
            import_msg_too_many_frames(nombre, *count)
        }
        curwriter::CurError::BadDimensions { width, height, .. } => {
            import_msg_bad_dimensions(nombre, (*width).max(0) as u32, (*height).max(0) as u32)
        }
        curwriter::CurError::DimensionMismatch { dib, .. } => {
            import_msg_bad_dimensions(nombre, dib.0, dib.1)
        }
        _ => import_msg_invalid_cursor(nombre),
    }
}

/// Nombre del rol en español para el copy (label_es con fallback al inglés).
fn role_nombre(role: &model::RoleDef) -> String {
    role.label_es.clone().unwrap_or_else(|| role.label.clone())
}

/// Copy §5 de "Restablecer rol": el rol vuelve al cursor del pack y, si queda
/// pendiente de aplicar, invita a Apretar Aplicar.
fn reset_role_pending_msg(role_label: &str) -> String {
    format!("{role_label} volvió al cursor del pack. Apretá Aplicar.")
}

/// Mismo copy §5 cuando además falló el guardado de la config.
fn reset_role_save_error_msg(role_label: &str, err: &str) -> String {
    format!("{role_label} volvió al cursor del pack, pero no pude guardar la config: {err}")
}

/// Mensaje de apply cuando un cursor generado no valida (BE-09): el apply no
/// escribió nada, así que Windows sigue con los cursores anteriores.
fn apply_invalid_cursor_msg(
    role_label: &str,
    file_name: &str,
    err: &curwriter::CurError,
) -> String {
    format!("No apliqué nada: el cursor de {role_label} no es válido ({file_name}): {err}.")
}

/// Copy §5 de Restaurar cuando al backup le faltan archivos: la UI no nombra
/// flags de CLI (eso es `--restore --force` para scripts) ni lista rutas.
fn restore_incomplete_msg(missing: usize) -> String {
    if missing == 1 {
        "No restauré nada: al backup le falta 1 archivo. Windows sigue como estaba.".to_string()
    } else {
        format!(
            "No restauré nada: al backup le faltan {missing} archivos. Windows sigue como estaba."
        )
    }
}

/// En modo QA (--screenshot) el diálogo nativo no se abre: no hay usuario y
/// rompería la captura determinista.
fn import_dialog_allowed(offscreen: bool) -> bool {
    !offscreen
}

/// Rol + entrada + frames cargados, para aplicar o exportar.
type LoadedCursors = Vec<(model::RoleDef, Entry, Vec<Frame>)>;

struct Tex {
    frames: Vec<TextureHandle>,
}

pub struct App {
    lib: Library,
    cfg: Config,
    sel_role: usize,
    search: String,
    tex: HashMap<String, Option<Tex>>,
    status: String,
    status_kind: Status,
    show_help: bool,
    /// Estado del registro vivo: que cursor se reconoce por rol y que roles tienen archivo.
    installed: Installed,
    /// Avisos estructurales de la librería (ids repetidos, refs rotas, hotspots).
    warnings: Vec<String>,
    /// Algún cursor animado se dibujó este frame (para pedir repaint solo entonces).
    saw_anim: bool,
    update_rx: Option<Receiver<Result<String, String>>>,
    /// Confirmación pendiente de "Restaurar Windows" sin backup.
    confirm_restore: bool,
    /// Contexto para pedir repaint desde hilos (chequeo de updates).
    ctx: Option<egui::Context>,
    /// Pestana activa del selector.
    filter: ui::Filter,
    /// Zoom del preview (2..8).
    zoom: u8,
    /// Mostrar la cruz del hotspot sobre el preview.
    show_hotspot: bool,
    /// Frame fijado con la tira de cuadros (None = animacion en vivo).
    scrub: Option<usize>,
    /// Version nueva detectada por el chequeo de updates.
    update_available: Option<String>,
    /// Primera vez que se abre la app (no hay config guardada).
    first_run: bool,
    /// Momento en que toca el chequeo automático de actualizaciones (diferido 3 s
    /// para no frenar el primer frame).
    auto_check_at: Option<Instant>,
    /// El chequeo en curso lo pidió el arranque: no pisa el status del usuario.
    update_is_auto: bool,
    /// Ventana fuera de pantalla (modo QA --screenshot): ahí el diálogo nativo
    /// de import no se abre (no hay usuario y rompería la captura).
    offscreen: bool,
    /// Resultado del último import pendiente de anunciar en la live region propia
    /// (texto, es_error). Se consume en el frame siguiente.
    import_announce: Option<(String, bool)>,
}

fn frame_index(ctx: &egui::Context, n: usize, delay: u32) -> usize {
    if n <= 1 {
        return 0;
    }
    let t = ctx.input(|i| i.time);
    let ms = (t * 1000.0) as u64;
    ((ms / delay.max(16) as u64) % n as u64) as usize
}

/// Resultado de comparar el registro vivo con la libreria.
#[derive(Default)]
struct Installed {
    /// Rol -> id de cursor instalado cuyo archivo coincide con lo que genera la app
    /// (vacio = no se reconocio ninguno).
    by_role: BTreeMap<String, String>,
    /// Roles cuyo registro apunta a un archivo que existe (aunque sea viejo).
    present: BTreeSet<String>,
}

/// Compara el registro vivo con la libreria. Un rol cuenta como instalado solo si el
/// archivo del registro existe Y su contenido es igual al que generaria la app ahora:
/// asi un archivo de otra version (o de otro pack con el mismo nombre) no da falso "activo".
fn compute_installed(lib: &Library, cfg: &Config) -> Result<Installed, String> {
    let cur = winsys::read_current()?;
    let mut out = Installed::default();
    for role in &lib.roles {
        let path = cur.values.get(&role.id).cloned().unwrap_or_default();
        let p = Path::new(&path);
        let base = p
            .file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if base.is_empty() || !p.exists() {
            continue;
        }
        out.present.insert(role.id.clone());
        let Ok(have) = std::fs::read(p) else { continue };
        // Candidatos: los nombres que escribiria la app. Compatibilidad: los esquemas
        // viejos usaban "wow-<rol>.<ext>" sin id de cursor; ahi probamos el asignado.
        let mut eids: Vec<&str> = lib
            .entries
            .iter()
            .filter(|e| assets::cursor_filename(&role.id, e) == base)
            .map(|e| e.id.as_str())
            .collect();
        if eids.is_empty() {
            if let Some(a) = cfg.assign.get(&role.id) {
                eids.push(a.as_str());
            }
        }
        for eid in eids {
            if let Some(want) = assets::find(lib, eid).and_then(|e| entry_bytes(e, &role.id)) {
                if have == want {
                    out.by_role.insert(role.id.clone(), eid.to_string());
                    break;
                }
            }
        }
    }
    Ok(out)
}

/// Bytes del .cur/.ani que generaria la app para esa entrada (no escribe nada).
fn entry_bytes(entry: &Entry, role_id: &str) -> Option<Vec<u8>> {
    let root = assets::asset_root();
    let mut frames: Vec<Frame> = Vec::with_capacity(entry.frames.len());
    for rel in &entry.frames {
        frames.push(assets::load_frame(&root, rel).ok()?);
    }
    if frames.is_empty() {
        return None;
    }
    Some(App::build_file(entry, &frames, role_id).0)
}

// Convierte "v1.2.0", "1.2.0-beta" o "v2" en sus numeros iniciales.
fn parse_version(s: &str) -> Option<Vec<u32>> {
    let s = s.trim();
    let s = s
        .strip_prefix('v')
        .or_else(|| s.strip_prefix('V'))
        .unwrap_or(s);
    let core = s
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()
        .unwrap_or("");
    let mut parts = Vec::new();
    for part in core.split('.') {
        if part.is_empty() {
            continue;
        }
        parts.push(part.parse::<u32>().ok()?);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

// latest es mas nueva que current? Compara numeros (1.10 > 1.9), no texto.
// Si alguna no se puede parsear, cae a "distinta = nueva" (mejor avisar de mas que de menos).
fn version_is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => {
            let n = a.len().max(b.len());
            for i in 0..n {
                let x = *a.get(i).unwrap_or(&0);
                let y = *b.get(i).unwrap_or(&0);
                if x != y {
                    return x > y;
                }
            }
            false
        }
        _ => latest != current,
    }
}

/// Errores de integridad de la libreria: sin esto, una library.json vacia o con
/// ids que Windows no conoce hacia que do_apply borrara los 17 cursores.
fn integrity_errors(lib: &Library) -> Vec<String> {
    let mut errs: Vec<String> = assets::validate(lib);
    if lib.roles.is_empty() {
        errs.push("la biblioteca no tiene ningún rol".to_string());
    }
    let order: HashSet<&str> = winsys::ORDER.iter().copied().collect();
    for role in &lib.roles {
        if !order.contains(role.id.as_str()) {
            errs.push(format!("rol desconocido para Windows: {}", role.id));
        }
    }
    let lib_roles: HashSet<&str> = lib.roles.iter().map(|r| r.id.as_str()).collect();
    for id in winsys::ORDER {
        if !lib_roles.contains(id) {
            errs.push(format!("falta el rol {} en la biblioteca", id));
        }
    }
    errs
}

/// Vuelve atras los archivos tocados por do_apply si algo falla a mitad de camino.
/// Devuelve los errores del rollback: solo si esta vacio se le puede decir al
/// usuario que sus cursores anteriores quedaron intactos.
fn rollback_files(originals: &[(PathBuf, Option<Vec<u8>>)]) -> Vec<String> {
    let mut errs = Vec::new();
    for (path, old) in originals {
        let res = match old {
            Some(bytes) => std::fs::write(path, bytes),
            None => std::fs::remove_file(path),
        };
        if let Err(e) = res {
            errs.push(format!("{}: {}", path.display(), e));
        }
    }
    errs
}

/// Escribe un archivo de forma atómica y durable: tmp único en el mismo
/// directorio, los bytes volcados a disco con `sync_all` y recién ahí el rename.
/// Un corte de luz a mitad de escritura deja el archivo viejo intacto, no uno a
/// medias; sin el `sync_all` el rename podía quedar apuntando a datos todavía en
/// caché (BE-02: config.json o un .cur de 0 bytes después de un corte).
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "cursor".to_string());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dir.join(format!("{}.{}-{}.tmp", name, std::process::id(), nanos));
    let escribi = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = escribi {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude escribir {}: {}", tmp.display(), e));
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude reemplazar {}: {}", path.display(), e));
    }
    Ok(())
}

/// (rol, ruta ya expandida) de los valores del backup que no existen o están
/// vacíos. Sólo mira los valores por rol: `default_name` es el NOMBRE del esquema
/// del registro (p. ej. "Windows Default"), no una ruta, y validarlo como archivo
/// hacía fallar SIEMPRE el Restaurar (BE-01, funcionalidad muerta).
fn backup_missing_roles(b: &model::Backup) -> Vec<(String, String)> {
    let mut missing = Vec::new();
    for (role, p) in &b.values {
        // BE-24: si el backup guarda la copia cruda (ruta que no es UTF-16 válida),
        // el archivo se comprueba con el path exacto. El texto de `values` tiene
        // U+FFFD y siempre daría "falta", bloqueando el Restaurar de un backup
        // perfectamente válido.
        let path: PathBuf = match b.values_raw.get(role) {
            Some(units) => PathBuf::from(OsString::from_wide(units)),
            None => {
                let p = p.trim();
                if p.is_empty() {
                    continue;
                }
                PathBuf::from(winsys::expand_env_vars(p))
            }
        };
        let ok = path.exists()
            && std::fs::metadata(&path)
                .map(|m| m.len() > 0)
                .unwrap_or(false);
        if !ok {
            missing.push((role.clone(), p.clone()));
        }
    }
    missing
}

/// Rutas del backup que no existen (o están vacías). `default_name` no se valida:
/// no es una ruta. Lista vacía = el backup se puede restaurar completo.
fn backup_missing_files(b: &model::Backup) -> Vec<String> {
    backup_missing_roles(b)
        .into_iter()
        .map(|(_, path)| path)
        .collect()
}

/// Qué haría un "Restaurar Windows", decidido sin tocar el registro ni el disco.
/// Lo comparten `--restore --dry-run`, el restore real y los tests unitarios.
#[derive(Debug, PartialEq, Eq)]
enum RestorePlan {
    /// No hay backup: vuelve a los punteros por defecto de Windows.
    Default,
    /// Backup completo: restaura los 17 roles.
    Completo,
    /// Backup incompleto con `--force`: restaura sólo estos roles y deja el
    /// resto como está en el registro.
    Parcial(Vec<String>),
    /// Backup incompleto sin `--force`: no se puede restaurar nada.
    Incompleto(Vec<String>),
}

fn restore_plan(backup: Option<&model::Backup>, force: bool) -> RestorePlan {
    let Some(b) = backup else {
        return RestorePlan::Default;
    };
    if backup_missing_files(b).is_empty() {
        RestorePlan::Completo
    } else if force {
        // Sólo los roles con archivo; el resto queda como está en el registro.
        RestorePlan::Parcial(
            backup_missing_roles(b)
                .into_iter()
                .map(|(role, _)| role)
                .collect(),
        )
    } else {
        RestorePlan::Incompleto(backup_missing_files(b))
    }
}

/// Backup efectivo para una restauración parcial (`--restore --force`): los roles
/// cuyo archivo ya no existe conservan el valor que tiene el registro AHORA, así
/// quedan sin tocar; el resto se restaura del backup. `default_name` se restaura
/// tal cual porque no es un archivo. `winsys::restore_backup_tx` escribe los 17
/// roles siempre, así que el valor actual es la única forma de no pisarlos.
fn backup_para_restauracion_parcial(
    b: &model::Backup,
    valores_actuales: &BTreeMap<String, String>,
    crudos_actuales: &BTreeMap<String, Vec<u16>>,
) -> model::Backup {
    let mut values = b.values.clone();
    let mut values_raw = b.values_raw.clone();
    for (role, _) in backup_missing_roles(b) {
        match valores_actuales.get(&role) {
            Some(actual) => {
                values.insert(role.clone(), actual.clone());
                // BE-24: el valor que queda "sin tocar" se reescribe igual que
                // está hoy; si no es UTF-16 válido hay que conservar su copia
                // cruda o volveríamos a perder el caracter original.
                match crudos_actuales.get(&role) {
                    Some(units) => {
                        values_raw.insert(role, units.clone());
                    }
                    None => {
                        values_raw.remove(&role);
                    }
                }
            }
            None => {
                values.remove(&role);
                values_raw.remove(&role);
            }
        }
    }
    model::Backup {
        default_name: b.default_name.clone(),
        values,
        values_raw,
        default_name_raw: b.default_name_raw.clone(),
        captured_at: b.captured_at.clone(),
    }
}

/// ¿Hay que capturar el backup del esquema previo? Sólo si todavía no hay uno:
/// el backup es un punto de restauración histórico y que envejezca no lo
/// invalida (antes se recapturaba a los 30 días y pisaba el original, BE-04).
fn should_capture_backup(has_backup: bool, ours: bool) -> bool {
    !ours && !has_backup
}

/// Respuesta minima de la API de GitHub que nos importa.
#[derive(serde::Deserialize)]
struct LatestRelease {
    tag_name: String,
}

/// La ultima version publicada en GitHub. Parser estricto: si la respuesta no
/// tiene tag_name preferimos avisar que inventar una version.
fn parse_latest_tag(body: &str) -> Result<String, String> {
    let rel: LatestRelease =
        serde_json::from_str(body).map_err(|e| format!("respuesta inesperada de GitHub: {}", e))?;
    let tag = rel.tag_name.trim().to_string();
    if tag.is_empty() {
        Err("la última versión no tiene tag".to_string())
    } else {
        Ok(tag)
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        // Texturas 9-slice: si fallan, theme::panel cae al fallback procedural.
        ui::textures::install(&cc.egui_ctx);

        let mut app = App::build_app();
        app.ctx = Some(cc.egui_ctx.clone());
        if app.warnings.is_empty() {
            app.status = "Elegí un rol a la izquierda y un cursor de la derecha.".to_string();
        } else {
            app.status = format!(
                "Listo, con avisos en la biblioteca: {}",
                app.warnings.join("; ")
            );
            app.status_kind = Status::Err;
        }
        // Chequeo automático: diferido 3 s para no frenar el primer frame.
        if app.cfg.check_updates {
            app.auto_check_at = Some(Instant::now() + Duration::from_secs(3));
        }
        app
    }

    fn build_app() -> Self {
        let (mut lib, lib_note) = assets::load_library_checked();
        let mut cfg = assets::load_config();
        for e in cfg.custom_entries.clone() {
            if assets::find(&lib, &e.id).is_none() {
                lib.entries.push(e);
            }
        }
        for r in &lib.roles {
            let ok = cfg
                .assign
                .get(&r.id)
                .map(|id| assets::find(&lib, id).is_some())
                .unwrap_or(false);
            if !ok {
                cfg.assign.insert(r.id.clone(), r.default.clone());
            }
        }
        cfg.autostart = winsys::autostart_enabled();
        let mut warnings: Vec<String> = Vec::new();
        if let Some(n) = lib_note {
            warnings.push(n);
        }
        warnings.extend(assets::validate(&lib));
        // Esquema del registro + backup previo del usuario.
        let cur = winsys::read_current();
        let ours = match &cur {
            Ok(c) => winsys::is_ours(c),
            Err(e) => {
                // No disfrazar el error de "no hay nada instalado".
                warnings.push(format!("no pude leer el registro de cursores: {}", e));
                false
            }
        };
        // Hook QA: los tests de CLI corren en maquinas sin el esquema aplicado
        // (CI) y necesitan un estado determinista sin escribir en HKCU. Con
        // WOWC_QA_SCHEME_PROPIO la app se comporta como si su esquema ya
        // estuviera activo y no captura un backup de los cursores reales.
        let ours = ours || std::env::var_os("WOWC_QA_SCHEME_PROPIO").is_some();
        let stale = cfg
            .backup
            .as_ref()
            .is_some_and(|b| winsys::backup_is_stale(b, BACKUP_MAX_AGE_DAYS));
        if should_capture_backup(cfg.backup.is_some(), ours) {
            match winsys::backup_candidate() {
                Ok(Some(b)) => cfg.backup = Some(b),
                Ok(None) => {}
                Err(e) => warnings.push(format!(
                    "no pude guardar el backup de tus cursores actuales: {}",
                    e
                )),
            }
        } else if !ours && stale {
            // No se recaptura: el backup viejo sigue siendo el punto de
            // restauración original. Sólo avisamos.
            let cuando = cfg
                .backup
                .as_ref()
                .and_then(|b| b.captured_at.clone())
                .unwrap_or_default();
            warnings.push(format!(
                "tu backup de cursores es viejo ({}); lo conservo igual porque es tu punto de restauración original",
                cuando
            ));
        }
        let installed = match compute_installed(&lib, &cfg) {
            Ok(i) => i,
            Err(e) => {
                warnings.push(format!("no pude leer el registro de cursores: {}", e));
                Installed::default()
            }
        };
        App {
            lib,
            cfg,
            sel_role: 0,
            search: String::new(),
            tex: HashMap::new(),
            status: String::new(),
            status_kind: Status::Idle,
            show_help: false,
            confirm_restore: false,
            installed,
            warnings,
            saw_anim: false,
            update_rx: None,
            ctx: None,
            filter: ui::Filter::All,
            zoom: 6,
            show_hotspot: true,
            scrub: None,
            update_available: None,
            first_run: !assets::config_path().exists(),
            auto_check_at: None,
            update_is_auto: false,
            offscreen: shot::active(),
            import_announce: None,
        }
    }

    fn entry_of(&self, role: &str) -> Option<Entry> {
        let id = self.cfg.assign.get(role).cloned()?;
        assets::find(&self.lib, &id).cloned()
    }

    fn textures(&mut self, ctx: &egui::Context, id: &str) -> Option<&Tex> {
        if !self.tex.contains_key(id) {
            let root = assets::asset_root();
            let entry = assets::find(&self.lib, id).cloned();
            let built = entry.and_then(|e| {
                let mut frames = Vec::new();
                for rel in &e.frames {
                    if let Ok(f) = assets::load_frame(&root, rel) {
                        let img =
                            ColorImage::from_rgba_unmultiplied([f.w as usize, f.h as usize], &f.px);
                        let name = format!("{}-{}", e.id, frames.len());
                        frames.push(ctx.load_texture(name, img, TextureOptions::NEAREST));
                    }
                }
                if frames.is_empty() {
                    None
                } else {
                    Some(Tex { frames })
                }
            });
            self.tex.insert(id.to_string(), built);
        }
        self.tex.get(id).and_then(|o| o.as_ref())
    }

    fn build_file(entry: &Entry, frames: &[Frame], role_id: &str) -> (Vec<u8>, &'static str) {
        let max_w = frames[0].w.max(1) as i32;
        let max_h = frames[0].h.max(1) as i32;
        let hx = entry.hotspot[0].clamp(0, max_w - 1) as u16;
        let hy = entry.hotspot[1].clamp(0, max_h - 1) as u16;
        if frames.len() > 1 {
            let delays: Vec<u32> = if entry.delays.len() == frames.len() {
                entry.delays.iter().map(|d| (*d).max(10)).collect()
            } else {
                vec![entry.delay.max(16); frames.len()]
            };
            (
                curwriter::build_ani(frames, &delays, hx, hy, role_id),
                "ani",
            )
        } else {
            (curwriter::build_cur(&frames[0], hx, hy), "cur")
        }
    }

    fn refresh_installed(&mut self) {
        match compute_installed(&self.lib, &self.cfg) {
            Ok(i) => self.installed = i,
            Err(e) => {
                // No asumir "nada instalado" en silencio: si el registro no se
                // puede leer, el estado real es desconocido.
                self.installed = Installed::default();
                self.status = format!("No pude leer el registro de cursores de Windows: {}", e);
                self.status_kind = Status::Err;
            }
        }
    }

    /// Carga todos los frames de todos los roles, o devuelve la lista de errores.
    fn load_all(&self) -> Result<LoadedCursors, Vec<String>> {
        let problems = integrity_errors(&self.lib);
        if !problems.is_empty() {
            return Err(problems);
        }
        let root = assets::asset_root();
        let mut loaded = Vec::new();
        let mut errs: Vec<String> = Vec::new();
        for role in &self.lib.roles {
            let eid = self
                .cfg
                .assign
                .get(&role.id)
                .cloned()
                .unwrap_or_else(|| role.default.clone());
            let entry = match assets::find(&self.lib, &eid) {
                Some(e) => e.clone(),
                None => {
                    errs.push(format!("{}: falta '{}'", role.id, eid));
                    continue;
                }
            };
            let mut frames = Vec::new();
            for rel in &entry.frames {
                match assets::load_frame(&root, rel) {
                    Ok(fr) => frames.push(fr),
                    Err(e) => errs.push(e),
                }
            }
            if frames.is_empty() {
                errs.push(format!("{}: sin frames", eid));
                continue;
            }
            loaded.push((role.clone(), entry, frames));
        }
        if !errs.is_empty() || loaded.len() != self.lib.roles.len() {
            Err(errs)
        } else {
            Ok(loaded)
        }
    }

    fn do_apply(&mut self) {
        // Guard de integridad: con una libreria incompleta/rota no se toca ni un
        // archivo ni el registro (antes se podian borrar los 17 cursores).
        let problems = integrity_errors(&self.lib);
        if !problems.is_empty() {
            self.status = format!(
                "No se aplicó nada: la biblioteca no es válida. {}",
                problems.join("; ")
            );
            self.status_kind = Status::Err;
            return;
        }
        let dir = winsys::cursors_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.status =
                format!("No se aplicó nada: no pude crear la carpeta donde van los cursores. {e}");
            self.status_kind = Status::Err;
            return;
        }
        let loaded = match self.load_all() {
            Ok(l) => l,
            Err(errs) => {
                self.status = format!(
                    "No se aplicó nada ({} problemas): {}",
                    errs.len(),
                    errs.join("; ")
                );
                self.status_kind = Status::Err;
                return;
            }
        };
        // 1) Generar todo en memoria antes de tocar el disco.
        let planned: Vec<(String, String, Vec<u8>)> = loaded
            .iter()
            .map(|(role, entry, frames)| {
                let (data, _ext) = Self::build_file(entry, frames, &role.id);
                (
                    role.id.clone(),
                    assets::cursor_filename(&role.id, entry),
                    data,
                )
            })
            .collect();
        // 1b) Validar cada .cur/.ani generado ANTES de tocar el disco (BE-09): si
        //     un cursor propio guardado en library.json está roto, el apply tiene
        //     que fallar con un mensaje claro en vez de escribir bytes inválidos.
        for (role, name, data) in &planned {
            if let Err(e) = curwriter::validate_cursor_bytes(data) {
                let label = loaded
                    .iter()
                    .find(|(r, _, _)| &r.id == role)
                    .map(|(r, _, _)| role_nombre(r))
                    .unwrap_or_else(|| role.clone());
                self.status = apply_invalid_cursor_msg(&label, name, &e);
                self.status_kind = Status::Err;
                return;
            }
        }
        // BE-24: el path va como PathBuf (sin to_string_lossy) hasta winsys.
        let paths: Vec<(String, PathBuf)> = planned
            .iter()
            .map(|(role, name, _)| (role.clone(), dir.join(name)))
            .collect();
        // 2) Antes de tocar el disco: leer los bytes previos de todos los destinos.
        //    Si uno no se puede leer, abortamos sin haber escrito nada (rollback
        //    sin datos podria borrar un archivo que el usuario todavia usa).
        let mut originals: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        for (_, name, _) in &planned {
            let path = dir.join(name);
            if path.exists() {
                match std::fs::read(&path) {
                    Ok(old) => originals.push((path, Some(old))),
                    Err(e) => {
                        self.status =
                            format!("No se aplicó nada: no pude leer tu cursor actual. {e}");
                        self.status_kind = Status::Err;
                        return;
                    }
                }
            } else {
                originals.push((path, None));
            }
        }
        // 3) Escribir los nuevos (atomicos, sin borrar los viejos) y guardar los
        //    bytes anteriores para poder volver atras si algo falla.
        let mut errs: Vec<String> = Vec::new();
        for ((_, name, data), (path, _)) in planned.iter().zip(originals.iter()) {
            let path = if path.parent() == Some(dir.as_path()) {
                path.clone()
            } else {
                dir.join(name)
            };
            if let Err(e) = atomic_write(&path, data) {
                errs.push(e);
                break;
            }
        }
        if !errs.is_empty() {
            let rerrs = rollback_files(&originals);
            self.status = if rerrs.is_empty() {
                format!(
                    "No se aplicó nada: {}. No quedó nada a medias.",
                    errs.join("; ")
                )
            } else {
                format!(
                    "No se aplicó nada: {}. Además no pude recuperar {} archivos. {}",
                    errs.join("; "),
                    rerrs.len(),
                    rerrs.join("; ")
                )
            };
            self.status_kind = Status::Err;
            return;
        }
        // 4) Backup del esquema previo y config guardada ANTES de escribir el registro.
        if self.cfg.backup.is_none() {
            match winsys::backup_candidate() {
                Ok(b) => self.cfg.backup = b,
                Err(e) => {
                    let rerrs = rollback_files(&originals);
                    self.status = format!(
                        "No se aplicó nada: no pude guardar el backup de tus cursores. {e}{}",
                        if rerrs.is_empty() {
                            String::new()
                        } else {
                            format!(
                                " Además no pude recuperar {} archivos. {}",
                                rerrs.len(),
                                rerrs.join("; ")
                            )
                        }
                    );
                    self.status_kind = Status::Err;
                    return;
                }
            }
        }
        if let Err(e) = assets::try_save_config(&self.cfg) {
            let rerrs = rollback_files(&originals);
            self.status = format!(
                "No se aplicó nada: no pude guardar la configuración. {e}{}",
                if rerrs.is_empty() {
                    String::new()
                } else {
                    format!(
                        " Además no pude recuperar {} archivos. {}",
                        rerrs.len(),
                        rerrs.join("; ")
                    )
                }
            );
            self.status_kind = Status::Err;
            return;
        }
        // 5) Registro. La escritura es transaccional: si Windows no la acepta, el
        //    registro queda como estaba y volvemos atras nuestros archivos.
        if winsys::write_scheme_tx(&paths).is_err() {
            // Copy §5: un único prefijo de error y sin el error crudo de Windows
            // en el cuerpo (el detalle ya lo da el log si hace falta depurar).
            let rerrs = rollback_files(&originals);
            self.status = if rerrs.is_empty() {
                "No se aplicó nada: Windows rechazó el cambio en el registro. Tus cursores anteriores siguen intactos."
                    .to_string()
            } else {
                format!(
                    "No se aplicó nada: Windows rechazó el cambio en el registro y no pude recuperar {} archivos. Cerrá la app y probá de nuevo.",
                    rerrs.len()
                )
            };
            self.status_kind = Status::Err;
            return;
        }
        // 5) Recargar y recién ahora borrar los huérfanos.
        let ok = winsys::apply();
        self.cfg.last_applied = winsys::SCHEME_NAME.to_string();
        if let Err(e) = assets::try_save_config(&self.cfg) {
            errs.push(format!("no pude guardar la configuración: {}", e));
        }
        let keep: HashSet<String> = paths
            .iter()
            .filter_map(|(_, p)| p.file_name().map(|s| s.to_string_lossy().to_lowercase()))
            .collect();
        let (removed, cerrs) = winsys::cleanup_orphans(&dir, &keep);
        errs.extend(cerrs);
        self.refresh_installed();
        self.status = if ok {
            if removed > 0 {
                format!(
                    "Aplicado: {} cursores. Windows ya los está usando. Borré {} archivos que ya no se usaban.",
                    paths.len(),
                    removed
                )
            } else {
                format!(
                    "Aplicado: {} cursores. Windows ya los está usando.",
                    paths.len()
                )
            }
        } else {
            // §5: sin afirmar que Windows ya los usa; la recarga sí falló.
            format!(
                "Aplicado: {} cursores. Windows no recargó los cursores; cerrá y abrí una app para verlos.",
                paths.len()
            )
        };
        // BE-15: llegamos hasta acá con los archivos, la config y el registro ya
        // escritos, así que el apply se hizo. Que SPI_SETCURSORS devuelva false
        // o que haya avisos (huérfanos, guardado posterior) no puede reportarse
        // como fallo: --apply salía 1 aunque el trabajo estuviera hecho.
        self.status_kind = Status::Ok;
        if !errs.is_empty() {
            self.status = format!("{} | avisos: {}", self.status, errs.join("; "));
        }
    }

    /// "Restaurar Windows" desde la UI: SIEMPRE pide confirmación (antes, con
    /// backup, restauraba directo sin preguntar).
    fn request_restore(&mut self) {
        if self.cfg.backup.is_none() && !self.our_scheme_active() {
            self.status =
                "No hay nada que restaurar: la app no aplicó ningún esquema todavía.".to_string();
            self.status_kind = Status::Idle;
            return;
        }
        self.confirm_restore = true;
        self.status = if self.cfg.backup.is_some() {
            "Vas a volver a tu esquema anterior de Windows. Confirmá abajo.".to_string()
        } else {
            "Restaurar Windows sin backup deja los punteros por defecto: confirmá abajo."
                .to_string()
        };
        self.status_kind = Status::Idle;
    }

    fn our_scheme_active(&self) -> bool {
        if self.cfg.last_applied == winsys::SCHEME_NAME {
            return true;
        }
        winsys::read_current()
            .map(|c| c.default_name == winsys::SCHEME_NAME)
            .unwrap_or(false)
    }

    /// "Restaurar Windows" desde la UI: nunca restaura parcial (eso es el
    /// `--restore --force` del CLI, para scripts).
    fn do_restore_now(&mut self) {
        self.do_restore_inner(false, false);
    }

    /// Restaurar forzado desde el modal de la UI ("Restaurar lo que se pueda").
    fn do_restore_with(&mut self, force: bool) {
        self.do_restore_inner(force, false);
    }

    /// Restaurar desde el CLI: el copy puede nombrar `--restore --force` porque
    /// el usuario está en una consola.
    fn do_restore_cli(&mut self, force: bool) {
        self.do_restore_inner(force, true);
    }

    /// Núcleo de Restaurar. `force` sólo lo pasa el CLI: si el backup tiene roles
    /// cuyo archivo ya no existe, restaurar los que sí tienen archivo y dejar el
    /// resto como está, en vez de abortar todo.
    ///
    /// Orden: primero se valida (si el backup no sirve no se toca NADA, ni el
    /// autostart); después se apaga "Reaplicar al iniciar sesión" y recién ahí se
    /// escribe el registro. Si la restauración falla, se vuelve a prender.
    fn do_restore_inner(&mut self, force: bool, cli: bool) {
        let had_backup = self.cfg.backup.is_some();
        let plan = restore_plan(self.cfg.backup.as_ref(), force);
        // 1) Backup incompleto sin --force: abortar ANTES de apagar el autostart
        //    (antes se apagaba primero y el "No toqué nada" era mentira).
        if let RestorePlan::Incompleto(missing) = &plan {
            self.status = if cli {
                format!(
                    "El backup está incompleto: faltan {} archivo(s) ({}). No toqué nada. Usá --restore --force para volver sólo los roles que tienen archivo.",
                    missing.len(),
                    missing.join(", ")
                )
            } else {
                restore_incomplete_msg(missing.len())
            };
            self.status_kind = Status::Err;
            return;
        }
        // 2) Restauración parcial: armar el backup efectivo conservando el valor
        //    actual de los roles sin archivo.
        let parcial: Option<model::Backup> = match &plan {
            RestorePlan::Parcial(_) => {
                let Some(b) = self.cfg.backup.as_ref() else {
                    self.status = "No restauré nada: no hay backup.".to_string();
                    self.status_kind = Status::Err;
                    return;
                };
                match winsys::read_current_with_raw() {
                    Ok((cur, crudos)) => {
                        Some(backup_para_restauracion_parcial(b, &cur.values, &crudos))
                    }
                    Err(e) => {
                        self.status = format!(
                            "No restauré nada: no pude leer el registro de cursores actual. {e}"
                        );
                        self.status_kind = Status::Err;
                        return;
                    }
                }
            }
            _ => None,
        };
        // 3) Recién ahora apagar autostart: si quedara activo, al iniciar sesión
        //    se reaplicaría el esquema que estamos por borrar. Se consulta el
        //    registro además de la config cacheada por si quedó desincronizada.
        let autostart_estaba = self.cfg.autostart || winsys::autostart_enabled();
        if autostart_estaba {
            if let Err(e) = winsys::set_autostart(false) {
                self.status =
                    format!("No restauré nada: no pude apagar «Reaplicar al iniciar sesión». {e}");
                self.status_kind = Status::Err;
                return;
            }
            self.cfg.autostart = false;
        }
        // 4) Registro.
        let res = match &plan {
            RestorePlan::Completo => match self.cfg.backup.as_ref() {
                Some(b) => winsys::restore_backup_tx(b),
                None => winsys::clear_scheme_tx(),
            },
            RestorePlan::Parcial(_) => match &parcial {
                Some(b) => winsys::restore_backup_tx(b),
                None => winsys::clear_scheme_tx(),
            },
            RestorePlan::Default | RestorePlan::Incompleto(_) => winsys::clear_scheme_tx(),
        };
        match res {
            Ok(()) => {
                let ok = winsys::apply();
                self.cfg.last_applied.clear();
                self.refresh_installed();
                let roles_sin_tocar = match &plan {
                    RestorePlan::Parcial(roles) => Some(roles.clone()),
                    _ => None,
                };
                // La restauración completa consume el backup (se borra del
                // disco). La parcial lo conserva: los roles que no se tocaron
                // siguen necesitando el backup si el archivo reaparece.
                let guardado = if roles_sin_tocar.is_some() {
                    assets::try_save_config(&self.cfg)
                } else {
                    self.cfg.backup = None;
                    assets::try_save_config_clearing_backup(&self.cfg)
                };
                if let Err(e) = guardado {
                    self.status = format!("Restaurado, pero no pude guardar la configuración. {e}");
                    self.status_kind = Status::Err;
                    return;
                }
                if let Some(roles) = roles_sin_tocar {
                    let total = self
                        .cfg
                        .backup
                        .as_ref()
                        .map(|b| b.values.len())
                        .unwrap_or(0);
                    let mut msg = format!(
                        "Restaurado en el registro: {} roles volvieron a tu esquema anterior; {} quedaron sin tocar porque falta su archivo. El backup se conserva por si querés reintentar.",
                        total.saturating_sub(roles.len()),
                        roles.len()
                    );
                    if !ok {
                        msg.push_str(
                            " Windows no recargó los cursores; cerrá y abrí una app para verlos.",
                        );
                    }
                    self.status = msg;
                } else {
                    self.status = match (ok, had_backup) {
                        (true, true) => "Windows volvió a tus cursores anteriores.".to_string(),
                        (true, false) => "Windows volvió a los punteros por defecto.".to_string(),
                        (false, true) => {
                            "Restaurado en el registro, pero Windows no recargó los cursores. Cerrá y abrí una app para verlos."
                                .to_string()
                        }
                        (false, false) => {
                            "Restaurado, pero Windows no recargó los cursores. Cerrá y abrí una app para verlos."
                                .to_string()
                        }
                    };
                }
                // BE-15: el registro quedó escrito, así que el restore se hizo.
                // Que SPI_SETCURSORS devuelva false no puede reportarse como
                // fallo del comando.
                self.status_kind = Status::Ok;
            }
            Err(e) => {
                let mut msg = format!("No restauré nada: {e}.");
                if autostart_estaba {
                    match winsys::set_autostart(true) {
                        Ok(()) => {
                            self.cfg.autostart = true;
                            msg.push_str(" Volví a activar Reaplicar al iniciar sesión.");
                        }
                        Err(e2) => msg.push_str(&format!(
                            " Además no pude volver a activar Reaplicar al iniciar sesión. {e2}: activalo a mano."
                        )),
                    }
                }
                self.status = msg;
                self.status_kind = Status::Err;
                self.refresh_installed();
            }
        }
    }

    fn do_repair(&mut self) {
        let problems = integrity_errors(&self.lib);
        if !problems.is_empty() {
            self.status = format!(
                "No se reparó nada: la biblioteca no es válida. {}",
                problems.join("; ")
            );
            self.status_kind = Status::Err;
            return;
        }
        let dir = winsys::cursors_dir();
        let cur = match winsys::read_current() {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("No se reparó nada: no pude leer el registro. {e}");
                self.status_kind = Status::Err;
                return;
            }
        };
        let keep: HashSet<String> = cur
            .values
            .values()
            .filter(|v| !v.is_empty())
            .filter_map(|v| {
                Path::new(v)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
            })
            .collect();
        let (removed, errs) = winsys::cleanup_orphans(&dir, &keep);
        // P0 copy audit: la ayuda promete que Reparar reescribe lo que falta, así
        // que además de borrar huérfanos reescribimos los archivos que el registro
        // apunta y ya no existen (mismo contenido que un Aplicar, sin tocar el
        // registro). Si la biblioteca no carga o un cursor no valida, se informa y
        // no se escribe nada roto.
        let mut repaired = 0usize;
        let mut repair_errs: Vec<String> = Vec::new();
        let mut still_missing: Vec<String> = Vec::new();
        let loaded = self.load_all();
        for (role_id, path_str) in cur.values.iter() {
            if path_str.is_empty() {
                continue;
            }
            let path = Path::new(path_str);
            if path.exists() {
                continue;
            }
            let Some((_, entry, frames)) = loaded
                .as_ref()
                .ok()
                .and_then(|l| l.iter().find(|(r, _, _)| &r.id == role_id))
            else {
                still_missing.push(role_id.clone());
                continue;
            };
            let (data, _) = App::build_file(entry, frames, role_id);
            if let Err(e) = curwriter::validate_cursor_bytes(&data) {
                repair_errs.push(format!("{role_id}: cursor inválido: {e}"));
                still_missing.push(role_id.clone());
                continue;
            }
            match atomic_write(path, &data) {
                Ok(()) => repaired += 1,
                Err(e) => {
                    repair_errs.push(e);
                    still_missing.push(role_id.clone());
                }
            }
        }
        if let Err(problems) = &loaded {
            repair_errs.push(format!("la biblioteca no carga: {}", problems.join("; ")));
        }
        self.refresh_installed();
        let hubo_avisos = !errs.is_empty() || !repair_errs.is_empty();
        let mut msg = format!(
            "Reparé la biblioteca: borré {} archivos que ya no se usaban y reescribí {} que faltaban.",
            removed, repaired
        );
        if !still_missing.is_empty() {
            msg.push_str(&format!(
                " Siguen faltando {} archivos que el registro todavía busca.",
                still_missing.len()
            ));
        }
        if hubo_avisos {
            let total_avisos = errs.len() + repair_errs.len();
            msg.push_str(&format!(" Avisos: {total_avisos}."));
        }
        self.status = msg;
        self.status_kind = if still_missing.is_empty() && !hubo_avisos && loaded.is_ok() {
            Status::Ok
        } else {
            Status::Err
        };
    }

    fn set_autostart(&mut self, enabled: bool) {
        match winsys::set_autostart(enabled) {
            Ok(()) => {
                self.cfg.autostart = enabled;
                self.status = if enabled {
                    "Reaplicaré tu esquema al iniciar sesión.".to_string()
                } else {
                    "No reaplicaré más al iniciar sesión.".to_string()
                };
                self.status_kind = Status::Ok;
                if let Err(e) = assets::try_save_config(&self.cfg) {
                    self.status = format!("{} No pude guardar la configuración: {e}.", self.status);
                    self.status_kind = Status::Err;
                }
            }
            Err(e) => {
                self.status = format!(
                    "No pude cambiar la preferencia de inicio: {e}. El tilde volvió a como estaba."
                );
                self.status_kind = Status::Err;
            }
        }
    }

    fn do_reset_role(&mut self, role_id: &str) {
        let role = self.lib.roles.iter().find(|r| r.id == role_id);
        let def = role.map(|r| r.default.clone());
        // Copy §5: nombre del rol en español (label_es), no el label inglés.
        let label = role.map(role_nombre).unwrap_or_else(|| role_id.to_string());
        if let Some(d) = def {
            self.cfg.assign.insert(role_id.to_string(), d);
            if let Err(e) = assets::try_save_config(&self.cfg) {
                self.status = reset_role_save_error_msg(&label, &e.to_string());
                self.status_kind = Status::Err;
                return;
            }
            if self.pending_count() == 0 {
                self.status.clear();
                self.status_kind = Status::Ok;
            } else {
                self.status = reset_role_pending_msg(&label);
                self.status_kind = Status::Idle;
            }
        }
    }

    fn apply_preset(&mut self, p: &PresetDef) {
        let mut applied = 0usize;
        for (role, eid) in &p.assign {
            let role_ok = self.lib.roles.iter().any(|r| &r.id == role);
            let entry_ok = assets::find(&self.lib, eid).is_some();
            if role_ok && entry_ok {
                self.cfg.assign.insert(role.clone(), eid.clone());
                applied += 1;
            }
        }
        let save_err = assets::try_save_config(&self.cfg).err();
        let skipped = p.assign.len().saturating_sub(applied);
        if applied == 0 {
            self.status = format!(
                "El preset '{}' no se pudo cargar: no hay cursores válidos.",
                p.label
            );
            self.status_kind = Status::Err;
        } else if skipped > 0 {
            self.status = format!(
                "Preset '{}': {} rol(es) cargado(s), {} ignorado(s) por datos faltantes. Apretá Aplicar.",
                p.label, applied, skipped
            );
            self.status_kind = Status::Idle;
        } else if self.pending_count() == 0 {
            self.status.clear();
            self.status_kind = Status::Ok;
        } else {
            self.status = format!("Preset '{}' cargado. Apretá Aplicar.", p.label);
            self.status_kind = Status::Idle;
        }
        if let Some(e) = save_err {
            self.status = format!("{} No pude guardar la configuración: {e}.", self.status);
            self.status_kind = Status::Err;
        }
    }

    /// Importa un .cur/.ani del usuario y lo deja elegible en "Propios".
    ///
    /// Todos los mensajes usan el copy del V14-SPEC §5 con el nombre del archivo
    /// (nunca la ruta) y pasan por import_fail/import_ok para que el resultado se
    /// anuncie una sola vez.
    fn import_path(&mut self, path: &Path) {
        let nombre = import_file_name(path);
        // El diálogo deja elegir "Todos (*.*)": la extensión se valida acá también.
        if !import_extension_allowed(path) {
            self.import_fail(import_msg_wrong_extension(&import_extension(path)));
            return;
        }
        match std::fs::metadata(path) {
            Ok(m) if m.len() > MAX_IMPORT_BYTES => {
                self.import_fail(import_msg_too_big(&nombre, m.len()));
                return;
            }
            Ok(_) => {}
            Err(_) => {
                // Sin {e} de io::Error en la UI principal (§5 / §7).
                self.import_fail(import_msg_unreadable(&nombre));
                return;
            }
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => {
                self.import_fail(import_msg_unreadable(&nombre));
                return;
            }
        };
        // BE-09: validación estructural antes de parsear. Su error descriptivo
        // elige el copy (cuántos cuadros / qué dimensiones) sin mostrar detalles
        // técnicos en la UI.
        // P2-1: un .ani pequeño con muchos pasos (nSteps / chunk de seq) hace que
        // parse_cursor clone un Frame por paso (1024 pasos de un icono 256×256
        // reservan ~256 MiB). Primero el chequeo barato de ani_steps (lee sólo el
        // anih, sin validar iconos ni decodificar nada) y sólo después la
        // validación estructural completa; los pasos de más se cortan acá.
        let ani_info = if bytes.starts_with(b"RIFF") {
            if let Some(steps) = curwriter::ani_steps(&bytes) {
                if steps > MAX_IMPORT_FRAMES {
                    self.import_fail(import_msg_too_many_frames(&nombre, steps));
                    return;
                }
            }
            match curwriter::validate_ani_bytes(&bytes) {
                Ok(info) => Some(info),
                Err(e) => {
                    self.import_fail(import_validacion_copia(&nombre, &e));
                    return;
                }
            }
        } else {
            if let Err(e) = curwriter::validate_cursor_bytes(&bytes) {
                self.import_fail(import_validacion_copia(&nombre, &e));
                return;
            }
            None
        };
        if let Some(info) = &ani_info {
            if let Some(n) = ani_supera_limites(info) {
                self.import_fail(import_msg_too_many_frames(&nombre, n));
                return;
            }
        }
        let parsed = match curwriter::parse_cursor(&bytes) {
            Ok(p) => p,
            Err(_) => {
                self.import_fail(import_msg_invalid_cursor(&nombre));
                return;
            }
        };
        // Límites: un archivo manipulado no debe colgar la app ni llenar el disco.
        if parsed.frames.is_empty() {
            self.import_fail(import_msg_invalid_cursor(&nombre));
            return;
        }
        if parsed.frames.len() > MAX_IMPORT_FRAMES {
            self.import_fail(import_msg_too_many_frames(&nombre, parsed.frames.len()));
            return;
        }
        let mut total_px: usize = 0;
        for f in &parsed.frames {
            if f.w == 0 || f.h == 0 || f.w > MAX_IMPORT_DIMENSION || f.h > MAX_IMPORT_DIMENSION {
                self.import_fail(import_msg_bad_dimensions(&nombre, f.w, f.h));
                return;
            }
            let px = (f.w as usize).saturating_mul(f.h as usize);
            if f.px.len() != px.saturating_mul(4) {
                // El validador BE-09 ya lo habría marcado; red de seguridad.
                self.import_fail(import_msg_invalid_cursor(&nombre));
                return;
            }
            total_px = total_px.saturating_add(px);
        }
        if total_px > MAX_IMPORT_PIXELS {
            self.import_fail(import_msg_too_many_pixels(&nombre));
            return;
        }
        let mut n = self.cfg.custom_entries.len() + 1;
        while assets::find(&self.lib, &format!("custom-{}", n)).is_some() {
            n += 1;
        }
        let id = format!("custom-{}", n);
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| id.clone());
        let mut frames = Vec::new();
        let mut wrote = Vec::new();
        for (i, f) in parsed.frames.iter().enumerate() {
            let rel = format!("user/{}-{}.png", id, i);
            let abs = assets::user_frames_dir().join(format!("{}-{}.png", id, i));
            if assets::write_png_frame(f, &abs).is_err() {
                for p in &wrote {
                    let _ = std::fs::remove_file(p);
                }
                self.import_fail(import_msg_save_failed(&nombre));
                return;
            }
            wrote.push(abs);
            frames.push(rel);
        }
        let entry = Entry {
            id: id.clone(),
            label: stem,
            desc: format!("Importado de {nombre}"),
            group: "custom".to_string(),
            hotspot: [parsed.hotspot.0 as i32, parsed.hotspot.1 as i32],
            frames: frames.clone(),
            delay: parsed.delays_ms.first().cloned().unwrap_or(120).max(16),
            delays: parsed.delays_ms.clone(),
            animated: frames.len() > 1,
            nframes: frames.len(),
            width: parsed.frames[0].w,
            height: parsed.frames[0].h,
        };
        self.cfg.custom_entries.push(entry.clone());
        self.lib.entries.push(entry);
        if assets::try_save_config(&self.cfg).is_err() {
            // Revertir memoria y los PNG ya escritos: importar no puede dejar
            // una entrada fantasma que apunte a frames inexistentes.
            self.cfg.custom_entries.pop();
            self.lib.entries.pop();
            for p in &wrote {
                let _ = std::fs::remove_file(p);
            }
            self.import_fail(import_msg_save_failed(&nombre));
            return;
        }
        self.tex.remove(&id);
        self.import_ok(import_msg_ok(&nombre, frames.len()));
    }

    /// Abre el diálogo nativo de archivos y, si el usuario elige un cursor, lo
    /// importa. Es la entrada de "Importar…" del menú "⋯": el dueño del menú
    /// (ui/chrome.rs o ui/footer.rs) llama a self.open_import_dialog(ui.ctx()).
    ///
    /// Cancelar no cambia el estado. En modo QA (--screenshot) no se abre nada.
    pub(crate) fn open_import_dialog(&mut self, ctx: &egui::Context) {
        if !import_dialog_allowed(self.offscreen) {
            return;
        }
        let Some(path) = import_dialog::pick_cursor_file() else {
            // Canceló (o el diálogo no devolvió archivo): no es un error ni toca
            // el status.
            return;
        };
        self.import_path(&path);
        // El diálogo bloquea el hilo: pedir un frame para pintar el resultado.
        ctx.request_repaint();
    }

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        // Overlay mientras se arrastra un archivo encima de la ventana (§5).
        self.paint_drop_overlay(ctx);
        // El resultado del último import (drop o diálogo) se anuncia en una live
        // region propia; se pinta en el frame siguiente al que se produjo.
        self.paint_import_live(ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let path = f.path();
            if import_extension_allowed(path) {
                self.import_path(path);
            } else {
                self.import_fail(import_msg_wrong_extension(&import_extension(path)));
            }
        }
    }

    /// Deja el error del import en el estado y lo anuncia una sola vez.
    fn import_fail(&mut self, msg: String) {
        self.import_announce = Some((msg.clone(), true));
        self.status = msg;
        self.status_kind = Status::Err;
        self.request_import_repaint();
    }

    /// Deja el resultado OK del import y lo anuncia una sola vez.
    fn import_ok(&mut self, msg: String) {
        self.import_announce = Some((msg.clone(), false));
        self.status = msg;
        self.status_kind = Status::Ok;
        self.request_import_repaint();
    }

    /// El import puede terminar dentro de un evento (drop): pedir un frame más
    /// para que se pinte el nodo de la live region.
    fn request_import_repaint(&self) {
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    /// Overlay de arrastre: dim + marco dorado con chaflán + icono + copy del §5.
    ///
    /// Se pinta en una capa Foreground: handle_dropped corre antes que los
    /// paneles, pero el orden de capas de egui lo deja por encima igual. No crea
    /// widgets interactivos, así que no roba foco: sólo publica el texto en
    /// AccessKit.
    fn paint_drop_overlay(&self, ctx: &egui::Context) {
        let archivo = ctx.input(|i| i.raw.hovered_files.first().cloned());
        let Some(path) = archivo.and_then(|f| f.path) else {
            return;
        };
        let nombre = import_file_name(&path);
        let (texto, tamano) = if import_extension_allowed(&path) {
            (import_msg_drop_hover(&nombre), theme::size::TITLE)
        } else {
            (
                import_msg_wrong_extension(&import_extension(&path)),
                theme::size::HEADING,
            )
        };

        let pantalla = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("wowc-import-drop"),
        ));
        painter.rect_filled(
            pantalla,
            egui::CornerRadius::ZERO,
            Color32::from_black_alpha(205),
        );
        let marco = pantalla.shrink(theme::metrics::INSET * 3.0);
        painter.add(egui::Shape::convex_polygon(
            theme::chamfer(marco).to_vec(),
            Color32::TRANSPARENT,
            egui::Stroke::new(2.0, theme::color::GOLD),
        ));
        let centro = pantalla.center();
        painter.text(
            egui::Pos2::new(centro.x, centro.y - theme::size::DISPLAY * 2.0),
            egui::Align2::CENTER_CENTER,
            "↓",
            egui::FontId::new(theme::size::DISPLAY, egui::FontFamily::Proportional),
            theme::color::GOLD_HI,
        );
        painter.text(
            centro,
            egui::Align2::CENTER_CENTER,
            &texto,
            egui::FontId::new(tamano, theme::font::body_bold()),
            theme::color::TEXT,
        );
        // El overlay no es enfocable: el texto se publica como etiqueta accesible.
        egui::Area::new(egui::Id::unique("wowc-import-drop-a11y"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .fixed_pos(pantalla.min)
            .show(ctx, |ui| {
                ui::a11y::label(ui, pantalla, &texto, egui::Role::Label);
            });
    }

    /// Nodo de 1 px de la live region del import (AccessKit). No pinta nada y vive
    /// en una capa no interactiva: el resultado se anuncia una sola vez y el foco
    /// no se mueve.
    fn paint_import_live(&mut self, ctx: &egui::Context) {
        let Some((texto, es_error)) = self.import_announce.take() else {
            return;
        };
        let id = egui::Id::unique("wowc-import-live");
        let ancla = ctx.content_rect().min;
        egui::Area::new(egui::Id::unique("wowc-import-live-area"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .fixed_pos(ancla)
            .show(ctx, |ui| {
                let rect = egui::Rect::from_min_size(ancla, egui::Vec2::splat(1.0));
                let resp = ui.interact(rect, id, egui::Sense::hover());
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Status, true, texto.clone())
                });
            });
        ui::a11y::live(ctx, id, &texto, es_error);
    }

    fn start_update_check(&mut self) {
        self.start_update_check_inner(false);
    }

    /// auto = true para el chequeo diferido del arranque: no toca el status.
    fn start_update_check_inner(&mut self, auto: bool) {
        if self.update_rx.is_some() {
            return;
        }
        self.update_is_auto = auto;
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut cmd = std::process::Command::new(curl_program());
            cmd.args([
                "--silent",
                "--show-error",
                "--fail",
                "--max-time",
                "8",
                "--max-filesize",
                "200000",
                "-H",
                &format!("User-Agent: WoW-Cursors/{}", env!("CARGO_PKG_VERSION")),
                &format!("https://api.github.com/repos/{}/releases/latest", REPO),
            ]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let res = match cmd.output() {
                Ok(o) if o.status.success() => {
                    parse_latest_tag(&String::from_utf8_lossy(&o.stdout))
                }
                Ok(o) => Err(format!(
                    "curl falló (código {}): {}",
                    o.status.code().unwrap_or(-1),
                    String::from_utf8_lossy(&o.stderr).trim()
                )),
                Err(e) => Err(format!("no pude consultar GitHub: {}", e)),
            };
            let _ = tx.send(res);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        self.update_rx = Some(rx);
    }

    fn poll_update(&mut self) {
        if let Some(at) = self.auto_check_at {
            if Instant::now() >= at {
                self.auto_check_at = None;
                self.start_update_check_inner(true);
            }
        }
        let outcome = self.update_rx.as_ref().map(|rx| rx.try_recv());
        let Some(outcome) = outcome else { return };
        let auto = self.update_is_auto;
        self.update_is_auto = false;
        match outcome {
            Ok(Ok(tag)) => {
                let cur = format!("v{}", env!("CARGO_PKG_VERSION"));
                if version_is_newer(&tag, &cur) {
                    self.update_available = Some(tag.clone());
                    if !auto {
                        self.status = format!("Hay una versión nueva: {}. Tenés la {}.", tag, cur);
                        self.status_kind = Status::Ok;
                    }
                } else {
                    self.update_available = None;
                    if !auto {
                        self.status = format!("Estás al día: {}.", cur);
                        self.status_kind = Status::Ok;
                    }
                }
                self.update_rx = None;
            }
            Ok(Err(_)) => {
                if !auto {
                    // §5: mensaje propio, sin el error crudo, y en estado de error
                    // (Idle no se pinta y el usuario no se enteraba).
                    self.status =
                        "No pude consultar GitHub. Revisá la conexión y volvé a probar desde el menú …"
                            .to_string();
                    self.status_kind = Status::Err;
                }
                self.update_rx = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.update_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn role_status(&self, role_id: &str) -> (&'static str, Color32) {
        let assigned = self.cfg.assign.get(role_id).cloned().unwrap_or_default();
        let inst = self
            .installed
            .by_role
            .get(role_id)
            .cloned()
            .unwrap_or_default();
        if !inst.is_empty() && inst == assigned {
            ("activo", Color32::from_rgb(120, 200, 110))
        } else if !inst.is_empty() {
            ("pendiente", Color32::from_rgb(230, 190, 90))
        } else {
            ("sin instalar", Color32::from_rgb(150, 120, 110))
        }
    }
}

/// Escribe los .cur/.ani de `items` en `dir` de forma atómica: valida el cursor
/// completo ANTES de crear o escribir nada (BE-09) y reemplaza cada archivo con
/// tmp + sync + rename vía atomic_write (BE-19), así un fallo no deja un .cur a
/// medio escribir ni pisa el archivo bueno que ya existía.
fn export_files(dir: &Path, items: &[(String, Vec<u8>)]) -> Result<usize, String> {
    for (name, data) in items {
        curwriter::validate_cursor_bytes(data)
            .map_err(|e| format!("{}: cursor inválido: {}", name, e))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("no pude crear {}: {}", dir.display(), e))?;
    for (name, data) in items {
        atomic_write(&dir.join(name), data)?;
    }
    Ok(items.len())
}

/// --export <dir>: escribe los .cur/.ani de la config actual sin tocar el registro.
fn export_dir(app: &App, dir: &Path) -> Result<usize, String> {
    let loaded = app.load_all().map_err(|e| e.join("; "))?;
    let items: Vec<(String, Vec<u8>)> = loaded
        .iter()
        .map(|(role, entry, frames)| {
            let (data, _) = App::build_file(entry, frames, &role.id);
            (assets::cursor_filename(&role.id, entry), data)
        })
        .collect();
    export_files(dir, &items)
}

/// Ruta absoluta a curl.exe del sistema. Fallback documentado: si no está en
/// %SystemRoot%\System32 ni en C:\Windows\System32, se delega en el PATH (el
/// curl.exe de Git for Windows también sirve).
fn curl_program() -> std::ffi::OsString {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let cand = Path::new(&root).join("System32").join("curl.exe");
        if cand.is_file() {
            return cand.into_os_string();
        }
    }
    let hardcoded = Path::new("C:\\Windows\\System32\\curl.exe");
    if hardcoded.is_file() {
        return hardcoded.as_os_str().to_os_string();
    }
    std::ffi::OsString::from("curl.exe")
}

const USAGE: &[&str] = &[
    "  --apply              aplica la configuración actual",
    "  --restore [--force] [--dry-run]",
    "                       vuelve a tu esquema de Windows; --force restaura sólo",
    "                       los roles cuyo archivo existe (o los punteros por",
    "                       defecto si no hay backup); --dry-run no toca nada",
    "  --list               muestra rol -> cursor asignado y estado",
    "  --export <carpeta>   escribe los .cur/.ani sin tocar el registro",
    "  --screenshot <png>   captura la UI sin abrir ventana visible [--size 1280x800]",
    "  --version            muestra la versión",
    "  --help               muestra esta ayuda",
];

fn print_usage() {
    for line in USAGE {
        println!("{}", line);
    }
}

/// `--restore --dry-run`: imprime qué haría el Restaurar sin tocar el registro ni
/// ningún archivo. Sale 0 si podría restaurar y 1 si no.
fn restore_dry_run(app: &App, force: bool) -> i32 {
    let total = app.cfg.backup.as_ref().map(|b| b.values.len()).unwrap_or(0);
    let plan = restore_plan(app.cfg.backup.as_ref(), force);
    match plan {
        RestorePlan::Incompleto(missing) => {
            println!(
                "No podría restaurar: el backup está incompleto, faltan {} archivo(s) ({}).",
                missing.len(),
                missing.join(", ")
            );
            println!("Con --restore --force restauraría sólo los roles cuyo archivo existe.");
            1
        }
        RestorePlan::Parcial(roles) => {
            println!(
                "--dry-run: restauraría {} rol(es) desde tu backup; quedarían sin tocar {} rol(es) sin archivo: {}.",
                total.saturating_sub(roles.len()),
                roles.len(),
                roles.join(", ")
            );
            println!("--dry-run: no toqué el registro ni ningún archivo.");
            aviso_autostart_dry_run(app);
            0
        }
        RestorePlan::Completo => {
            println!(
                "--dry-run: restauraría {} rol(es) desde tu backup de Windows.",
                total
            );
            println!("--dry-run: no toqué el registro ni ningún archivo.");
            aviso_autostart_dry_run(app);
            0
        }
        RestorePlan::Default => {
            println!("--dry-run: restauraría los punteros por defecto de Windows (no hay backup).");
            println!("--dry-run: no toqué el registro ni ningún archivo.");
            aviso_autostart_dry_run(app);
            0
        }
    }
}

/// El Restaurar real apaga "Reaplicar al iniciar sesión"; el dry-run sólo lo
/// anuncia (consultar el registro es de sólo lectura).
fn aviso_autostart_dry_run(app: &App) {
    if app.cfg.autostart || winsys::autostart_enabled() {
        println!("Además apagaría \"Reaplicar al iniciar sesión\".");
    }
}

/// Tamaño y posición de la ventana principal, en puntos lógicos (inner/min) y
/// en píxeles físicos (pos, origen global del escritorio).
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlanVentana {
    inner: [f32; 2],
    min: [f32; 2],
    pos: [f32; 2],
}

/// BE-17: dimensiona y centra la ventana contra la WORK AREA (barra de tareas y
/// multi-monitor incluidos), en puntos lógicos según el DPI. El techo (1280x800)
/// nunca queda pisado por el piso (960x640): en pantallas chicas el mínimo baja
/// con la ventana en vez de agrandarla mas alla de la work area.
fn plan_ventana(work: (i32, i32, u32, u32), dpi: u32) -> PlanVentana {
    let (wx, wy, work_w_px, work_h_px) = work;
    let scale = dpi.clamp(48, 1000) as f32 / 96.0;
    let work_w = work_w_px as f32 / scale;
    let work_h = work_h_px as f32 / scale;
    let inner_w = 1280.0_f32.min((work_w - 48.0).max(1.0)).min(work_w);
    let inner_h = 800.0_f32.min((work_h - 48.0).max(1.0)).min(work_h);
    let min_w = 960.0_f32.min(inner_w);
    let min_h = 640.0_f32.min(inner_h);
    let pos_x = wx as f32 + (work_w_px as f32 - inner_w * scale) / 2.0;
    let pos_y = wy as f32 + (work_h_px as f32 - inner_h * scale) / 2.0;
    PlanVentana {
        inner: [inner_w, inner_h],
        min: [min_w, min_h],
        pos: [pos_x, pos_y],
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Modo QA: captura la UI en una ventana fuera de pantalla, sin foco ni
    // mouse, y sale. No pasa por el CLI ni por la ventana normal.
    let shot = match shot::parse(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(2);
        }
    };
    if let Some(cfg) = shot.clone() {
        shot::init(cfg);
    } else if !args.is_empty() {
        match run_cli(&args) {
            Some(code) => std::process::exit(code),
            None => {
                // Nunca abrir la GUI por un argumento mal escrito: scripts y
                // lanzadores necesitan un código de salida estable.
                std::process::exit(uso_argumento_desconocido(&args[0]));
            }
        }
    }

    // Modo GUI: si se abrio desde el Explorador, ocultar la consola que Windows
    // le asigna a un .exe de subsystem consola.
    winsys::hide_console_if_gui();
    // Red de seguridad si el exe corre sin manifest: DPI por monitor.
    winsys::make_dpi_aware();

    // Tamaño inicial en puntos lógicos: que entre en pantallas chicas (1366x768
    // con 125% de escala) sin que Windows recorte la ventana.
    // BE-17: la ventana se dimensiona y centra contra la work area real (barra
    // de tareas, multi-monitor y DPI incluidos), no contra el monitor entero.
    let shot_size = shot::size();
    let mut centered = true;
    let (inner_w, inner_h, min_w, min_h, plan_pos) = if let Some(s) = shot_size {
        // QA: el tamaño pedido es el tamaño exacto de la ventana (invisible y
        // no interactiva); el piso de 860x540 no aplica y así el PNG sale con
        // las dimensiones pedidas en vez de que winit agrande la ventana.
        centered = false;
        (s.x, s.y, s.x, s.y, None)
    } else if let Some(work) = winsys::work_area_rect() {
        let plan = plan_ventana(work, winsys::system_dpi());
        centered = false;
        (
            plan.inner[0],
            plan.inner[1],
            plan.min[0],
            plan.min[1],
            Some(plan.pos),
        )
    } else {
        (1280.0, 800.0, 960.0, 640.0, None)
    };

    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([inner_w, inner_h])
        .with_min_inner_size([min_w, min_h])
        .with_title("WoW Cursors");
    if let Some(pos) = plan_pos {
        // Centrado manual contra la work area (centered de eframe usa la
        // pantalla primaria entera y se rompe con multi-monitor/DPI).
        vb = vb.with_position(pos);
    }
    if shot_size.is_some() {
        // Fuera de la pantalla, oculta y sin activarse: ni foco, ni mouse, ni
        // entrada en la barra de tareas. El usuario puede seguir trabajando.
        vb = vb
            .with_position(shot::ShotConfig::OFFSCREEN_POS)
            .with_resizable(false)
            .with_active(false)
            .with_visible(false)
            .with_taskbar(false);
    }
    if let Ok(img) = image::load_from_memory(include_bytes!("../app-icon.png")) {
        let img = img.to_rgba8();
        vb = vb.with_icon(egui::IconData {
            rgba: img.as_raw().clone(),
            width: img.width(),
            height: img.height(),
        });
    }

    run_gui(vb, centered)
}

/// Backend que pide el usuario por `WOWC_BACKEND`: gl (default), auto, vulkan
/// o dx12. Devuelve `None` para "auto" (los que elige eframe).
fn parse_backend_env(valor: Option<&str>) -> Option<eframe::wgpu::Backends> {
    match valor.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("auto") => None,
        Some("vulkan") => Some(eframe::wgpu::Backends::VULKAN),
        Some("dx12") => Some(eframe::wgpu::Backends::DX12),
        // "gl", vacío, ausente o desconocido: el default de v1.4.0 (§7).
        _ => Some(eframe::wgpu::Backends::GL),
    }
}

/// Abre la GUI con el backend pedido. Arranque (§7): el default de eframe deja
/// que wgpu inicialice Vulkan+DX12+GL y tarda ~725 ms antes de `App::new`;
/// fijar GL lo baja a ~446 ms de mediana y el primer frame sale pixel-idéntico
/// (medido en be-startup). DX12 (~518 ms) y Vulkan (~570 ms) no entran en el
/// presupuesto.
///
/// Hardening: en una máquina sin OpenGL 3.3 (VM/RDP/Windows Server con GDI
/// Generic) el pin falla y la app no abriría. El reintento in-process es
/// imposible con winit 0.30 (EVENT_LOOP_CREATED devuelve RecreationAttempt),
/// así que se relanza este mismo exe como hijo con WOWC_BACKEND=auto y se sale
/// con su código. Con WOWC_BACKEND=auto ya no se reintenta (evita el bucle).
fn run_gui(vb: egui::ViewportBuilder, centered: bool) -> eframe::Result<()> {
    let backends = parse_backend_env(std::env::var("WOWC_BACKEND").ok().as_deref());
    let resultado = eframe::run_native(
        "WoW Cursors",
        gui_options(vb, centered, backends),
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    );
    let err = match resultado {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    // Fallback sólo si había un backend fijado; con auto ya estamos en el
    // default de eframe y reintentar sería el mismo error.
    if backends.is_none() {
        return Err(err);
    }
    eprintln!("No pude abrir la GUI con OpenGL; reintento con el backend automático ({err}).");
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e2) => {
            eprintln!("No pude reintentar la GUI: {e2}");
            return Err(err);
        }
    };
    // Se reenvían los argumentos (modo --screenshot incluido) para que el hijo
    // haga exactamente lo mismo, sólo que sin el pin.
    match std::process::Command::new(exe)
        .args(std::env::args().skip(1))
        .env("WOWC_BACKEND", "auto")
        .status()
    {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e2) => {
            eprintln!("No pude reintentar la GUI: {e2}");
            Err(err)
        }
    }
}

/// `NativeOptions` de la GUI. Con `backends` en `None` quedan los que elige
/// eframe; con `Some` se fijan los de wgpu (arranque, §7).
fn gui_options(
    viewport: egui::ViewportBuilder,
    centered: bool,
    backends: Option<eframe::wgpu::Backends>,
) -> eframe::NativeOptions {
    let mut wgpu_options = eframe::WgpuConfiguration::default();
    if let (Some(backends), eframe::egui_wgpu::WgpuSetup::CreateNew(setup)) =
        (backends, &mut wgpu_options.wgpu_setup)
    {
        setup.instance_descriptor.backends = backends;
    }
    eframe::NativeOptions {
        viewport,
        centered,
        // La app trae sus propias fuentes (default_fonts); no depender de las
        // del sistema evita diferencias de métricas entre máquinas.
        system_font_fallback: false,
        wgpu_options,
        ..Default::default()
    }
}

#[cfg(test)]
mod backend_tests {
    use super::*;

    #[test]
    fn env_de_backend_por_defecto_es_gl() {
        assert_eq!(parse_backend_env(None), Some(eframe::wgpu::Backends::GL));
        assert_eq!(
            parse_backend_env(Some("")),
            Some(eframe::wgpu::Backends::GL)
        );
        assert_eq!(
            parse_backend_env(Some("  GL ")),
            Some(eframe::wgpu::Backends::GL)
        );
        // Un valor desconocido no deja la app sin backend: cae al default.
        assert_eq!(
            parse_backend_env(Some("metal")),
            Some(eframe::wgpu::Backends::GL)
        );
    }

    #[test]
    fn env_de_backend_auto_y_forzados() {
        assert_eq!(parse_backend_env(Some("auto")), None);
        assert_eq!(
            parse_backend_env(Some("vulkan")),
            Some(eframe::wgpu::Backends::VULKAN)
        );
        assert_eq!(
            parse_backend_env(Some("dx12")),
            Some(eframe::wgpu::Backends::DX12)
        );
    }

    #[test]
    fn gui_options_fija_los_backends_pedidos() {
        let options = gui_options(
            egui::ViewportBuilder::default(),
            true,
            Some(eframe::wgpu::Backends::GL),
        );
        match &options.wgpu_options.wgpu_setup {
            eframe::egui_wgpu::WgpuSetup::CreateNew(setup) => {
                assert_eq!(
                    setup.instance_descriptor.backends,
                    eframe::wgpu::Backends::GL
                );
            }
            otro => panic!("wgpu_setup inesperado: {otro:?}"),
        }
        assert!(options.centered);
        assert!(!options.system_font_fallback);
    }

    #[test]
    fn gui_options_sin_backend_no_toca_los_de_eframe() {
        let options = gui_options(egui::ViewportBuilder::default(), false, None);
        // Sin backend pedido, wgpu queda con el default de WgpuConfiguration
        // (todos los de eframe menos NOOP); no lo pisamos.
        let esperado = match eframe::WgpuConfiguration::default().wgpu_setup {
            eframe::egui_wgpu::WgpuSetup::CreateNew(setup) => setup.instance_descriptor.backends,
            otro => panic!("wgpu_setup inesperado: {otro:?}"),
        };
        match &options.wgpu_options.wgpu_setup {
            eframe::egui_wgpu::WgpuSetup::CreateNew(setup) => {
                assert_eq!(setup.instance_descriptor.backends, esperado);
            }
            otro => panic!("wgpu_setup inesperado: {otro:?}"),
        }
    }
}

/// BE-14: bloque único de error de uso para un argumento de más/desconocido.
/// Nunca abre la ventana; siempre por stderr y exit 2.
fn uso_argumento_desconocido(arg: &str) -> i32 {
    eprintln!("argumento desconocido: {arg}");
    eprintln!("uso: wow-cursors.exe [comando]");
    for line in USAGE {
        eprintln!("{}", line);
    }
    2
}

/// Modo consola. Devuelve None si hay que abrir la GUI.
/// Codigos: 0 ok, 1 error de ejecucion, 2 error de uso/no hay backup.
fn run_cli(args: &[String]) -> Option<i32> {
    let cmd = args.first()?.as_str();
    // BE-14: ningún argumento de más se ignora en silencio (`--version basura`
    // salía 0). Cada comando acepta sólo sus flags y, --export, una carpeta.
    let mut posicionales = 0usize;
    for arg in &args[1..] {
        let aceptado = match cmd {
            "--restore" => arg == "--force" || arg == "--dry-run",
            "--export" => {
                if arg.starts_with("--") {
                    false
                } else {
                    posicionales += 1;
                    posicionales <= 1
                }
            }
            _ => false,
        };
        if !aceptado {
            return Some(uso_argumento_desconocido(arg));
        }
    }
    match cmd {
        "--apply" => {
            let mut app = App::build_app();
            let problems = integrity_errors(&app.lib);
            if !problems.is_empty() {
                eprintln!("ERROR: la biblioteca no es válida: {}", problems.join("; "));
                return Some(1);
            }
            app.do_apply();
            println!("{}", app.status);
            Some(if app.status_kind == Status::Ok { 0 } else { 1 })
        }
        "--restore" => {
            let mut app = App::build_app();
            let force = args.iter().any(|a| a == "--force");
            let dry_run = args.iter().any(|a| a == "--dry-run");
            if app.cfg.backup.is_none() {
                if !app.our_scheme_active() {
                    println!("No hay nada que restaurar: la app no aplicó ningún esquema todavía.");
                    return Some(0);
                }
                if !force {
                    if dry_run {
                        println!(
                            "No restauraría nada sin --force: no hay backup del esquema anterior. Si seguís, Windows queda con los punteros por defecto (no se puede deshacer desde la app)."
                        );
                        return Some(1);
                    }
                    eprintln!(
                        "ERROR: no hay backup del esquema anterior. Si seguís, Windows queda con los punteros por defecto (no se puede deshacer desde la app). Usá --restore --force si es lo que querés."
                    );
                    return Some(2);
                }
            }
            if dry_run {
                return Some(restore_dry_run(&app, force));
            }
            app.do_restore_cli(force);
            println!("{}", app.status);
            Some(if app.status_kind == Status::Ok { 0 } else { 1 })
        }
        "--list" => {
            let app = App::build_app();
            if !integrity_errors(&app.lib).is_empty() {
                eprintln!("AVISO: la biblioteca tiene problemas; igual muestro lo que hay.");
            }
            for w in &app.warnings {
                eprintln!("AVISO: {}", w);
            }
            println!("{:<12} {:<26} ESTADO", "ROL", "CURSOR ASIGNADO");
            for r in &app.lib.roles {
                let cur = app.cfg.assign.get(&r.id).cloned().unwrap_or_default();
                let (chip, _) = app.role_status(&r.id);
                println!("{:<12} {:<26} {}", r.id, cur, chip);
            }
            Some(0)
        }
        "--export" => {
            let app = App::build_app();
            let Some(dir) = args.get(1) else {
                eprintln!("uso: wow-cursors.exe --export <carpeta>");
                return Some(2);
            };
            let problems = integrity_errors(&app.lib);
            if !problems.is_empty() {
                eprintln!("ERROR: la biblioteca no es válida: {}", problems.join("; "));
                return Some(1);
            }
            match export_dir(&app, Path::new(dir)) {
                Ok(n) => {
                    println!("Exportados {} cursores a {}", n, dir);
                    Some(0)
                }
                Err(e) => {
                    eprintln!("ERROR: {}", e);
                    Some(1)
                }
            }
        }
        "--version" | "-V" => {
            println!("WoW Cursors v{}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        "--help" | "-h" => {
            println!("WoW Cursors v{}", env!("CARGO_PKG_VERSION"));
            println!("  (sin argumentos)     abre la app");
            print_usage();
            Some(0)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Diálogo nativo de archivos (comdlg32): FFI mínimo, sin features nuevas
// ---------------------------------------------------------------------------

/// EL PROBLEMA: windows-sys 0.61 expone GetOpenFileNameW en
/// Win32::UI::Controls::Dialogs, pero app/Cargo.toml no habilita la feature
/// Win32_UI_Controls_Dialogs (y este cambio no puede tocar Cargo.toml). Por eso
/// el binding se declara acá. Si el dueño de Cargo.toml agrega esa feature,
/// este módulo se puede reemplazar por windows_sys::Win32::UI::Controls::Dialogs.
#[cfg(windows)]
mod import_dialog {
    use std::ffi::c_void;
    use std::path::PathBuf;

    /// OPENFILENAMEW de <commdlg.h> ("wincommdlg.h"), campo por campo en el
    /// mismo orden y con los mismos tamaños. El layout es parte del contrato con
    /// Windows: no reordenar ni cambiar tipos.
    #[repr(C)]
    #[allow(non_snake_case)]
    struct OpenFileNameW {
        lStructSize: u32,
        hwndOwner: *mut c_void,
        hInstance: *mut c_void,
        lpstrFilter: *const u16,
        lpstrCustomFilter: *mut u16,
        nMaxCustFilter: u32,
        nFilterIndex: u32,
        lpstrFile: *mut u16,
        nMaxFile: u32,
        lpstrFileTitle: *mut u16,
        nMaxFileTitle: u32,
        lpstrInitialDir: *const u16,
        lpstrTitle: *const u16,
        Flags: u32,
        nFileOffset: u16,
        nFileExtension: u16,
        lpstrDefExt: *const u16,
        lCustData: isize,
        lpfnHook: Option<unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> usize>,
        lpTemplateName: *const u16,
        pvReserved: *mut c_void,
        dwReserved: u32,
        FlagsEx: u32,
    }

    /// El archivo elegido tiene que existir.
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    /// La ruta escrita tiene que existir.
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    /// No dejar editar una ruta a mano que no exista.
    const OFN_HIDEREADONLY: u32 = 0x0000_0004;
    /// No cambiar el directorio de trabajo del proceso: la app lee assets
    /// relativos y el diálogo, si no, deja el CWD donde el usuario eligió.
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    /// Diálogo estilo Explorer (el único desde Vista).
    const OFN_EXPLORER: u32 = 0x0008_0000;

    /// Buffer de la ruta: entra el máximo de Windows (32767 wchar + NUL).
    const MAX_PATH_W: usize = 32_768;

    /// Filtro de Win32: pares "descripción\0patrón\0", terminados en doble NUL.
    const FILTRO: &str = "Cursores (*.cur;*.ani)\0*.cur;*.ani\0Todos (*.*)\0*.*\0\0";
    /// Título de la barra del diálogo (con NUL final).
    const TITULO: &str = "Importar cursor\0";

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(param: *mut OpenFileNameW) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> *mut c_void;
    }

    /// Abre el diálogo con filtro de cursores y devuelve la ruta elegida.
    ///
    /// None = canceló o cerró sin elegir (también se trata así el fallo del
    /// diálogo: no hay copy de "el diálogo falló" y no queremos un mensaje
    /// técnico en la UI principal).
    pub(super) fn pick_cursor_file() -> Option<PathBuf> {
        let filtro: Vec<u16> = FILTRO.encode_utf16().collect();
        let titulo: Vec<u16> = TITULO.encode_utf16().collect();
        let mut archivo = vec![0u16; MAX_PATH_W];

        // SAFETY: OPENFILENAMEW es una struct de punteros y enteros donde el
        // valor todo-cero es válido (punteros nulos y Option<fn> en None).
        let mut ofn: OpenFileNameW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OpenFileNameW>() as u32;
        // Owner: la ventana activa de este hilo (el diálogo queda modal a la app).
        // Si devuelve NULL, el diálogo igual funciona sin owner.
        // SAFETY: GetActiveWindow no tiene precondiciones.
        ofn.hwndOwner = unsafe { GetActiveWindow() };
        ofn.lpstrFilter = filtro.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = archivo.as_mut_ptr();
        ofn.nMaxFile = archivo.len() as u32;
        ofn.lpstrTitle = titulo.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_EXPLORER;

        // SAFETY: ofn apunta a buffers (filtro, título, archivo) que siguen vivos
        // durante toda la llamada y declara sus tamaños reales en nMaxFile. La
        // función sólo escribe dentro de lpstrFile hasta nMaxFile wchar.
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let largo = archivo
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(archivo.len());
        if largo == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&archivo[..largo])))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// El layout de OPENFILENAMEW es parte del contrato con comdlg32: si
        /// alguien reordena o cambia un tipo, el diálogo escribe en el lugar
        /// equivocado. Este test lo congela (Win64 = 152 bytes).
        #[test]
        fn openfilenamew_tiene_el_layout_de_win64() {
            #[cfg(target_pointer_width = "64")]
            {
                assert_eq!(std::mem::size_of::<OpenFileNameW>(), 152);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, hwndOwner), 8);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, lpstrFilter), 24);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, lpstrFile), 48);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, Flags), 96);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, lpstrDefExt), 104);
                assert_eq!(std::mem::offset_of!(OpenFileNameW, FlagsEx), 148);
            }
            #[cfg(target_pointer_width = "32")]
            {
                assert_eq!(std::mem::size_of::<OpenFileNameW>(), 88);
            }
        }

        /// El filtro y el título tienen que ir en UTF-16 con NUL doble.
        #[test]
        fn filtro_y_titulo_son_utf16_con_nul_doble() {
            let filtro: Vec<u16> = FILTRO.encode_utf16().collect();
            assert!(filtro.ends_with(&[0, 0]), "falta el doble NUL final");
            // Dos pares (descripción + patrón) y el NUL extra del cierre.
            assert_eq!(filtro.iter().filter(|&&c| c == 0).count(), 5);
            assert!(FILTRO.contains("*.cur;*.ani"));
            assert!(filtro.iter().all(|&c| c < 0x80), "sólo ASCII en el filtro");
            let titulo: Vec<u16> = TITULO.encode_utf16().collect();
            assert_eq!(titulo.last(), Some(&0u16));
        }
    }
}

#[cfg(not(windows))]
mod import_dialog {
    use std::path::PathBuf;

    /// En plataformas sin comdlg32 no hay diálogo nativo.
    pub(super) fn pick_cursor_file() -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn version_is_newer_compara_numeros_y_no_texto() {
        assert!(version_is_newer("v1.3.0", "v1.2.0"));
        assert!(!version_is_newer("v1.0.0", "v1.2.0"));
        assert!(!version_is_newer("v1.1.0", "v1.2.0"));
        assert!(!version_is_newer("v1.2.0", "v1.2.0"));
        assert!(version_is_newer("1.2.1", "1.2"));
        assert!(!version_is_newer("1.2", "1.2.0"));
        assert!(version_is_newer("v2.0.0-beta", "v1.9.9"));
        assert!(version_is_newer("10.0.0", "9.9.9"));
        assert!(!version_is_newer("v1.9.0", "v1.10.0"));
    }

    #[test]
    fn parse_latest_tag_acepta_json_compacto_y_pretty() {
        assert_eq!(
            parse_latest_tag(r#"{"tag_name": "v1.2.3"}"#).unwrap(),
            "v1.2.3"
        );
        assert_eq!(
            parse_latest_tag(r#"{"tag_name":"v2.0.0"}"#).unwrap(),
            "v2.0.0"
        );
        assert!(parse_latest_tag("{}").is_err());
        assert!(parse_latest_tag("no es json").is_err());
    }
}

#[cfg(test)]
mod restore_tests {
    use super::*;
    use crate::model::Backup;

    /// Directorio temporal único por test (nombre + pid + ns para no pisarnos
    /// entre tests que corren en paralelo).
    fn temp_unico(nombre: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("wowc-{}-{}-{}", nombre, std::process::id(), nanos));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("no pude crear el temp dir");
        dir
    }

    /// Backup como el que captura Windows por defecto: sin archivos, nombre de
    /// esquema "Windows Default" y valores vacíos.
    fn backup_por_defecto() -> Backup {
        let mut values = BTreeMap::new();
        for role in winsys::ORDER {
            values.insert(role.to_string(), String::new());
        }
        Backup {
            default_name: "Windows Default".to_string(),
            values,
            captured_at: None,
            ..Default::default()
        }
    }

    #[test]
    fn backup_con_nombre_de_esquema_no_cuenta_como_archivo_faltante() {
        // BE-01: "Windows Default" es el nombre del esquema, no una ruta. Antes
        // se validaba como archivo y el Restaurar fallaba siempre.
        let b = backup_por_defecto();
        assert!(
            backup_missing_roles(&b).is_empty(),
            "un backup del esquema por defecto no tiene archivos faltantes"
        );
        assert!(backup_missing_files(&b).is_empty());
        assert_eq!(restore_plan(Some(&b), false), RestorePlan::Completo);
    }

    #[test]
    fn backup_detecta_solo_los_archivos_que_no_existen() {
        let dir = temp_unico("bk-detecta");
        let existe = dir.join("aero_arrow.cur");
        std::fs::write(&existe, b"x").expect("no pude escribir el cursor de prueba");
        let mut b = backup_por_defecto();
        b.values
            .insert("Arrow".into(), existe.to_string_lossy().to_string());
        b.values.insert(
            "Help".into(),
            dir.join("no-existe.cur").to_string_lossy().to_string(),
        );

        let missing = backup_missing_files(&b);
        assert_eq!(missing.len(), 1, "{missing:?}");
        assert!(missing[0].ends_with("no-existe.cur"));
        let roles = backup_missing_roles(&b);
        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0].0, "Help");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_plan_elige_completo_parcial_o_incompleto() {
        let completo = backup_por_defecto();
        assert_eq!(restore_plan(Some(&completo), false), RestorePlan::Completo);
        assert_eq!(restore_plan(Some(&completo), true), RestorePlan::Completo);
        assert_eq!(restore_plan(None, false), RestorePlan::Default);

        let dir = temp_unico("plan-incompleto");
        let mut b = backup_por_defecto();
        b.values.insert(
            "Help".into(),
            dir.join("no-existe.cur").to_string_lossy().to_string(),
        );
        match restore_plan(Some(&b), false) {
            RestorePlan::Incompleto(m) => assert_eq!(m.len(), 1),
            otro => panic!("esperaba Incompleto, salió {:?}", otro),
        }
        assert_eq!(
            restore_plan(Some(&b), true),
            RestorePlan::Parcial(vec!["Help".to_string()])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restauracion_parcial_conserva_los_roles_sin_archivo() {
        let dir = temp_unico("parcial");
        let existe = dir.join("aero_arrow.cur");
        std::fs::write(&existe, b"x").expect("no pude escribir el cursor de prueba");
        let existe_str = existe.to_string_lossy().to_string();
        let mut b = backup_por_defecto();
        b.values.insert("Arrow".into(), existe_str.clone());
        b.values.insert(
            "Help".into(),
            dir.join("no-existe.cur").to_string_lossy().to_string(),
        );
        let mut actuales = BTreeMap::new();
        for role in winsys::ORDER {
            actuales.insert(
                role.to_string(),
                format!("C:\\WoWCursors\\wow-{}.cur", role),
            );
        }

        let parcial = backup_para_restauracion_parcial(&b, &actuales, &BTreeMap::new());
        assert_eq!(parcial.default_name, "Windows Default");
        // El rol con archivo se restaura del backup...
        assert_eq!(parcial.values.get("Arrow"), Some(&existe_str));
        // ...y el rol sin archivo conserva el valor actual: queda sin tocar.
        assert_eq!(parcial.values.get("Help"), actuales.get("Help"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_con_ruta_no_utf16_se_comprueba_con_el_path_crudo() {
        // BE-24: un path con un unpaired surrogate no se puede escribir con &str,
        // pero Windows lo acepta como nombre de archivo. El backup guarda la copia
        // cruda y la comprobación de "¿existe?" usa ese path exacto, no el texto
        // lossy con U+FFFD (que nunca existe y bloqueaba el Restaurar).
        use std::os::windows::ffi::OsStrExt as _;
        let dir = temp_unico("bk-no-utf16");
        // El backup guarda el valor COMPLETO del registro (ruta entera), no el
        // nombre suelto: por eso la copia cruda incluye el directorio.
        let mut crudo: Vec<u16> = dir.as_os_str().encode_wide().collect();
        crudo.push(b'\\' as u16);
        crudo.extend("raro-".encode_utf16());
        crudo.push(0xD800);
        crudo.extend("x.cur".encode_utf16());
        let path = PathBuf::from(OsString::from_wide(&crudo));
        let creado = std::fs::write(&path, b"x").is_ok();
        let mut b = backup_por_defecto();
        b.values
            .insert("Arrow".into(), path.to_string_lossy().to_string());
        b.values_raw.insert("Arrow".into(), crudo);
        let missing = backup_missing_files(&b);
        if creado {
            assert!(missing.is_empty(), "el path crudo existe: {missing:?}");
            assert_eq!(restore_plan(Some(&b), false), RestorePlan::Completo);
        } else {
            // Un FS que no acepta nombres raros: al menos el lossy tampoco existe.
            assert!(!missing.is_empty());
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restauracion_parcial_conserva_la_copia_cruda_del_valor_actual() {
        // BE-24: en el restore parcial los roles sin archivo se reescriben con el
        // valor actual del registro; si ese valor no es UTF-16 válido hay que
        // conservar su copia cruda para no reponerlo cambiado.
        let dir = temp_unico("parcial-crudo");
        let mut b = backup_por_defecto();
        b.values.insert(
            "Help".into(),
            dir.join("no-existe.cur").to_string_lossy().to_string(),
        );
        let lossy = String::from_utf16_lossy(&[0xD800, 0x0041]);
        let mut actuales = BTreeMap::new();
        actuales.insert("Help".to_string(), lossy.clone());
        let mut crudos = BTreeMap::new();
        crudos.insert("Help".to_string(), vec![0xD800, 0x0041]);
        let parcial = backup_para_restauracion_parcial(&b, &actuales, &crudos);
        assert_eq!(parcial.values.get("Help"), Some(&lossy));
        assert_eq!(parcial.values_raw.get("Help"), Some(&vec![0xD800, 0x0041]));
        // Un rol que el registro actual ya no tiene se borra también de los crudos.
        let mut b2 = backup_por_defecto();
        b2.values.insert(
            "Help".into(),
            dir.join("no-existe.cur").to_string_lossy().to_string(),
        );
        let parcial2 = backup_para_restauracion_parcial(&b2, &BTreeMap::new(), &crudos);
        assert!(!parcial2.values.contains_key("Help"));
        assert!(!parcial2.values_raw.contains_key("Help"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn solo_se_captura_backup_si_no_hay_uno() {
        // BE-04: un backup viejo no se pisa (es el punto de restauración original).
        assert!(should_capture_backup(false, false));
        assert!(!should_capture_backup(true, false));
        assert!(!should_capture_backup(false, true));
        assert!(!should_capture_backup(true, true));
    }

    #[test]
    fn atomic_write_deja_el_contenido_y_no_deja_temporales() {
        let dir = temp_unico("atomic");
        let path = dir.join("config.json");
        std::fs::write(&path, b"viejo").expect("no pude escribir el archivo previo");
        atomic_write(&path, b"nuevo").expect("atomic_write falló");
        assert_eq!(std::fs::read(&path).expect("no pude leer"), b"nuevo");
        let temporales: Vec<String> = std::fs::read_dir(&dir)
            .expect("no pude listar el temp dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_lowercase())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(temporales.is_empty(), "quedaron temporales: {temporales:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;
    use crate::curwriter::CurError;

    #[test]
    fn extension_permitida_solo_cur_y_ani() {
        assert!(import_extension_allowed(Path::new("guante.cur")));
        assert!(import_extension_allowed(Path::new("guante.ani")));
        assert!(import_extension_allowed(Path::new("C:\\x\\GLOBO.ANI")));
        assert!(import_extension_allowed(Path::new("C:\\x\\Flecha.Cur")));
        assert!(!import_extension_allowed(Path::new("guante.png")));
        assert!(!import_extension_allowed(Path::new("guante")));
        assert!(!import_extension_allowed(Path::new("guante.cur.txt")));
        assert_eq!(import_extension(Path::new("guante.CUR")), "cur");
        assert_eq!(import_extension(Path::new("guante")), "");
    }

    #[test]
    fn el_nombre_en_la_ui_nunca_es_la_ruta() {
        assert_eq!(
            import_file_name(Path::new("C:\\Users\\jjmil\\Cursors\\guante.cur")),
            "guante.cur"
        );
        assert_eq!(import_file_name(Path::new("/tmp/guante.ani")), "guante.ani");
        assert_eq!(import_file_name(Path::new("")), "el archivo");
    }

    #[test]
    fn tamano_se_redondea_para_arriba_y_usa_el_copy() {
        // 8 MB + 1 byte: el redondeo nunca muestra "8.0 MB" (parecería falso).
        assert_eq!(import_mb_arriba(MAX_IMPORT_BYTES + 1), 8.1);
        assert_eq!(
            import_msg_too_big("guante.cur", MAX_IMPORT_BYTES + 1),
            "No se importó: guante.cur pesa 8.1 MB; el máximo es 8 MB."
        );
        assert_eq!(
            import_msg_too_big("guante.ani", 12 * 1024 * 1024),
            "No se importó: guante.ani pesa 12.0 MB; el máximo es 8 MB."
        );
    }

    #[test]
    fn import_ok_usa_cuadros_y_el_nombre_del_archivo() {
        assert_eq!(
            import_msg_ok("guante.cur", 6),
            "Importado: guante.cur (6 cuadros). Ya aparece en la lista: elegí el rol y aplicalo."
        );
        assert_eq!(
            import_msg_ok("guante.cur", 1),
            "Importado: guante.cur (1 cuadro). Ya aparece en la lista: elegí el rol y aplicalo."
        );
    }

    #[test]
    fn errores_usan_el_copy_del_spec() {
        assert_eq!(
            import_msg_too_many_frames("guante.ani", 300),
            "No se importó: guante.ani tiene 300 cuadros; el máximo es 240."
        );
        // U+00D7 en las dimensiones.
        assert_eq!(
            import_msg_bad_dimensions("guante.cur", 512, 512),
            "No se importó: guante.cur tiene un cuadro de 512×512; el máximo es 256×256."
        );
        assert_eq!(
            import_msg_invalid_cursor("guante.cur"),
            "No se importó: guante.cur no es un cursor válido (.cur o .ani)."
        );
        assert_eq!(
            import_msg_wrong_extension("png"),
            "Ese archivo es .png. Solo puedo importar cursores .cur o .ani."
        );
        assert_eq!(
            import_msg_wrong_extension(""),
            "Ese archivo no tiene extensión. Solo puedo importar cursores .cur o .ani."
        );
    }

    #[test]
    fn validacion_be09_elige_el_copy_segun_el_error() {
        assert_eq!(
            import_validacion_copia(
                "guante.ani",
                &CurError::TooManyFrames {
                    count: 300,
                    max: curwriter::MAX_FRAMES,
                }
            ),
            "No se importó: guante.ani tiene 300 cuadros; el máximo es 240."
        );
        assert_eq!(
            import_validacion_copia(
                "guante.cur",
                &CurError::BadDimensions {
                    index: 0,
                    width: 512,
                    height: 512,
                    reason: "de prueba",
                }
            ),
            "No se importó: guante.cur tiene un cuadro de 512×512; el máximo es 256×256."
        );
        assert_eq!(
            import_validacion_copia(
                "guante.cur",
                &CurError::DimensionMismatch {
                    index: 0,
                    directory: (0, 0),
                    dib: (512, 512),
                }
            ),
            "No se importó: guante.cur tiene un cuadro de 512×512; el máximo es 256×256."
        );
        // Cualquier otro error estructural cae en el copy genérico.
        assert_eq!(
            import_validacion_copia(
                "guante.cur",
                &CurError::Truncated {
                    what: "ICONDIR",
                    offset: 0,
                    needed: 6,
                    available: 2,
                }
            ),
            "No se importó: guante.cur no es un cursor válido (.cur o .ani)."
        );
    }

    #[test]
    fn limites_coinciden_con_el_copy() {
        assert_eq!(MAX_IMPORT_FRAMES, 240, "el copy dice 240 cuadros");
        assert_eq!(MAX_IMPORT_DIMENSION, 256, "el copy dice 256×256");
        assert_eq!(MAX_IMPORT_BYTES / (1024 * 1024), 8, "el copy dice 8 MB");
    }

    #[test]
    fn el_dialogo_nativo_no_se_abre_en_modo_screenshot() {
        // offscreen == true es el modo QA (--screenshot): sin modal nativo.
        assert!(import_dialog_allowed(false));
        assert!(!import_dialog_allowed(true));
    }

    #[test]
    fn overlay_de_drop_usa_el_nombre_y_el_copy() {
        assert_eq!(
            import_msg_drop_hover("guante.cur"),
            "Soltá para importar guante.cur"
        );
    }

    /// .ani sintético mínimo: RIFF ACON + anih + seq + LIST fram con el mismo
    /// icono repetido n veces. Permite armar archivos chicos que declaren
    /// muchos pasos o muchos iconos (el ataque de amplificación de P2-1).
    fn ani_sintetico(icono: &[u8], n_iconos: usize, pasos: usize) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
            out.extend_from_slice(id);
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(body);
            if body.len() % 2 == 1 {
                out.push(0);
            }
        }
        let mut anih = Vec::new();
        for v in [36u32, n_iconos as u32, pasos as u32, 32, 32, 32, 1, 3, 1] {
            anih.extend_from_slice(&v.to_le_bytes());
        }
        let mut seq = Vec::new();
        for _ in 0..pasos {
            seq.extend_from_slice(&0u32.to_le_bytes());
        }
        let mut fram = Vec::new();
        fram.extend_from_slice(b"fram");
        for _ in 0..n_iconos {
            chunk(&mut fram, b"icon", icono);
        }
        let mut body = Vec::new();
        body.extend_from_slice(b"ACON");
        chunk(&mut body, b"anih", &anih);
        chunk(&mut body, b"seq ", &seq);
        chunk(&mut body, b"LIST", &fram);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// Icono de prueba: un .cur 32×32 válido del writer real.
    fn icono_de_prueba() -> Vec<u8> {
        curwriter::build_cur(
            &crate::model::Frame {
                w: 32,
                h: 32,
                px: vec![0u8; 32 * 32 * 4],
            },
            0,
            0,
        )
    }

    #[test]
    fn ani_con_pasos_de_mas_se_rechaza_antes_de_parsear() {
        // El validador acepta hasta MAX_ANI_STEPS (1024) pasos y el import
        // admite 240: un .ani de pocos KB declara 1024 pasos, valida, y
        // parse_cursor clona un Frame por paso del seq (con 256×256 serían
        // ~256 MiB). El gate tiene que verlo en los bytes, antes de parsear.
        let icono = icono_de_prueba();
        let bytes = ani_sintetico(&icono, 1, curwriter::MAX_ANI_STEPS);
        let info = curwriter::validate_ani_bytes(&bytes).expect("el .ani sintético valida");
        assert_eq!(info.steps, curwriter::MAX_ANI_STEPS);
        assert_eq!(info.frames, 1);
        assert_eq!(ani_supera_limites(&info), Some(curwriter::MAX_ANI_STEPS));
        // El pre-chequeo barato de main.rs (curwriter::ani_steps) ve los mismos
        // pasos leyendo sólo el anih, sin validar iconos ni decodificar frames.
        assert_eq!(
            curwriter::ani_steps(&bytes),
            Some(curwriter::MAX_ANI_STEPS),
            "ani_steps tiene que leer nSteps del anih"
        );
        // La amplificación existe si se parsea: 1 icono -> 1024 cuadros.
        let parsed = curwriter::parse_cursor(&bytes).expect("el .ani sintético parsea");
        assert_eq!(parsed.frames.len(), curwriter::MAX_ANI_STEPS);
        assert!(parsed.frames.len() > MAX_IMPORT_FRAMES);
        // El rechazo usa el copy del §5 (cuadros, sin {e}).
        assert_eq!(
            import_msg_too_many_frames("guante.ani", curwriter::MAX_ANI_STEPS),
            "No se importó: guante.ani tiene 1024 cuadros; el máximo es 240."
        );
        // Los iconos también se limitan antes de parsear (241 > 240, pero el
        // validador de curwriter admite hasta 256).
        let muchos = ani_sintetico(&icono, 241, 241);
        let info_muchos =
            curwriter::validate_ani_bytes(&muchos).expect("241 iconos siguen validando");
        assert_eq!(info_muchos.frames, 241);
        assert_eq!(ani_supera_limites(&info_muchos), Some(241));
        // Un .ani sano no se toca.
        let sano = curwriter::build_ani(
            &[crate::model::Frame {
                w: 32,
                h: 32,
                px: vec![0u8; 32 * 32 * 4],
            }],
            &[100],
            0,
            0,
            "sano",
        );
        let info_sana = curwriter::validate_ani_bytes(&sano).expect("el .ani sano valida");
        assert_eq!(ani_supera_limites(&info_sana), None);
        assert_eq!(curwriter::ani_steps(&sano), Some(1));
        // Basura que no es RIFF/ACON: ani_steps no adivina (None) y el gate de
        // .ani no se aplica; lo rechaza el validador normal.
        assert_eq!(curwriter::ani_steps(b"no soy un ani"), None);
    }
}

#[cfg(test)]
mod integracion_v14_tests {
    use super::*;

    /// Directorio temporal único por test (mismo esquema que restore_tests).
    fn temp_dir(nombre: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "wowc-int-{}-{}-{}",
            nombre,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("no pude crear el temp dir");
        dir
    }

    fn frame_cuadrado(lado: u32) -> model::Frame {
        model::Frame {
            w: lado,
            h: lado,
            px: vec![0x80; (lado * lado * 4) as usize],
        }
    }

    fn cur_valido(lado: u32) -> Vec<u8> {
        curwriter::build_cur(&frame_cuadrado(lado), 0, 0)
    }

    fn assert_cerca(actual: f32, esperado: f32, etiqueta: &str) {
        assert!(
            (actual - esperado).abs() < 0.01,
            "{etiqueta}: esperaba {esperado}, obtuve {actual}"
        );
    }

    #[test]
    fn plan_ventana_1920x1040_al_125() {
        let p = plan_ventana((0, 0, 1920, 1040), 120);
        assert_cerca(p.inner[0], 1280.0, "inner_w");
        assert_cerca(p.inner[1], 784.0, "inner_h");
        assert_cerca(p.min[0], 960.0, "min_w");
        assert_cerca(p.min[1], 640.0, "min_h");
        assert_cerca(p.pos[0], 160.0, "pos_x");
        assert_cerca(p.pos[1], 30.0, "pos_y");
    }

    #[test]
    fn plan_ventana_1366x728_al_150_no_pisa_el_techo_con_el_piso() {
        let p = plan_ventana((0, 0, 1366, 728), 144);
        assert_cerca(p.inner[0], 862.6667, "inner_w");
        assert_cerca(p.inner[1], 437.3333, "inner_h");
        // El mínimo nunca es mayor que la ventana: el piso no pisa el techo.
        assert_cerca(p.min[0], 862.6667, "min_w");
        assert_cerca(p.min[1], 437.3333, "min_h");
        assert_cerca(p.pos[0], 36.0, "pos_x");
        assert_cerca(p.pos[1], 36.0, "pos_y");
    }

    #[test]
    fn plan_ventana_2560x1400_al_200() {
        let p = plan_ventana((0, 0, 2560, 1400), 192);
        assert_cerca(p.inner[0], 1232.0, "inner_w");
        assert_cerca(p.inner[1], 652.0, "inner_h");
        assert_cerca(p.min[0], 960.0, "min_w");
        assert_cerca(p.min[1], 640.0, "min_h");
        assert_cerca(p.pos[0], 48.0, "pos_x");
        assert_cerca(p.pos[1], 48.0, "pos_y");
    }

    #[test]
    fn plan_ventana_centra_contra_monitor_negativo() {
        let p = plan_ventana((-1920, 0, 1920, 1040), 120);
        assert_cerca(p.inner[0], 1280.0, "inner_w");
        assert_cerca(p.inner[1], 784.0, "inner_h");
        assert_cerca(p.pos[0], -1760.0, "pos_x");
        assert_cerca(p.pos[1], 30.0, "pos_y");
    }

    #[test]
    fn copy_de_restablecer_rol_es_el_de_la_spec() {
        assert_eq!(
            reset_role_pending_msg("Selección normal"),
            "Selección normal volvió al cursor del pack. Apretá Aplicar."
        );
        assert_eq!(
            reset_role_save_error_msg("Selección normal", "disco lleno"),
            "Selección normal volvió al cursor del pack, pero no pude guardar la config: disco lleno"
        );
    }

    #[test]
    fn copy_de_backup_incompleto_fuera_del_cli_no_nombra_flags() {
        let uno = restore_incomplete_msg(1);
        assert!(uno.contains("le falta 1 archivo"), "{uno}");
        assert!(!uno.contains("--restore"), "{uno}");
        let varios = restore_incomplete_msg(3);
        assert!(varios.contains("faltan 3 archivos"), "{varios}");
        assert!(!varios.contains("--force"), "{varios}");
    }

    #[test]
    fn copy_de_apply_invalido_dice_rol_archivo_y_motivo() {
        let msg = apply_invalid_cursor_msg(
            "Selección normal",
            "normal.cur",
            &curwriter::CurError::Truncated {
                what: "ICONDIR",
                offset: 0,
                needed: 6,
                available: 2,
            },
        );
        assert!(msg.starts_with("No apliqué nada"), "{msg}");
        assert!(msg.contains("Selección normal"), "{msg}");
        assert!(msg.contains("normal.cur"), "{msg}");
        assert!(msg.contains("truncado"), "{msg}");
    }

    #[test]
    fn export_escribe_atomico_y_reemplaza_sin_dejar_temporales() {
        let dir = temp_dir("export-reemplazo");
        let path = dir.join("normal.cur");
        std::fs::write(&path, b"contenido viejo").expect("no pude escribir el viejo");

        let data = cur_valido(32);
        let items = vec![("normal.cur".to_string(), data.clone())];
        let n = export_files(&dir, &items).expect("export debería funcionar");
        assert_eq!(n, 1);
        assert_eq!(std::fs::read(&path).unwrap(), data);

        let temporales: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(temporales.is_empty(), "quedaron temporales: {temporales:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_valida_todo_antes_de_escribir_ni_crear_carpeta() {
        let base = temp_dir("export-invalido");
        let dir = base.join("salida");
        let items = vec![
            ("bueno.cur".to_string(), cur_valido(32)),
            ("malo.cur".to_string(), b"no soy un cursor".to_vec()),
        ];
        let err = export_files(&dir, &items).expect_err("el cursor inválido debe fallar");
        assert!(err.contains("malo.cur"), "{err}");
        assert!(err.contains("cursor inválido"), "{err}");
        assert!(
            !dir.exists(),
            "no se debe crear la carpeta si algo no valida"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn export_fallido_no_pisa_el_archivo_existente() {
        let dir = temp_dir("export-sin-pisar");
        let path = dir.join("normal.cur");
        std::fs::write(&path, b"bueno anterior").expect("no pude escribir el anterior");
        let items = vec![
            ("normal.cur".to_string(), cur_valido(32)),
            ("roto.cur".to_string(), b"roto".to_vec()),
        ];
        assert!(export_files(&dir, &items).is_err());
        // Se validó antes de escribir: el archivo previo sigue intacto.
        assert_eq!(std::fs::read(&path).unwrap(), b"bueno anterior");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
