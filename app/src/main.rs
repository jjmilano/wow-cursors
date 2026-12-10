// WoW Cursors - app de escritorio (Rust + egui)
// Elegí un cursor para cada rol de Windows, mirá cómo se ve y aplicalo con un clic.

mod assets;
mod curwriter;
mod model;
mod theme;
mod ui;
mod winsys;

use eframe::egui;
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use model::{Config, Entry, Frame, Library, PresetDef, Status};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const REPO: &str = "jjmilano/wow-cursors";

/// Límites del import de .cur/.ani: un archivo enorme o con cientos de frames
/// podía dejar la app sin memoria y llenar la carpeta de usuario de basura.
const MAX_IMPORT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_IMPORT_FRAMES: usize = 240;
const MAX_IMPORT_PIXELS: usize = 4_000_000;
/// Un backup con más de estos días se considera viejo: si el usuario no tiene
/// aplicado nuestro esquema, se recaptura al arrancar.
const BACKUP_MAX_AGE_DAYS: i64 = 30;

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
        errs.push("la librería no tiene ningún rol".to_string());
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
            errs.push(format!("falta el rol {} en la librería", id));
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

/// Escribe un archivo de forma atómica: tmp único en el mismo directorio + rename.
/// Un corte de luz a mitad de escritura deja el archivo viejo intacto, no uno a medias.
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
    std::fs::write(&tmp, bytes)
        .map_err(|e| format!("no pude escribir {}: {}", tmp.display(), e))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude reemplazar {}: {}", path.display(), e));
    }
    Ok(())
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

        let mut app = App::build_app();
        app.ctx = Some(cc.egui_ctx.clone());
        if app.warnings.is_empty() {
            app.status = "Listo. Elegí un rol a la izquierda y un cursor a la derecha.".to_string();
        } else {
            app.status = format!(
                "Listo, con avisos en la librería: {}",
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
        let stale = cfg
            .backup
            .as_ref()
            .is_some_and(|b| winsys::backup_is_stale(b, BACKUP_MAX_AGE_DAYS));
        if !ours && (cfg.backup.is_none() || stale) {
            match winsys::backup_candidate() {
                Ok(Some(b)) => cfg.backup = Some(b),
                Ok(None) => {}
                Err(e) => warnings.push(format!(
                    "no pude guardar el backup de tus cursores actuales: {}",
                    e
                )),
            }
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
                "No apliqué nada: la librería no es válida ({}).",
                problems.join("; ")
            );
            self.status_kind = Status::Err;
            return;
        }
        let dir = winsys::cursors_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.status = format!("No pude crear {}: {}", dir.display(), e);
            self.status_kind = Status::Err;
            return;
        }
        let loaded = match self.load_all() {
            Ok(l) => l,
            Err(errs) => {
                self.status = format!(
                    "No apliqué nada ({} problema(s)): {}",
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
        let paths: Vec<(String, String)> = planned
            .iter()
            .map(|(role, name, _)| (role.clone(), dir.join(name).to_string_lossy().to_string()))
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
                        self.status = format!(
                            "No apliqué nada: no pude leer el cursor actual {} ({}).",
                            path.display(),
                            e
                        );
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
                    "Aplicación cancelada: {}. No quedó nada a medias.",
                    errs.join("; ")
                )
            } else {
                format!(
                    "Error al aplicar: {}. Además no pude restaurar {} archivo(s): {}.",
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
                        "No apliqué nada: no pude guardar el backup de tus cursores actuales ({}).{}",
                        e,
                        if rerrs.is_empty() {
                            String::new()
                        } else {
                            format!(" Además no pude restaurar: {}.", rerrs.join("; "))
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
                "No apliqué nada: no pude guardar la config ({}).{}",
                e,
                if rerrs.is_empty() {
                    String::new()
                } else {
                    format!(" Además no pude restaurar: {}.", rerrs.join("; "))
                }
            );
            self.status_kind = Status::Err;
            return;
        }
        // 5) Registro. La escritura es transaccional: si Windows no la acepta, el
        //    registro queda como estaba y volvemos atras nuestros archivos.
        if let Err(e) = winsys::write_scheme_tx(&paths) {
            let rerrs = rollback_files(&originals);
            self.status = if rerrs.is_empty() {
                format!(
                    "No apliqué nada: Windows no aceptó el registro ({}). Tus cursores anteriores siguen intactos.",
                    e
                )
            } else {
                format!(
                    "Error: Windows no aceptó el registro ({}); además no pude restaurar {} archivo(s): {}.",
                    e,
                    rerrs.len(),
                    rerrs.join("; ")
                )
            };
            self.status_kind = Status::Err;
            return;
        }
        // 5) Recargar y recién ahora borrar los huérfanos.
        let ok = winsys::apply();
        self.cfg.last_applied = winsys::SCHEME_NAME.to_string();
        if let Err(e) = assets::try_save_config(&self.cfg) {
            errs.push(format!("no pude guardar la config: {}", e));
        }
        let keep: HashSet<String> = paths
            .iter()
            .filter_map(|(_, p)| {
                Path::new(p)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
            })
            .collect();
        let (removed, cerrs) = winsys::cleanup_orphans(&dir, &keep);
        errs.extend(cerrs);
        self.refresh_installed();
        self.status = if ok {
            if removed > 0 {
                format!(
                    "Aplicado: {} cursores. Windows ya los está usando. (Borré {} archivo(s) huérfano(s).)",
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
            "Registro escrito, pero Windows no recargó los cursores (probá cerrar y abrir una app)."
                .to_string()
        };
        self.status_kind = if ok && errs.is_empty() {
            Status::Ok
        } else {
            Status::Err
        };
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

    fn do_restore_now(&mut self) {
        // 1) Apagar autostart primero: si quedara activo, al iniciar sesión se
        //    reaplicaría el esquema que estamos por borrar. Se consulta el
        //    registro además de la config cacheada por si quedó desincronizada.
        if self.cfg.autostart || winsys::autostart_enabled() {
            if let Err(e) = winsys::set_autostart(false) {
                self.status = format!(
                    "No restauré nada: no pude apagar \"Reaplicar al iniciar sesión\" ({}).",
                    e
                );
                self.status_kind = Status::Err;
                return;
            }
            self.cfg.autostart = false;
        }
        // 2) Con backup: validar que esté completo ANTES de tocar el registro.
        let had_backup = self.cfg.backup.is_some();
        let res = match self.cfg.backup.clone() {
            Some(b) => {
                let mut missing: Vec<String> = Vec::new();
                for p in std::iter::once(&b.default_name).chain(b.values.values()) {
                    let p = p.trim();
                    if p.is_empty() {
                        continue;
                    }
                    let expanded = winsys::expand_env_vars(p);
                    let path = Path::new(&expanded);
                    let ok = path.exists()
                        && std::fs::metadata(path)
                            .map(|m| m.len() > 0)
                            .unwrap_or(false);
                    if !ok {
                        missing.push(expanded);
                    }
                }
                if !missing.is_empty() {
                    self.status = format!(
                        "El backup está incompleto: faltan {} archivo(s) ({}). No toqué nada.",
                        missing.len(),
                        missing.join(", ")
                    );
                    self.status_kind = Status::Err;
                    return;
                }
                winsys::restore_backup_tx(&b)
            }
            None => winsys::clear_scheme_tx(),
        };
        match res {
            Ok(()) => {
                let ok = winsys::apply();
                // El backup ya se consumió: lo borramos del disco para que no
                // reaparezca al reabrir la app.
                self.cfg.backup = None;
                self.cfg.last_applied.clear();
                self.refresh_installed();
                if let Err(e) = assets::try_save_config_clearing_backup(&self.cfg) {
                    self.status = format!("Restaurado, pero no pude guardar la config: {}", e);
                    self.status_kind = Status::Err;
                    return;
                }
                self.status = match (ok, had_backup) {
                    (true, true) => "Windows volvió a tus cursores anteriores.".to_string(),
                    (true, false) => "Windows volvió a los punteros por defecto.".to_string(),
                    (false, true) => {
                        "Restaurado en el registro (Windows no recargó los cursores).".to_string()
                    }
                    (false, false) => {
                        "Limpieza hecha, pero Windows no recargó los cursores.".to_string()
                    }
                };
                self.status_kind = if ok { Status::Ok } else { Status::Err };
            }
            Err(e) => {
                self.status = format!("No se pudo restaurar: {}", e);
                self.status_kind = Status::Err;
                self.refresh_installed();
            }
        }
    }

    fn do_repair(&mut self) {
        let problems = integrity_errors(&self.lib);
        if !problems.is_empty() {
            self.status = format!(
                "No reparé nada: la librería no es válida ({}).",
                problems.join("; ")
            );
            self.status_kind = Status::Err;
            return;
        }
        let dir = winsys::cursors_dir();
        let cur = match winsys::read_current() {
            Ok(c) => c,
            Err(e) => {
                self.status = format!("No reparé nada: no pude leer el registro ({}).", e);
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
        let missing: Vec<String> = cur
            .values
            .iter()
            .filter(|(_, v)| !v.is_empty() && !Path::new(v.as_str()).exists())
            .map(|(r, v)| format!("{} -> {}", r, v))
            .collect();
        self.refresh_installed();
        let mut msg = format!("Reparación: borré {} huérfano(s).", removed);
        if !missing.is_empty() {
            msg.push_str(&format!(
                " Faltan {} archivo(s) que el registro apunta: {}",
                missing.len(),
                missing.join("; ")
            ));
        }
        if !errs.is_empty() {
            msg.push_str(&format!(" Avisos: {}", errs.join("; ")));
        }
        self.status = msg;
        self.status_kind = if missing.is_empty() {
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
                    self.status = format!("{} (no pude guardar la config: {})", self.status, e);
                    self.status_kind = Status::Err;
                }
            }
            Err(e) => {
                self.status = format!("No pude cambiar el inicio automático: {}", e);
                self.status_kind = Status::Err;
            }
        }
    }

    fn do_reset_role(&mut self, role_id: &str) {
        let role = self.lib.roles.iter().find(|r| r.id == role_id);
        let def = role.map(|r| r.default.clone());
        let label = role
            .map(|r| r.label.clone())
            .unwrap_or_else(|| role_id.to_string());
        if let Some(d) = def {
            self.cfg.assign.insert(role_id.to_string(), d);
            if let Err(e) = assets::try_save_config(&self.cfg) {
                self.status = format!(
                    "{} volvió a su cursor por defecto, pero no pude guardar la config: {}",
                    label, e
                );
                self.status_kind = Status::Err;
                return;
            }
            if self.pending_count() == 0 {
                self.status.clear();
                self.status_kind = Status::Ok;
            } else {
                self.status = format!("{} volvió a su cursor por defecto. Apretá Aplicar.", label);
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
            self.status = format!("{} No pude guardar la config: {}", self.status, e);
            self.status_kind = Status::Err;
        }
    }

    /// Importa un .cur/.ani del usuario y lo deja elegible en "Dibujados".
    fn import_path(&mut self, path: &Path) {
        match std::fs::metadata(path) {
            Ok(m) if m.len() > MAX_IMPORT_BYTES => {
                self.status = format!(
                    "{} es demasiado grande ({:.1} MB); el máximo es {} MB.",
                    path.display(),
                    m.len() as f64 / (1024.0 * 1024.0),
                    MAX_IMPORT_BYTES / (1024 * 1024)
                );
                self.status_kind = Status::Err;
                return;
            }
            Ok(_) => {}
            Err(e) => {
                self.status = format!("No pude leer {}: {}", path.display(), e);
                self.status_kind = Status::Err;
                return;
            }
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.status = format!("No pude leer {}: {}", path.display(), e);
                self.status_kind = Status::Err;
                return;
            }
        };
        let parsed = match curwriter::parse_cursor(&bytes) {
            Ok(p) => p,
            Err(e) => {
                self.status = format!("{} no es un cursor válido: {}", path.display(), e);
                self.status_kind = Status::Err;
                return;
            }
        };
        // Límites: un archivo manipulado no debe colgar la app ni llenar el disco.
        if parsed.frames.is_empty() {
            self.status = format!("{} no tiene ningún frame.", path.display());
            self.status_kind = Status::Err;
            return;
        }
        if parsed.frames.len() > MAX_IMPORT_FRAMES {
            self.status = format!(
                "{} tiene {} frames; el máximo es {}.",
                path.display(),
                parsed.frames.len(),
                MAX_IMPORT_FRAMES
            );
            self.status_kind = Status::Err;
            return;
        }
        let mut total_px: usize = 0;
        for f in &parsed.frames {
            if f.w == 0 || f.h == 0 || f.w > 256 || f.h > 256 {
                self.status = format!(
                    "{} tiene un frame de {}x{} (máximo 256x256).",
                    path.display(),
                    f.w,
                    f.h
                );
                self.status_kind = Status::Err;
                return;
            }
            let px = (f.w as usize).saturating_mul(f.h as usize);
            if f.px.len() != px.saturating_mul(4) {
                self.status = format!(
                    "{} tiene un frame corrupto ({}x{}, {} bytes).",
                    path.display(),
                    f.w,
                    f.h,
                    f.px.len()
                );
                self.status_kind = Status::Err;
                return;
            }
            total_px = total_px.saturating_add(px);
        }
        if total_px > MAX_IMPORT_PIXELS {
            self.status = format!(
                "{} suma demasiados píxeles ({} > {}).",
                path.display(),
                total_px,
                MAX_IMPORT_PIXELS
            );
            self.status_kind = Status::Err;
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
            if let Err(e) = assets::write_png_frame(f, &abs) {
                for p in &wrote {
                    let _ = std::fs::remove_file(p);
                }
                self.status = format!("No pude guardar los frames: {}", e);
                self.status_kind = Status::Err;
                return;
            }
            wrote.push(abs);
            frames.push(rel);
        }
        let entry = Entry {
            id: id.clone(),
            label: stem,
            desc: format!(
                "Importado de {}",
                path.file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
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
        if let Err(e) = assets::try_save_config(&self.cfg) {
            // Revertir memoria y los PNG ya escritos: importar no puede dejar
            // una entrada fantasma que apunte a frames inexistentes.
            self.cfg.custom_entries.pop();
            self.lib.entries.pop();
            for p in &wrote {
                let _ = std::fs::remove_file(p);
            }
            self.status = format!("No pude guardar la config: {}", e);
            self.status_kind = Status::Err;
            return;
        }
        self.tex.remove(&id);
        self.status = format!(
            "Importado: {} ({} frame(s)). Ya aparece en la lista.",
            id,
            frames.len()
        );
        self.status_kind = Status::Ok;
    }

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let path = f.path();
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if ext == "cur" || ext == "ani" {
                self.import_path(path);
            } else {
                self.status = format!("Solo puedo importar .cur o .ani (esto era .{}).", ext);
                self.status_kind = Status::Err;
            }
        }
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
                        self.status = format!("Hay una versión nueva: {} (tenés {}).", tag, cur);
                        self.status_kind = Status::Ok;
                    }
                } else {
                    self.update_available = None;
                    if !auto {
                        self.status = format!("Estás al día ({}).", cur);
                        self.status_kind = Status::Ok;
                    }
                }
                self.update_rx = None;
            }
            Ok(Err(e)) => {
                if !auto {
                    self.status = format!("No pude chequear actualizaciones: {}", e);
                    self.status_kind = Status::Idle;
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
            ("no instalado", Color32::from_rgb(150, 120, 110))
        }
    }
}

/// --export <dir>: escribe los .cur/.ani de la config actual sin tocar el registro.
fn export_dir(app: &App, dir: &Path) -> Result<usize, String> {
    let loaded = app.load_all().map_err(|e| e.join("; "))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("no pude crear {}: {}", dir.display(), e))?;
    let mut n = 0;
    for (role, entry, frames) in &loaded {
        let (data, _) = App::build_file(entry, frames, &role.id);
        let path = dir.join(assets::cursor_filename(&role.id, entry));
        std::fs::write(&path, data).map_err(|e| format!("{}: {}", path.display(), e))?;
        n += 1;
    }
    Ok(n)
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
    "  --restore [--force]  vuelve a tu esquema de Windows (--force si no hay backup)",
    "  --list               muestra rol -> cursor asignado y estado",
    "  --export <carpeta>   escribe los .cur/.ani sin tocar el registro",
    "  --version            muestra la versión",
    "  --help               muestra esta ayuda",
];

fn print_usage() {
    for line in USAGE {
        println!("{}", line);
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        match run_cli(&args) {
            Some(code) => std::process::exit(code),
            None => {
                // Nunca abrir la GUI por un argumento mal escrito: scripts y
                // lanzadores necesitan un código de salida estable.
                eprintln!("uso: wow-cursors.exe [comando]");
                eprintln!("argumento desconocido: {}", args[0]);
                for line in USAGE {
                    eprintln!("{}", line);
                }
                std::process::exit(2);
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
    let dpi = winsys::system_dpi().max(96) as f32;
    let scale = dpi / 96.0;
    let (work_w, work_h) = winsys::work_area()
        .map(|(w, h)| (w as f32 / scale, h as f32 / scale))
        .unwrap_or((1280.0, 800.0));
    let inner_w = 1280.0_f32.min(work_w - 48.0).max(860.0);
    let inner_h = 800.0_f32.min(work_h - 48.0).max(540.0);
    let min_w = 960.0_f32.min(inner_w).max(860.0);
    let min_h = 640.0_f32.min(inner_h).max(540.0);

    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([inner_w, inner_h])
        .with_min_inner_size([min_w, min_h])
        .with_title("WoW Cursors");
    if let Ok(img) = image::load_from_memory(include_bytes!("../app-icon.png")) {
        let img = img.to_rgba8();
        vb = vb.with_icon(egui::IconData {
            rgba: img.as_raw().clone(),
            width: img.width(),
            height: img.height(),
        });
    }

    let options = eframe::NativeOptions {
        viewport: vb,
        centered: true,
        // La app trae sus propias fuentes (default_fonts); no depender de las
        // del sistema evita diferencias de métricas entre máquinas.
        system_font_fallback: false,
        ..Default::default()
    };
    eframe::run_native(
        "WoW Cursors",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

/// Modo consola. Devuelve None si hay que abrir la GUI.
/// Codigos: 0 ok, 1 error de ejecucion, 2 error de uso/no hay backup.
fn run_cli(args: &[String]) -> Option<i32> {
    let cmd = args.first()?.as_str();
    match cmd {
        "--apply" => {
            let mut app = App::build_app();
            let problems = integrity_errors(&app.lib);
            if !problems.is_empty() {
                eprintln!("ERROR: la librería no es válida: {}", problems.join("; "));
                return Some(1);
            }
            app.do_apply();
            println!("{}", app.status);
            Some(if app.status_kind == Status::Ok { 0 } else { 1 })
        }
        "--restore" => {
            let mut app = App::build_app();
            let force = args.iter().any(|a| a == "--force");
            if app.cfg.backup.is_none() {
                if !app.our_scheme_active() {
                    println!("No hay nada que restaurar: la app no aplicó ningún esquema todavía.");
                    return Some(0);
                }
                if !force {
                    eprintln!(
                        "ERROR: no hay backup del esquema anterior. Si seguís, Windows queda con los punteros por defecto (no se puede deshacer desde la app). Usá --restore --force si es lo que querés."
                    );
                    return Some(2);
                }
            }
            app.do_restore_now();
            println!("{}", app.status);
            Some(if app.status_kind == Status::Ok { 0 } else { 1 })
        }
        "--list" => {
            let app = App::build_app();
            if !integrity_errors(&app.lib).is_empty() {
                eprintln!("AVISO: la librería tiene problemas; igual muestro lo que hay.");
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
                eprintln!("ERROR: la librería no es válida: {}", problems.join("; "));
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
