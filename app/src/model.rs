use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Versión de esquema de `config.json` que entiende esta build (BE-22).
/// 1 = configs viejas sin el campo; 2 = agrega `schema_version`.
pub const CURRENT_SCHEMA_VERSION: u32 = 2;

fn default_dim() -> u32 {
    32
}

fn default_true() -> bool {
    true
}

/// Una config vieja no traía `schema_version`: se asume el esquema 1 y
/// `Config::migrate` la sube al actual agregando defaults, sin borrar nada.
fn default_schema_version() -> u32 {
    1
}

fn default_hotspot() -> [i32; 2] {
    [0, 0]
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

/// Un cursor (de la librería o importado por el usuario).
///
/// Política de compatibilidad (BE-03): todos los campos tienen default, así una
/// entrada a la que le falta un campo (por ejemplo una config escrita por una
/// versión anterior) degrada ELLA sola en vez de tirar el archivo entero y
/// perder el backup. La normalización posterior vive en `assets::load_config`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub group: String,
    #[serde(default = "default_hotspot")]
    pub hotspot: [i32; 2],
    #[serde(default)]
    pub frames: Vec<String>,
    #[serde(default)]
    pub delay: u32,
    /// Delay por frame en ms. Vacio = usar `delay` para todos (compat con library.json).
    #[serde(default)]
    pub delays: Vec<u32>,
    #[serde(default)]
    pub animated: bool,
    #[serde(default)]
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
    /// Copia cruda (unidades UTF-16, sin el NUL final) de los valores del registro
    /// que NO son UTF-16 válidos (un unpaired surrogate): `values` los guarda con
    /// U+FFFD y sin esta copia Restaurar los repondría cambiados (BE-24). Sólo se
    /// llenan esos roles, así que un backup con rutas normales sigue teniendo el
    /// mismo JSON que antes (campo omitido si está vacío). Ausente en configs
    /// viejas: ese caso se restaura con `values` como siempre.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values_raw: BTreeMap<String, Vec<u16>>,
    /// Igual que `values_raw` pero para el nombre del esquema (valor por defecto
    /// de la key). Ausente cuando es UTF-16 válido (o en backups viejos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_name_raw: Option<Vec<u16>>,
    /// Fecha en que se capturó el backup (ISO-8601 UTC, ej. `2026-12-09T22:15:00Z`).
    /// Ausente en configs viejas: en ese caso se conserva y no se recaptura.
    #[serde(default)]
    pub captured_at: Option<String>,
}

/// Default de un backup vacío: lo usan los tests y el update de struct de los
/// fixtures que sólo fijan algunos campos (BE-24).
impl Default for Backup {
    fn default() -> Self {
        Backup {
            default_name: String::new(),
            values: BTreeMap::new(),
            values_raw: BTreeMap::new(),
            default_name_raw: None,
            captured_at: None,
        }
    }
}

/// Configuración persistida en `%APPDATA%\WoWCursors\config.json`.
///
/// Política de compatibilidad (BE-03/BE-22):
/// - todos los campos conocidos tienen default y `serde` ignora los desconocidos,
///   así que un JSON parcial o de otra versión no pierde backup/assign/last_applied;
/// - si el parseo tipado falla igual, `assets::load_config` rescata los campos
///   válidos uno por uno en vez de quedarse con `Config::default()`;
/// - `schema_version` permite migrar de forma no destructiva (sólo agrega defaults).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Versión del esquema de este archivo (BE-22). Las configs viejas no lo
    /// traían: se leen como esquema 1 y `migrate` las sube sin borrar datos.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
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

impl Default for Config {
    /// Un config armado en memoria (no leído de disco) ya nace en el esquema
    /// actual: si se guarda, no se persiste un `schema_version: 0` que no existe.
    fn default() -> Self {
        Config {
            schema_version: CURRENT_SCHEMA_VERSION,
            assign: BTreeMap::new(),
            last_applied: String::new(),
            backup: None,
            autostart: false,
            check_updates: true,
            custom_entries: Vec::new(),
        }
    }
}

impl Config {
    /// Migración no destructiva entre esquemas (BE-22): subir de versión sólo
    /// agrega defaults, nunca descarta campos. Una config escrita por una
    /// versión futura se conserva como está y se lee con tolerancia (preferimos
    /// no degradar el archivo que pisa la versión nueva cuando lo abra).
    pub fn migrate(mut self) -> Self {
        if self.schema_version < CURRENT_SCHEMA_VERSION {
            self.schema_version = CURRENT_SCHEMA_VERSION;
        }
        self
    }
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
