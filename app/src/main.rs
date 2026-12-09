// W// WoW Cursors - app de escritorio (Rust + egui)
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

const REPO: &str = "jjmilano/wow-cursors";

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
fn compute_installed(lib: &Library, cfg: &Config) -> Installed {
    let cur = winsys::read_current();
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
    out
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
fn rollback_files(originals: &[(PathBuf, Option<Vec<u8>>)]) {
    for (path, old) in originals {
        match old {
            Some(bytes) => {
                let _ = std::fs::write(path, bytes);
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// La ultima version publicada en GitHub, tolerando JSON pretty o compacto.
fn parse_latest_tag(body: &str) -> Result<String, String> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) {
            if !tag.is_empty() {
                return Ok(tag.to_string());
            }
        }
    }
    for pat in ["\"tag_name\":\"", "\"tag_name\": \""] {
        if let Some(i) = body.find(pat) {
            let rest = &body[i + pat.len()..];
            if let Some(j) = rest.find('"') {
                let tag = &rest[..j];
                if !tag.is_empty() {
                    return Ok(tag.to_string());
                }
            }
        }
    }
    Err("no encontré la última versión".to_string())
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
        if app.cfg.check_updates {
            app.start_update_check();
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
        let installed = compute_installed(&lib, &cfg);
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
        let installed = compute_installed(&self.lib, &self.cfg);
        self.installed = installed;
    }

    /// Carga todos los frames de todos los roles, o devuelve la lista de errores.
    fn load_all(&self) -> Result<Vec<(model::RoleDef, Entry, Vec<Frame>)>, Vec<String>> {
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
        // 2) Escribir los nuevos sin borrar los viejos; guardamos los bytes
        //    anteriores para poder volver atras si algo falla.
        let mut originals: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        let mut errs: Vec<String> = Vec::new();
        for (_, name, data) in &planned {
            let path = dir.join(name);
            let old = if path.exists() {
                std::fs::read(&path).ok()
            } else {
                None
            };
            originals.push((path.clone(), old));
            if let Err(e) = std::fs::write(&path, data) {
                errs.push(format!("{}: {}", path.display(), e));
            }
        }
        if !errs.is_empty() {
            rollback_files(&originals);
            self.status = format!("Aplicación cancelada: {}", errs.join("; "));
            self.status_kind = Status::Err;
            return;
        }
        // 3) Backup del esquema previo y config guardada ANTES de escribir el registro.
        if self.cfg.backup.is_none() {
            self.cfg.backup = winsys::backup_candidate();
        }
        if let Err(e) = assets::try_save_config(&self.cfg) {
            rollback_files(&originals);
            self.status = format!("No apliqué nada: no pude guardar la config ({}).", e);
            self.status_kind = Status::Err;
            return;
        }
        // 4) Registro. Si Windows no lo acepta, los cursores viejos siguen intactos.
        if let Err(e) = winsys::write_scheme(&paths) {
            rollback_files(&originals);
            self.status = format!(
                "No apliqué nada: Windows no aceptó el registro ({}). Tus cursores anteriores siguen intactos.",
                e
            );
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

    /// "Restaurar Windows" desde la UI: si no hay backup y el esquema activo es el
    /// nuestro, pide confirmacion (antes borraba el esquema sin avisar).
    fn request_restore(&mut self) {
        if self.cfg.backup.is_some() {
            self.do_restore_now();
            return;
        }
        if !self.our_scheme_active() {
            self.status =
                "No hay nada que restaurar: la app no aplicó ningún esquema todavía.".to_string();
            self.status_kind = Status::Idle;
            return;
        }
        self.confirm_restore = true;
        self.status = "Restaurar Windows sin backup deja los punteros por defecto: confirmá abajo."
            .to_string();
        self.status_kind = Status::Idle;
    }

    fn our_scheme_active(&self) -> bool {
        self.cfg.last_applied == winsys::SCHEME_NAME
            || winsys::read_current().default_name == winsys::SCHEME_NAME
    }

    fn do_restore_now(&mut self) {
        let res = match self.cfg.backup.clone() {
            Some(b) => winsys::restore_backup(&b),
            None => winsys::clear_scheme(),
        };
        match res {
            Ok(_) => {
                let ok = winsys::apply();
                self.cfg.last_applied.clear();
                if let Err(e) = assets::try_save_config(&self.cfg) {
                    self.status = format!("Restaurado, pero no pude guardar la config: {}", e);
                    self.status_kind = Status::Err;
                    return;
                }
                self.refresh_installed();
                self.status = if ok {
                    if self.cfg.backup.is_some() {
                        "Restaurado a tu esquema anterior.".to_string()
                    } else {
                        "Restaurado a los cursores de Windows.".to_string()
                    }
                } else {
                    "Restaurado en el registro (Windows no recargó los cursores).".to_string()
                };
                self.status_kind = if ok { Status::Ok } else { Status::Err };
            }
            Err(e) => {
                self.status = format!("Error: {}", e);
                self.status_kind = Status::Err;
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
        let cur = winsys::read_current();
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
            Ok(_) => {
                self.cfg.autostart = enabled;
                assets::save_config(&self.cfg);
                self.status = if enabled {
                    "Reaplicaré tu esquema al iniciar sesión.".to_string()
                } else {
                    "No reaplicaré más al iniciar sesión.".to_string()
                };
                self.status_kind = Status::Ok;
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
            assets::save_config(&self.cfg);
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
        assets::save_config(&self.cfg);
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
    }

    /// Importa un .cur/.ani del usuario y lo deja elegible en "Dibujados".
    fn import_path(&mut self, path: &Path) {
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
        assets::save_config(&self.cfg);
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
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut cmd = std::process::Command::new("curl.exe");
            cmd.args([
                "-s",
                "-m",
                "8",
                "-H",
                "User-Agent: wow-cursors",
                &format!("https://api.github.com/repos/{}/releases/latest", REPO),
            ]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let res = match cmd.output() {
                Ok(o) => parse_latest_tag(&String::from_utf8_lossy(&o.stdout)),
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
        let outcome = self.update_rx.as_ref().map(|rx| rx.try_recv());
        let Some(outcome) = outcome else { return };
        match outcome {
            Ok(Ok(tag)) => {
                let cur = format!("v{}", env!("CARGO_PKG_VERSION"));
                if version_is_newer(&tag, &cur) {
                    self.update_available = Some(tag.clone());
                    self.status = format!("Hay una versión nueva: {} (tenés {}).", tag, cur);
                } else {
                    self.update_available = None;
                    self.status = format!("Estás al día ({}).", cur);
                }
                self.status_kind = Status::Ok;
                self.update_rx = None;
            }
            Ok(Err(e)) => {
                self.status = format!("No pude chequear actualizaciones: {}", e);
                self.status_kind = Status::Idle;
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

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = run_cli(&args) {
        std::process::exit(code);
    }

    // Modo GUI: si se abrio desde el Explorador, ocultar la consola que Windows
    // le asigna a un .exe de subsystem consola.
    winsys::hide_console_if_gui();

    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 640.0])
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
            let mut app = App::build_app();
            if !integrity_errors(&app.lib).is_empty() {
                eprintln!("AVISO: la librería tiene problemas; igual muestro lo que hay.");
            }
            app.refresh_installed();
            println!("{:<12} {:<26} {}", "ROL", "CURSOR ASIGNADO", "ESTADO");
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
            println!("  --apply              aplica la configuración actual");
            println!("  --restore [--force]  vuelve a tu esquema de Windows");
            println!("  --list               muestra rol -> cursor asignado y estado");
            println!("  --export <carpeta>   escribe los .cur/.ani sin tocar el registro");
            println!("  --version            muestra la versión");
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
