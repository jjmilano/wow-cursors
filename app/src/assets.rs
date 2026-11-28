//! Carga de la libreria de arte (assets/library.json + PNGs) y texturas.

use crate::model::{Config, Entry, Frame, Library};
use std::path::{Path, PathBuf};

pub fn asset_root() -> PathBuf {
    // 1) junto al .exe   2) carpeta del proyecto (cargo run)   3) cwd
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join("assets"), dir.join("..").join("assets")] {
                if cand.join("library.json").exists() { return cand; }
            }
        }
    }
    if let Some(m) = option_env!("CARGO_MANIFEST_DIR") {
        let p = Path::new(m).join("assets");
        if p.join("library.json").exists() { return p; }
    }
    PathBuf::from("assets")
}

pub fn load_library() -> Result<Library, String> {
    let path = asset_root().join("library.json");
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("No pude leer {}: {}", path.display(), e))?;
    serde_json::from_str(&raw).map_err(|e| format!("library.json invalido: {}", e))
}

pub fn load_frame(roots: &Path, rel: &str) -> Result<Frame, String> {
    let p = roots.join(rel);
    let img = image::open(&p).map_err(|e| format!("{}: {}", p.display(), e))?.to_rgba8();
    Ok(Frame { w: img.width(), h: img.height(), px: img.into_raw() })
}

pub fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    base.join("WoWCursors").join("config.json")
}

pub fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &Config) {
    let p = config_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    if let Ok(s) = serde_json::to_string_pretty(cfg) { let _ = std::fs::write(p, s); }
}

pub fn find<'a>(lib: &'a Library, id: &str) -> Option<&'a Entry> {
    lib.entries.iter().find(|e| e.id == id)
}
