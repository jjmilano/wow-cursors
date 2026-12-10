//! Carga de la libreria de arte (assets/library.json + PNGs) y texturas.
//! La libreria se puede usar desde disco (junto al .exe, para poder actualizar
//! arte sin recompilar) o embebida en el binario (asi el .exe funciona solo).

use crate::model::{Entry, Frame, Library};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

static EMBEDDED_LIBRARY: &str = include_str!("../assets/library.json");
static EMBEDDED_FRAMES: include_dir::Dir<'_> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/assets/frames");

pub fn asset_root() -> PathBuf {
    // 1) junto al .exe   2) carpeta del proyecto (cargo run)   3) cwd
    if let Ok(exe) = std::env::current_exe() {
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
    let path = asset_root().join("library.json");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        match serde_json::from_str::<Library>(&raw) {
            Ok(lib) => return (lib, None),
            Err(e) => {
                let note = format!(
                    "{} no es una libreria valida ({}); uso la embebida",
                    path.display(),
                    e
                );
                return match embedded_library() {
                    Ok(lib) => (lib, Some(note)),
                    Err(e2) => (empty_library(&e2), Some(e2)),
                };
            }
        }
    }
    match embedded_library() {
        Ok(lib) => (lib, None),
        Err(e) => (empty_library(&e), Some(e)),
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

fn decode_png_bytes(bytes: &[u8], what: &str) -> Result<Frame, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("{}: {}", what, e))?
        .to_rgba8();
    Ok(Frame {
        w: img.width(),
        h: img.height(),
        px: img.into_raw(),
    })
}

pub fn load_frame(roots: &Path, rel: &str) -> Result<Frame, String> {
    let p = roots.join(rel);
    if p.exists() {
        let img = image::open(&p)
            .map_err(|e| format!("{}: {}", p.display(), e))?
            .to_rgba8();
        return Ok(Frame {
            w: img.width(),
            h: img.height(),
            px: img.into_raw(),
        });
    }
    if let Some(rest) = rel.strip_prefix("frames/") {
        if let Some(f) = EMBEDDED_FRAMES.get_file(rest) {
            return decode_png_bytes(f.contents(), rest);
        }
    }
    if let Some(rest) = rel.strip_prefix("user/") {
        let up = user_frames_dir().join(rest);
        if up.exists() {
            let img = image::open(&up)
                .map_err(|e| format!("{}: {}", up.display(), e))?
                .to_rgba8();
            return Ok(Frame {
                w: img.width(),
                h: img.height(),
                px: img.into_raw(),
            });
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

pub fn load_config() -> crate::model::Config {
    let p = config_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| {
            // No pisar en silencio una config truncada: la guardamos al lado y arrancamos limpio.
            let _ = std::fs::rename(&p, p.with_extension("json.bad"));
            crate::model::Config::default()
        }),
        Err(_) => crate::model::Config::default(),
    }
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

fn save_config_inner(cfg: &crate::model::Config, keep_disk_backup: bool) -> Result<(), String> {
    let p = config_path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("no pude crear {}: {}", d.display(), e))?;
    }
    let mut to_write = cfg.clone();
    if to_write.backup.is_none() && keep_disk_backup {
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(disk) = serde_json::from_str::<crate::model::Config>(&raw) {
                if disk.backup.is_some() {
                    to_write.backup = disk.backup;
                }
            }
        }
    }
    let json = serde_json::to_string_pretty(&to_write).map_err(|e| e.to_string())?;
    let tmp = save_tmp_path(&p);
    std::fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("no pude escribir {}: {}", tmp.display(), e))?;
    if let Err(e) = std::fs::rename(&tmp, &p) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("no pude reemplazar {}: {}", p.display(), e));
    }
    Ok(())
}

/// Guarda config.json de forma atomica (tmp + rename) y devuelve el error si no pudo.
/// Nunca borra un backup existente en disco: una instancia con backup viejo en
/// memoria (o sin backup) no puede dejar sin backup a la app.
pub fn try_save_config(cfg: &crate::model::Config) -> Result<(), String> {
    save_config_inner(cfg, true)
}

/// Igual que try_save_config pero SI permite persistir backup=None. La usa solo
/// "Restaurar Windows": ahi el backup se consumio y hay que borrarlo del disco.
pub fn try_save_config_clearing_backup(cfg: &crate::model::Config) -> Result<(), String> {
    save_config_inner(cfg, false)
}

pub fn save_config(cfg: &crate::model::Config) {
    if let Err(e) = try_save_config(cfg) {
        eprintln!("No pude guardar la configuracion: {}", e);
    }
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

pub fn write_png_frame(frame: &Frame, path: &Path) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let buf = image::RgbaImage::from_raw(frame.w, frame.h, frame.px.clone())
        .ok_or_else(|| "tamano de frame invalido".to_string())?;
    buf.save(path)
        .map_err(|e| format!("{}: {}", path.display(), e))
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
}
