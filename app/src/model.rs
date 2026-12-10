use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_dim() -> u32 {
    32
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    #[allow(dead_code)] // versionado del JSON: se valida al leerlo, no se usa en la UI
    pub version: u32,
    #[allow(dead_code)] // nombre del pack: se muestra en la UI desde una constante
    pub name: String,
    pub roles: Vec<RoleDef>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub presets: Vec<PresetDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PresetDef {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub assign: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoleDef {
    pub id: String,
    /// Nombre oficial en inglés (el que usa Windows y el que buscan los usuarios).
    pub label: String,
    /// Nombre del rol en español de Windows: es el que muestra la UI.
    /// Ausente en JSON viejos; en ese caso la UI cae a `label`.
    #[serde(default)]
    pub label_es: Option<String>,
    pub why: String,
    pub default: String,
    /// Cursores recomendados para este rol, en orden (el primero suele ser el default).
    #[serde(default)]
    pub recs: Vec<String>,
    #[allow(dead_code)] // agrupacion del rol: la usa el JSON, la UI agrupa por entrada
    pub group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub desc: String,
    pub group: String,
    pub hotspot: [i32; 2],
    pub frames: Vec<String>,
    pub delay: u32,
    /// Delay por frame en ms. Vacio = usar `delay` para todos (compat con library.json).
    #[serde(default)]
    pub delays: Vec<u32>,
    pub animated: bool,
    pub nframes: usize,
    #[serde(default = "default_dim")]
    pub width: u32,
    #[serde(default = "default_dim")]
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub default_name: String,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// Fecha en que se capturó el backup (ISO-8601 UTC, ej. `2026-12-09T22:15:00Z`).
    /// Ausente en configs viejas: en ese caso se conserva y no se recaptura.
    #[serde(default)]
    pub captured_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub assign: BTreeMap<String, String>,
    #[serde(default)]
    pub last_applied: String,
    /// Esquema que habia antes de aplicar WoW la primera vez (para Restaurar).
    #[serde(default)]
    pub backup: Option<Backup>,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// Cursores importados por el usuario (frames en la carpeta de usuario).
    #[serde(default)]
    pub custom_entries: Vec<Entry>,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Ok,
    Err,
}
