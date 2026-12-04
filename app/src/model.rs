use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    #[allow(dead_code)] // versionado del JSON: se valida al leerlo, no se usa en la UI
    pub version: u32,
    pub name: String,
    pub roles: Vec<RoleDef>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoleDef {
    pub id: String,
    pub label: String,
    pub why: String,
    pub default: String,
    /// Cursores recomendados para este rol, en orden (el primero suele ser el default).
    #[serde(default)]
    pub recs: Vec<String>,
    #[allow(dead_code)] // agrupacion del rol: la usa el JSON, la UI agrupa por entrada
    pub group: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub desc: String,
    pub group: String,
    pub hotspot: [i32; 2],
    pub frames: Vec<String>,
    pub delay: u32,
    pub animated: bool,
    pub nframes: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub assign: BTreeMap<String, String>,
    #[serde(default)]
    pub last_applied: String,
}

pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Ok,
    Err,
}

impl Default for Status {
    fn default() -> Self {
        Status::Idle
    }
}
