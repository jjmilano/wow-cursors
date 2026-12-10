//! Registro de Windows + aplicar el esquema de cursores.
//!
//! Lo importante de este modulo es que el registro se toca de forma transaccional:
//! antes de escribir se guarda un snapshot completo de lo que habia (17 valores,
//! nombre del esquema, "Scheme Source" y el registro de esquemas) y si algo falla a
//! mitad de camino se restaura tal cual estaba. Asi un error de Windows no deja al
//! usuario con medio esquema aplicado.

use crate::model::Backup;
use std::collections::{BTreeMap, HashSet};
use std::ffi::{c_void, OsStr, OsString};
use std::io::ErrorKind;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winreg::enums::{
    RegType, HKEY_CURRENT_USER, KEY_ALL_ACCESS, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
};
use winreg::RegKey;
use winreg::RegValue;

pub const KEY: &str = r"Control Panel\Cursors";
pub const SCHEMES: &str = r"Control Panel\Cursors\Schemes";
pub const SCHEME_NAME: &str = "WoW Cursors";
pub const FOLDER: &str = "WoWCursors";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const AUTOSTART_NAME: &str = "WoWCursors";

pub const ORDER: [&str; 17] = [
    "Arrow",
    "Help",
    "AppStarting",
    "Wait",
    "Crosshair",
    "IBeam",
    "NWPen",
    "No",
    "SizeAll",
    "SizeNS",
    "SizeWE",
    "SizeNWSE",
    "SizeNESW",
    "UpArrow",
    "Hand",
    "Person",
    "Pin",
];

fn utf16_bytes(s: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    for u in s.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn set_expand(key: &RegKey, name: &str, value: &str) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: utf16_bytes(value),
            vtype: REG_EXPAND_SZ,
        },
    )
}

/// Igual que set_expand pero desde un OsStr: REG_EXPAND_SZ con los bytes UTF-16
/// exactos, sin pasar por to_string_lossy (BE-24).
fn set_expand_os(key: &RegKey, name: &str, value: &OsStr) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: utf16_bytes_os(value),
            vtype: REG_EXPAND_SZ,
        },
    )
}

fn set_sz(key: &RegKey, name: &str, value: &str) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: utf16_bytes(value),
            vtype: REG_SZ,
        },
    )
}

/// Igual que utf16_bytes pero desde un OsStr: una ruta de Windows no siempre es
/// UTF-8 valido y to_string_lossy la cambia por U+FFFD (BE-24).
fn utf16_bytes_os(s: &OsStr) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    for u in s.encode_wide() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn set_sz_os(key: &RegKey, name: &str, value: &OsStr) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: utf16_bytes_os(value),
            vtype: REG_SZ,
        },
    )
}

/// Bytes de un REG_SZ/REG_EXPAND_SZ a partir de unidades UTF-16 exactas (BE-24):
/// permite reponer un valor leido del registro sin pasar por `str` ni por la
/// conversion lossy que reemplaza un unpaired surrogate por U+FFFD.
fn utf16_bytes_units(units: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(units.len() * 2 + 2);
    for u in units {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn set_expand_bytes(key: &RegKey, name: &str, bytes: Vec<u8>) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes,
            vtype: REG_EXPAND_SZ,
        },
    )
}

fn set_sz_bytes(key: &RegKey, name: &str, bytes: Vec<u8>) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes,
            vtype: REG_SZ,
        },
    )
}

fn set_dword(key: &RegKey, name: &str, value: u32) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: value.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        },
    )
}

/// Borra un valor ignorando que no exista (borrar algo que no esta es un exito).
fn delete_value_if_any(key: &RegKey, name: &str) -> std::io::Result<()> {
    match key.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Nombre del valor para los mensajes: el valor por defecto no tiene nombre.
fn nombre_valor(name: &str) -> &str {
    if name.is_empty() {
        "(predeterminado)"
    } else {
        name
    }
}

/// Nombre legible del tipo de valor del registro, para los avisos de BE-07.
fn tipo_valor(vtype: &RegType) -> &'static str {
    match vtype {
        RegType::REG_NONE => "REG_NONE",
        RegType::REG_SZ => "REG_SZ",
        RegType::REG_EXPAND_SZ => "REG_EXPAND_SZ",
        RegType::REG_BINARY => "REG_BINARY",
        RegType::REG_DWORD => "REG_DWORD",
        RegType::REG_DWORD_BIG_ENDIAN => "REG_DWORD_BIG_ENDIAN",
        RegType::REG_LINK => "REG_LINK",
        RegType::REG_MULTI_SZ => "REG_MULTI_SZ",
        RegType::REG_RESOURCE_LIST => "REG_RESOURCE_LIST",
        RegType::REG_FULL_RESOURCE_DESCRIPTOR => "REG_FULL_RESOURCE_DESCRIPTOR",
        RegType::REG_RESOURCE_REQUIREMENTS_LIST => "REG_RESOURCE_REQUIREMENTS_LIST",
        RegType::REG_QWORD => "REG_QWORD",
    }
}

/// Decodifica un valor REG_SZ/REG_EXPAND_SZ. Cualquier otro tipo es un error
/// recuperable: el que llama lo trata como ausente en vez de tumbar apply/restore
/// (BE-07). Funcion pura sobre el RegValue, testeable sin tocar el registro.
fn decode_string_value(raw: &RegValue) -> Result<String, String> {
    if raw.vtype != REG_SZ && raw.vtype != REG_EXPAND_SZ {
        return Err(format!(
            "tipo de valor inesperado ({}); lo trato como ausente",
            tipo_valor(&raw.vtype)
        ));
    }
    if !raw.bytes.len().is_multiple_of(2) {
        return Err("valor de texto con bytes impares; lo trato como ausente".to_string());
    }
    let (pares, _resto) = raw.bytes.as_chunks::<2>();
    let words: Vec<u16> = pares.iter().map(|b| u16::from_le_bytes(*b)).collect();
    let mut out = String::from_utf16_lossy(&words);
    while out.ends_with('\0') {
        out.pop();
    }
    Ok(out)
}

/// Unidades UTF-16 de un valor de texto, sin el terminador NUL. `None` si no es
/// texto o esta corrupto: mismo criterio tolerante que decode_string_value.
/// Funcion pura sobre el RegValue, testeable sin tocar el registro.
fn raw_string_units(raw: &RegValue) -> Option<Vec<u16>> {
    if raw.vtype != REG_SZ && raw.vtype != REG_EXPAND_SZ {
        return None;
    }
    if !raw.bytes.len().is_multiple_of(2) {
        return None;
    }
    let (pares, _resto) = raw.bytes.as_chunks::<2>();
    let mut units: Vec<u16> = pares.iter().map(|b| u16::from_le_bytes(*b)).collect();
    while units.last() == Some(&0) {
        units.pop();
    }
    Some(units)
}

/// Copia cruda que hace falta guardar en el backup (BE-24): `Some` solo cuando el
/// valor NO es UTF-16 valido (tiene un unpaired surrogate), porque ahi el String
/// del backup lo guarda como U+FFFD y perderia el caracter original. En el caso
/// normal devuelve `None`, asi el JSON del backup no cambia de formato.
fn raw_si_hace_falta(units: &[u16]) -> Option<Vec<u16>> {
    match String::from_utf16(units) {
        Ok(_) => None,
        Err(_) => Some(units.to_vec()),
    }
}

/// Decodifica un REG_DWORD. Igual que decode_string_value: un tipo ajeno es
/// recuperable, no un error fatal (BE-07).
fn decode_dword_value(raw: &RegValue) -> Result<u32, String> {
    if raw.vtype != REG_DWORD {
        return Err(format!(
            "tipo de valor inesperado ({}); lo trato como ausente",
            tipo_valor(&raw.vtype)
        ));
    }
    let bytes: [u8; 4] = raw
        .bytes
        .as_slice()
        .try_into()
        .map_err(|_| "REG_DWORD con tamanio inesperado; lo trato como ausente".to_string())?;
    Ok(u32::from_le_bytes(bytes))
}

/// Lee un valor de texto sin abortar si tiene otro tipo: devuelve (valor, aviso).
/// Solo un error real del registro (acceso, key) se propaga.
fn read_string_lenient(
    key: &RegKey,
    name: &str,
) -> std::io::Result<(Option<String>, Option<String>)> {
    let (value, aviso, _crudo) = read_string_con_crudo(key, name)?;
    Ok((value, aviso))
}

/// (decodificado, aviso, copia cruda si el valor no es UTF-16 valido).
type ValorConCrudo = (Option<String>, Option<String>, Option<Vec<u16>>);

/// Lee un valor de texto y, si no es UTF-16 valido, tambien sus unidades crudas
/// exactas: es lo unico que permite reponerlo despues sin perdida (BE-24).
/// Devuelve (decodificado, aviso, copia cruda si hace falta).
fn read_string_con_crudo(key: &RegKey, name: &str) -> std::io::Result<ValorConCrudo> {
    match key.get_raw_value(name) {
        Ok(raw) => {
            let crudo = raw_string_units(&raw).and_then(|units| raw_si_hace_falta(&units));
            match decode_string_value(&raw) {
                Ok(v) => Ok((Some(v), None, crudo)),
                Err(motivo) => Ok((
                    None,
                    Some(format!("{}: {}", nombre_valor(name), motivo)),
                    None,
                )),
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok((None, None, None)),
        Err(e) => Err(e),
    }
}

/// Version tolerante para los DWORD (hoy: Scheme Source).
fn read_dword_lenient(key: &RegKey, name: &str) -> std::io::Result<(Option<u32>, Option<String>)> {
    match key.get_raw_value(name) {
        Ok(raw) => match decode_dword_value(&raw) {
            Ok(v) => Ok((Some(v), None)),
            Err(motivo) => Ok((None, Some(format!("{}: {}", nombre_valor(name), motivo)))),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok((None, None)),
        Err(e) => Err(e),
    }
}

/// Lee los 17 roles y el nombre del esquema de forma tolerante. Devuelve los
/// valores (None = no existia o no se puede interpretar), la copia cruda de los
/// que no son UTF-16 valido (BE-24) y los avisos para la UI.
type SnapshotValues = (
    BTreeMap<String, Option<String>>,
    Option<String>,
    BTreeMap<String, Vec<u16>>,
    Option<Vec<u16>>,
    Vec<String>,
);

fn read_snapshot_values(key: &RegKey) -> std::io::Result<SnapshotValues> {
    let mut values = BTreeMap::new();
    let mut crudos = BTreeMap::new();
    let mut warnings = Vec::new();
    for role in ORDER {
        let (value, aviso, crudo) = read_string_con_crudo(key, role)?;
        if let Some(aviso) = aviso {
            warnings.push(aviso);
        }
        if let Some(units) = crudo {
            crudos.insert(role.to_string(), units);
        }
        values.insert(role.to_string(), value);
    }
    let (default_name, aviso, crudo_nombre) = read_string_con_crudo(key, "")?;
    if let Some(aviso) = aviso {
        warnings.push(aviso);
    }
    Ok((values, default_name, crudos, crudo_nombre, warnings))
}

/// Esquema vivo en el registro ahora mismo (valores por rol + nombre del esquema).
#[derive(Debug, Clone, Default)]
pub struct CurrentScheme {
    pub default_name: String,
    pub values: BTreeMap<String, String>,
}

/// true si el esquema activo es el que escribe esta app (nombre y archivos propios).
pub fn is_ours(cur: &CurrentScheme) -> bool {
    cur.default_name == SCHEME_NAME
        && cur
            .values
            .values()
            .all(|v| v.is_empty() || v.contains(FOLDER))
}

/// Lee el esquema actual tolerando valores de tipo ajeno (BE-07): un valor que
/// no se puede interpretar se trata como ausente en vez de tumbar apply/restore.
/// Un error real del registro (acceso) NO se disfraza de "no hay nada instalado".
pub fn read_current() -> Result<CurrentScheme, String> {
    read_current_with_warnings().map(|(cur, _avisos)| cur)
}

/// (esquema vivo, copias crudas de los valores no-UTF16 y avisos).
type CurrentParts = (CurrentScheme, BTreeMap<String, Vec<u16>>, Vec<String>);

/// Lee el esquema vivo y sus avisos, mas las copias crudas de los valores que no
/// son UTF-16 valido (BE-24).
fn read_current_parts() -> Result<CurrentParts, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu.open_subkey_with_flags(KEY, KEY_READ) {
        Ok(k) => k,
        // Key inexistente = perfil sin cursores personalizados (BE-26): es el
        // estado por defecto, no un error.
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok((CurrentScheme::default(), BTreeMap::new(), Vec::new()));
        }
        Err(e) => return Err(format!("no pude abrir HKCU\\{}: {}", KEY, e)),
    };
    let (values, default_name, crudos, _crudo_nombre, avisos) =
        read_snapshot_values(&key).map_err(|e| format!("no pude leer HKCU\\{}: {}", KEY, e))?;
    let mut out = CurrentScheme::default();
    for (role, value) in values {
        out.values.insert(role, value.unwrap_or_default());
    }
    out.default_name = default_name.unwrap_or_default();
    Ok((out, crudos, avisos))
}

/// Igual que read_current, pero devuelve ademas los avisos de los valores que se
/// ignoraron por tener un tipo inesperado, para que la app los muestre.
pub fn read_current_with_warnings() -> Result<(CurrentScheme, Vec<String>), String> {
    read_current_parts().map(|(cur, _crudos, avisos)| (cur, avisos))
}

/// Como read_current, pero ademas devuelve la copia cruda (unidades UTF-16) de
/// los valores que no son UTF-16 valido: el restore parcial los necesita para
/// dejar esos roles intactos sin perder caracteres (BE-24).
pub fn read_current_with_raw() -> Result<(CurrentScheme, BTreeMap<String, Vec<u16>>), String> {
    read_current_parts().map(|(cur, crudos, _avisos)| (cur, crudos))
}

/// Snapshot completo del registro antes de escribir, para poder volver atras.
#[derive(Debug, Clone, Default)]
pub struct RegistrySnapshot {
    values: BTreeMap<String, Option<String>>,
    default_name: Option<String>,
    /// Copias crudas (unidades UTF-16) de los valores que no son UTF-16 valido
    /// (BE-24): el rollback los repone tal cual en vez de con U+FFFD.
    raw_values: BTreeMap<String, Vec<u16>>,
    raw_default_name: Option<Vec<u16>>,
    source: Option<u32>,
    scheme_csv: Option<String>,
    /// Si la key existia cuando se tomo el snapshot (BE-26): si no existia y el
    /// rollback deja la key vacia, se borra para no dejar basura.
    key_existed: bool,
}

/// Guarda como estaba el registro ahora mismo (no lo modifica). La lectura es
/// tolerante por tipo (BE-07): un valor ajeno se guarda como ausente y no aborta
/// la transaccion. Los avisos se exponen por read_current_with_warnings.
pub fn snapshot() -> std::io::Result<RegistrySnapshot> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu.open_subkey_with_flags(KEY, KEY_READ) {
        Ok(k) => k,
        // Key inexistente = estado vacio: si despues escribimos, el rollback
        // tiene que poder borrar lo nuestro aunque la key no existiera (BE-26).
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(RegistrySnapshot {
                values: ORDER.iter().map(|r| (r.to_string(), None)).collect(),
                ..Default::default()
            });
        }
        Err(e) => return Err(e),
    };
    let (values, default_name, raw_values, raw_default_name, _avisos) = read_snapshot_values(&key)?;
    let mut snap = RegistrySnapshot {
        values,
        default_name,
        raw_values,
        raw_default_name,
        key_existed: true,
        ..Default::default()
    };
    snap.source = read_dword_lenient(&key, "Scheme Source")?.0;
    match hkcu.open_subkey_with_flags(SCHEMES, KEY_READ) {
        Ok(skey) => snap.scheme_csv = read_string_lenient(&skey, SCHEME_NAME)?.0,
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(snap)
}

/// Deja el registro exactamente como estaba en el snapshot.
pub fn restore_snapshot(snap: &RegistrySnapshot) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // No creamos la key solo para reponer: si no existe no hay nada que dejar
    // como estaba. Si existe (porque la escribio esta transaccion), se limpia
    // segun el snapshot: Some => reponer, None => borrar (BE-07/BE-26).
    match hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS) {
        Ok(key) => {
            for (role, value) in &snap.values {
                match value {
                    // BE-24: si el valor original no era UTF-16 valido se repone
                    // desde la copia cruda, no desde el String lossy.
                    Some(v) => match snap.raw_values.get(role) {
                        Some(units) => set_expand_bytes(&key, role, utf16_bytes_units(units))?,
                        None => set_expand(&key, role, v)?,
                    },
                    None => delete_value_if_any(&key, role)?,
                }
            }
            match &snap.default_name {
                Some(v) => match &snap.raw_default_name {
                    Some(units) => set_sz_bytes(&key, "", utf16_bytes_units(units))?,
                    None => set_sz(&key, "", v)?,
                },
                None => delete_value_if_any(&key, "")?,
            }
            match snap.source {
                Some(v) => set_dword(&key, "Scheme Source", v)?,
                None => delete_value_if_any(&key, "Scheme Source")?,
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    match &snap.scheme_csv {
        Some(csv) => {
            let (skey, _) = hkcu.create_subkey(SCHEMES)?;
            set_expand(&skey, SCHEME_NAME, csv)?;
        }
        None => match hkcu.open_subkey_with_flags(SCHEMES, KEY_ALL_ACCESS) {
            Ok(skey) => delete_value_if_any(&skey, SCHEME_NAME)?,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        },
    }
    if !snap.key_existed {
        // La key la creamos nosotros: si quedo vacia, la borramos para dejar el
        // registro como estaba de verdad (no una key vacia de mas).
        if let Ok(key) = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS) {
            let vacia = key.enum_values().next().is_none() && key.enum_keys().next().is_none();
            drop(key);
            if vacia {
                let _ = hkcu.delete_subkey(KEY);
            }
        }
    }
    Ok(())
}

/// Corre f como transaccion: snapshot antes, y si falla se restaura todo.
fn transact<F>(f: F) -> std::io::Result<()>
where
    F: FnOnce() -> std::io::Result<()>,
{
    let snap = snapshot().map_err(|e| {
        std::io::Error::other(format!("no pude leer el registro antes de tocarlo: {}", e))
    })?;
    match f() {
        Ok(()) => Ok(()),
        Err(e) => match restore_snapshot(&snap) {
            Ok(()) => Err(std::io::Error::other(format!(
                "{} (el registro quedo como estaba)",
                e
            ))),
            Err(e2) => Err(std::io::Error::other(format!(
                "{}; ademas no pude volver atras el registro: {}",
                e, e2
            ))),
        },
    }
}

fn write_values_inner(
    values: &BTreeMap<String, String>,
    default_name: &str,
    source: Option<u32>,
) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // En un perfil limpio la key todavia no existe: crearla en vez de fallar (BE-26).
    let (key, _) = hkcu.create_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for role in ORDER {
        let v = values.get(role).map(|s| s.as_str()).unwrap_or("");
        set_expand(&key, role, v)?;
    }
    set_sz(&key, "", default_name)?;
    match source {
        Some(s) => set_dword(&key, "Scheme Source", s)?,
        None => delete_value_if_any(&key, "Scheme Source")?,
    }
    Ok(())
}

/// Escapa un campo del CSV de esquemas de Windows (BE-26). Windows parte la
/// lista por comas y desambigua con comillas dobles: si el campo tiene una coma,
/// un punto y coma, comillas o un salto de linea, va entre comillas y las comillas
/// internas se duplican.
fn escape_csv_field(field: &str) -> String {
    let necesita_comillas = field
        .chars()
        .any(|c| matches!(c, ',' | ';' | '"' | '\n' | '\r'));
    if necesita_comillas {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Arma el valor CSV del esquema "WoW Cursors" (17 campos en el orden de Windows).
///
/// BE-24: el CSV del registro es REG_EXPAND_SZ (texto UTF-16), así que una ruta
/// que no sea UTF-8 válido no se puede representar ahí. En vez de mandarla con
/// U+FFFD (y romper el esquema), se devuelve un error claro ANTES de escribir.
fn scheme_csv_line(paths: &[(String, PathBuf)]) -> std::io::Result<String> {
    let mut fields: Vec<String> = Vec::with_capacity(ORDER.len());
    for role in ORDER {
        let field = match paths.iter().find(|(k, _)| k == role) {
            None => escape_csv_field(""),
            Some((_, path)) => {
                let value = path.to_str().ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "la ruta del rol {role} no es UTF-8 y el registro de Windows no puede guardarla: {}",
                            path.display()
                        ),
                    )
                })?;
                escape_csv_field(value)
            }
        };
        fields.push(field);
    }
    Ok(fields.join(","))
}

fn write_scheme_inner(paths: &[(String, PathBuf)]) -> std::io::Result<()> {
    // Primero el CSV (valida que todas las rutas sean UTF-8) y recién después el
    // registro: si fallara a mitad de la escritura, la transacción hace rollback.
    let csv = scheme_csv_line(paths)?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // Igual que write_values_inner: en un perfil limpio la key no existe (BE-26).
    let (key, _) = hkcu.create_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for (role, path) in paths {
        set_expand_os(&key, role, path.as_os_str())?;
    }
    set_sz(&key, "", SCHEME_NAME)?;
    set_dword(&key, "Scheme Source", 1)?;
    let (skey, _) = hkcu.create_subkey(SCHEMES)?;
    set_expand(&skey, SCHEME_NAME, &csv)?;
    Ok(())
}

/// Escribe el esquema WoW de forma transaccional (rollback completo si algo falla).
///
/// BE-24: recibe `PathBuf` (no `String`) para no perder caracteres no-UTF8: los
/// valores por rol van al registro con `set_expand_os` y sólo el CSV del esquema
/// exige UTF-8 (si no lo es, el error es explícito y no se toca el registro).
pub fn write_scheme_tx(paths: &[(String, PathBuf)]) -> std::io::Result<()> {
    transact(|| write_scheme_inner(paths))
}

/// Bytes exactos que hay que escribir para un rol al restaurar, o `None` si el
/// backup no tenia ese rol (se borra). Usa la copia cruda cuando existe y, si no,
/// cae al texto del backup como antes (BE-24).
fn bytes_para_rol(backup: &Backup, role: &str) -> Option<Vec<u8>> {
    let value = backup.values.get(role)?;
    match backup.values_raw.get(role) {
        Some(units) => Some(utf16_bytes_units(units)),
        None => Some(utf16_bytes(value)),
    }
}

fn restore_backup_inner(backup: &Backup) -> std::io::Result<()> {
    // BE-08 (parcial, sin cambiar la forma de Backup): un rol que el backup no
    // tiene se borra en vez de quedar escrito como ""; asi se respeta la ausencia
    // original del usuario. El modelo con Option y el "Scheme Source" real
    // quedaron diferidos a otra ola.
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for role in ORDER {
        match bytes_para_rol(backup, role) {
            Some(bytes) => set_expand_bytes(&key, role, bytes)?,
            None => delete_value_if_any(&key, role)?,
        }
    }
    match &backup.default_name_raw {
        // BE-24: el nombre del esquema tambien puede no ser UTF-16 valido.
        Some(units) => set_sz_bytes(&key, "", utf16_bytes_units(units))?,
        None => {
            let name = if backup.default_name.is_empty() {
                "Windows Default"
            } else {
                &backup.default_name
            };
            set_sz(&key, "", name)?;
        }
    }
    // OJO: Backup no guarda "Scheme Source" (BE-08 diferido), se repone el valor
    // historico 1 = esquema definido por el usuario.
    set_dword(&key, "Scheme Source", 1)?;
    // El esquema guardado "WoW Cursors" apuntaba a nuestros archivos: ya no aplica.
    match hkcu.open_subkey_with_flags(SCHEMES, KEY_ALL_ACCESS) {
        Ok(skey) => delete_value_if_any(&skey, SCHEME_NAME)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Vuelve a escribir un backup previo del usuario, transaccionalmente.
pub fn restore_backup_tx(backup: &Backup) -> std::io::Result<()> {
    transact(|| restore_backup_inner(backup))
}

fn clear_scheme_inner() -> std::io::Result<()> {
    let empty = BTreeMap::new();
    write_values_inner(&empty, "Windows Default", Some(2))?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey_with_flags(SCHEMES, KEY_ALL_ACCESS) {
        Ok(skey) => delete_value_if_any(&skey, SCHEME_NAME)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Vuelve a los punteros por defecto de Windows (sin backup), transaccionalmente.
pub fn clear_scheme_tx() -> std::io::Result<()> {
    transact(clear_scheme_inner)
}

/// Arma el Backup desde el snapshot conservando que roles NO existian (BE-08):
/// los ausentes no se guardan como ""; restore_backup_inner los borra al reponer.
fn backup_from_snapshot(snap: &RegistrySnapshot) -> Backup {
    let values = snap
        .values
        .iter()
        .filter_map(|(role, value)| value.clone().map(|v| (role.clone(), v)))
        .collect();
    Backup {
        default_name: snap.default_name.clone().unwrap_or_default(),
        values,
        // BE-24: solo viajan al JSON los roles cuya ruta no es UTF-16 valida, asi
        // un backup normal conserva exactamente el formato de v1.3.
        values_raw: snap.raw_values.clone(),
        default_name_raw: snap.raw_default_name.clone(),
        captured_at: now_iso_utc(),
    }
}

/// Candidato a backup: lo que haya hoy, salvo que ya sea nuestro esquema WoW
/// (en ese caso no vale la pena guardarlo como "previo").
pub fn backup_candidate() -> Result<Option<Backup>, String> {
    let snap = snapshot().map_err(|e| format!("no pude leer el registro: {}", e))?;
    // El chequeo de "¿es nuestro esquema?" se hace con la vista colapsada de
    // siempre (ausente == ""), pero el Backup guardado conserva la ausencia.
    let cur = CurrentScheme {
        default_name: snap.default_name.clone().unwrap_or_default(),
        values: snap
            .values
            .iter()
            .map(|(role, value)| (role.clone(), value.clone().unwrap_or_default()))
            .collect(),
    };
    if cur.values.values().all(|v| v.is_empty()) && cur.default_name.trim().is_empty() {
        return Ok(None);
    }
    if is_ours(&cur) {
        return Ok(None);
    }
    Ok(Some(backup_from_snapshot(&snap)))
}

/// Un temporal con mas edad que esto ya no puede ser de una escritura en curso.
const TMP_MAX_EDAD_SEGS: u64 = 60 * 60;

/// Nombres de los temporales que dejan las escrituras atomicas de la app:
/// "wow-arrow.cur.<pid>-<nanos>.tmp" (pack) y "config.json.<pid>-<n>-<nanos>.tmp"
/// (config). Un corte de luz los deja huerfanos en la carpeta (BE-18).
fn es_tmp_de_la_app(nombre_en_minusculas: &str) -> bool {
    nombre_en_minusculas.ends_with(".tmp")
        && (nombre_en_minusculas.starts_with("wow-")
            || nombre_en_minusculas.starts_with("config.json."))
}

/// true si el nombre es un temporal de la app y ya esta viejo. Si la fecha no se
/// puede leer se conserva: mejor dejar basura que borrar algo en uso.
fn tmp_huerfano(nombre_en_minusculas: &str, edad: Option<Duration>) -> bool {
    es_tmp_de_la_app(nombre_en_minusculas) && edad.is_some_and(|e| e.as_secs() >= TMP_MAX_EDAD_SEGS)
}

/// Edad que informa el sistema para un archivo de la carpeta.
fn edad_de(ent: &std::fs::DirEntry) -> Option<Duration> {
    ent.metadata()
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
}

/// Borra los huerfanos de la carpeta:
/// - wow-*.cur/ani que no estan en el set keep (nombres de archivo), y
/// - .tmp viejos de la app que dejo una escritura atomica cortada (BE-18).
///   Devuelve (cantidad borrada, nombres con error). Los archivos de otros
///   programas no se tocan.
pub fn cleanup_orphans(dir: &Path, keep: &HashSet<String>) -> (usize, Vec<String>) {
    let mut removed = 0usize;
    let mut errs = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, errs);
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let cursor_sobra = lower.starts_with("wow-")
            && (lower.ends_with(".cur") || lower.ends_with(".ani"))
            && !keep.contains(&lower);
        let tmp_viejo = tmp_huerfano(&lower, edad_de(&ent));
        if !cursor_sobra && !tmp_viejo {
            continue;
        }
        match std::fs::remove_file(ent.path()) {
            Ok(_) => removed += 1,
            Err(e) => errs.push(format!("{}: {}", name, e)),
        }
    }
    (removed, errs)
}

/// Estado del autostart segun el valor Run (BE-21). Stale(ruta) = el valor
/// apunta a otro .exe (la app se movio o se renombro).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutostartState {
    Off,
    Current,
    Stale(String),
}

/// Saca la ruta del .exe del valor Run, que puede venir entre comillas y con
/// argumentos ("C:\...\wow-cursors.exe" --apply).
fn run_value_path(value: &str) -> &str {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('"') {
        match rest.find('"') {
            Some(end) => &rest[..end],
            None => rest,
        }
    } else {
        value.split_whitespace().next().unwrap_or("")
    }
}

/// Compara dos rutas de Windows: primero sin distinguir mayusculas (caso normal)
/// y si no, canonicalizando (symlinks, \\?\ y rutas con .. o 8.3).
fn same_path(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// Ruta del .exe actual, cacheada una sola vez por proceso (BE-28): la piden el
/// autostart al leer y al escribir, y current_exe no cambia mientras vivimos.
pub(crate) fn exe_actual() -> Option<&'static Path> {
    static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();
    EXE.get_or_init(|| std::env::current_exe().ok()).as_deref()
}

/// Estado real del autostart (BE-21): antes alcanzaba con starts_with, asi que
/// una ruta vieja se veia como "apagado" y la app no podia limpiarla.
pub fn autostart_state() -> AutostartState {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) else {
        return AutostartState::Off;
    };
    let valor = match key.get_raw_value(AUTOSTART_NAME) {
        // Un valor de otro tipo no debe tumbar la UI (BE-07): se trata como ausente.
        Ok(raw) => decode_string_value(&raw).unwrap_or_default(),
        Err(_) => return AutostartState::Off,
    };
    let ruta = run_value_path(&valor);
    if ruta.is_empty() {
        return AutostartState::Off;
    }
    match exe_actual() {
        Some(exe) => {
            if same_path(ruta, &exe.to_string_lossy()) {
                AutostartState::Current
            } else {
                AutostartState::Stale(ruta.to_string())
            }
        }
        // Si no podemos saber cual es nuestro .exe, no inventamos un "stale".
        None => AutostartState::Current,
    }
}

/// true solo si el autostart apunta a este mismo .exe (BE-21).
pub fn autostart_enabled() -> bool {
    autostart_state() == AutostartState::Current
}

pub fn set_autostart(enabled: bool) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe =
            exe_actual().ok_or_else(|| std::io::Error::other("no pude saber la ruta del .exe"))?;
        let (key, _) = hkcu.create_subkey(RUN_KEY)?;
        // El valor va como OsStr: nada de to_string_lossy, la ruta tiene que ser
        // la real (BE-24).
        let mut valor = OsString::from("\"");
        valor.push(exe.as_os_str());
        valor.push("\" --apply");
        set_sz_os(&key, AUTOSTART_NAME, &valor)?;
    } else {
        // Desactivar nunca crea la key y no depende de que ruta tenga el valor:
        // aunque el .exe se haya movido, el autostart se tiene que poder apagar
        // (BE-21). Desactivar cuando ya estaba desactivado no es un error.
        match hkcu.open_subkey_with_flags(RUN_KEY, KEY_ALL_ACCESS) {
            Ok(key) => delete_value_if_any(&key, AUTOSTART_NAME)?,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// SystemParametersInfo(SPI_SETCURSORS). En Win11 hay que usar solo SPIF_SENDCHANGE:
/// con SPIF_UPDATEINIFILE devuelve FALSE (ERROR_INVALID_HANDLE).
pub fn apply() -> bool {
    const SPI_SETCURSORS: u32 = 0x0057;
    const SPIF_SENDCHANGE: u32 = 0x02;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            std::ptr::null_mut::<c_void>(),
            SPIF_SENDCHANGE,
        ) != 0
    }
}

/// Oculta la consola SOLO si es la que Windows creo para este .exe (doble clic o
/// login). Si la app se lanzo desde una terminal del usuario, esa consola es del
/// usuario y no se toca: GetConsoleProcessList devuelve 2+ procesos.
pub fn hide_console_if_gui() {
    use windows_sys::Win32::System::Console::{
        FreeConsole, GetConsoleProcessList, GetConsoleWindow,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow;
    unsafe {
        let mut pids = [0u32; 2];
        let count = GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32);
        if count > 1 {
            return;
        }
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, 0); // SW_HIDE
            let _ = FreeConsole();
        }
    }
}

// --- DPI / escritorio -------------------------------------------------------
// GetDpiForSystem y SetProcessDpiAwarenessContext viven en Win32_UI_HiDpi, que
// windows-sys 0.61 solo expone con la feature homonima. Cargo.toml lo administra
// impl-perf, asi que las declaramos a mano (es lo mismo que hace windows-sys,
// solo que sin la feature). Requiere Windows 10 1607+ (lo mismo que egui/wgpu).
#[link(name = "user32")]
extern "system" {
    fn GetDpiForSystem() -> u32;
    fn SetProcessDpiAwarenessContext(value: *mut c_void) -> i32;
}

/// Marca el proceso como Per-Monitor-V2 ANTES de medir: si no, Windows virtualiza
/// las medidas (con escalado 150% el escritorio "mide" 1280) y la ventana queda chica.
/// Si el manifest (build.rs) ya lo marco, Windows devuelve FALSE: no es un error.
pub fn make_dpi_aware() {
    const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
    unsafe {
        let _ = SetProcessDpiAwarenessContext(
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 as *mut c_void,
        );
    }
}

/// Deja el DPI en un rango usable: 96 (100%) si Windows no lo informa o si
/// devuelve un valor absurdo, que daria una escala rota.
fn dpi_sane(raw: u32) -> u32 {
    const MIN: u32 = 48;
    const MAX: u32 = 1000;
    if (MIN..=MAX).contains(&raw) {
        raw
    } else {
        96
    }
}

/// DPI del sistema, saneado (96 = 100%, 120 = 125%, 144 = 150%, 192 = 200%).
pub fn system_dpi() -> u32 {
    dpi_sane(unsafe { GetDpiForSystem() })
}

/// Area de trabajo del monitor primario, con origen incluido: (left, top, ancho,
/// alto) en pixeles fisicos. El origen puede ser negativo en multi-monitor
/// (BE-17): sin el no se puede centrar una ventana contra la work area real.
pub fn work_area_rect() -> Option<(i32, i32, u32, u32)> {
    const SPI_GETWORKAREA: u32 = 0x0030;
    let mut rect = windows_sys::Win32::Foundation::RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut _ as *mut c_void,
            0,
        )
    };
    if ok == 0 {
        return None;
    }
    let (w, h) = rect_size(rect.left, rect.top, rect.right, rect.bottom)?;
    Some((rect.left, rect.top, w, h))
}

/// Tamano de un RECT en pixeles. La resta va en i64: en multi-monitor las
/// coordenadas pueden ser negativas y restar i32 desbordaba. Un rectangulo
/// vacio, invertido o absurdo da None en vez de una ventana gigante (BE-17).
fn rect_size(left: i32, top: i32, right: i32, bottom: i32) -> Option<(u32, u32)> {
    const MAX_LADO: i64 = 65_535;
    let w = i64::from(right) - i64::from(left);
    let h = i64::from(bottom) - i64::from(top);
    if w <= 0 || h <= 0 || w > MAX_LADO || h > MAX_LADO {
        None
    } else {
        Some((w as u32, h as u32))
    }
}

// --- fechas (captured_at del backup) ---------------------------------------

/// Dias desde 1970-01-01 para una fecha del calendario gregoriano (algoritmo de
/// Howard Hinnant, sin dependencias nuevas).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inversa de days_from_civil: (ano, mes, dia).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m, d)
}

fn now_unix() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

/// Fecha/hora actual en ISO-8601 UTC (segundos), para Backup::captured_at.
pub fn now_iso_utc() -> Option<String> {
    let secs = now_unix()?;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    ))
}

/// true si el backup se capturo hace mas de max_days dias (o si su fecha no se
/// puede leer). Con fecha ilegible devuelve false: se conserva el backup.
pub fn backup_is_stale(backup: &Backup, max_days: i64) -> bool {
    let Some(stamp) = backup.captured_at.as_deref() else {
        return false;
    };
    let Some(date) = stamp.get(0..10) else {
        return false;
    };
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        parts[0].parse::<i64>(),
        parts[1].parse::<i64>(),
        parts[2].parse::<i64>(),
    ) else {
        return false;
    };
    let Some(today) = now_unix().map(|s| s.div_euclid(86_400)) else {
        return false;
    };
    today - days_from_civil(y, m, d) > max_days
}

/// Expande variables de entorno estilo Windows (%SystemRoot%, %USERPROFILE%, ...)
/// en una ruta del registro. Si una variable no existe, deja el texto tal cual.
pub fn expand_env_vars(s: &str) -> String {
    expand_env_vars_with(s, |nombre| std::env::var(nombre).ok())
}

/// Nucleo puro de expand_env_vars, con el lookup inyectado para poder testearlo
/// sin tocar el entorno real. Una sola pasada, igual que
/// ExpandEnvironmentStringsW (verificado en Windows 11):
/// - %NOMBRE% se reemplaza si existe; si no existe queda crudo. El valor no se
///   vuelve a escanear (no hay recursion).
/// - %% NO es un escape: queda %% (a diferencia de cmd.exe).
/// - Un % suelto no cambia el resto de la cadena.
///
/// El bug viejo (BE-16) partia por % y contaba paridad: con una cantidad par de
/// % no expandia NADA ("%ROOT%\x%") y un % literal rompia todo lo de atras.
fn expand_env_vars_with<F>(s: &str, lookup: F) -> String
where
    F: Fn(&str) -> Option<String>,
{
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < s.len() {
        if !s[i..].starts_with('%') {
            match s[i..].chars().next() {
                Some(ch) => {
                    out.push(ch);
                    i += ch.len_utf8();
                }
                None => break,
            }
            continue;
        }
        match s[i + 1..].find('%') {
            Some(off) => {
                let nombre = &s[i + 1..i + 1 + off];
                match lookup(nombre) {
                    Some(valor) => {
                        out.push_str(&valor);
                        i += off + 2;
                    }
                    None => {
                        out.push('%');
                        i += 1;
                    }
                }
            }
            // % sin pareja: el resto es literal.
            None => {
                out.push_str(&s[i..]);
                i = s.len();
            }
        }
    }
    out
}

/// Carpeta base a partir de lo que informe el entorno (BE-25): %LOCALAPPDATA%,
/// si no esta %USERPROFILE%\AppData\Local, y si tampoco hay perfil "." (el CWD)
/// como ultimo recurso. Antes, sin %LOCALAPPDATA% se escribia en el CWD sin
/// avisar, que en Program Files falla por permisos.
fn cursors_dir_from(local_appdata: Option<PathBuf>, userprofile: Option<PathBuf>) -> PathBuf {
    let base = local_appdata
        .or_else(|| userprofile.map(|p| p.join("AppData").join("Local")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Microsoft")
        .join("Windows")
        .join("Cursors")
        .join(FOLDER)
}

pub fn cursors_dir() -> PathBuf {
    // Una variable vacia cuenta como ausente.
    let local = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let perfil = std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    cursors_dir_from(local, perfil)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_days_roundtrip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11017);
        for (y, m, d) in [
            (1970, 1, 1),
            (1999, 12, 31),
            (2000, 2, 29),
            (2026, 12, 9),
            (2100, 3, 1),
        ] {
            let z = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(z), (y, m, d));
        }
    }

    #[test]
    fn expand_env_basico() {
        std::env::set_var("WOWCURSORS_TEST_DIR", r"C:\Temp\x");
        assert_eq!(
            expand_env_vars("%WOWCURSORS_TEST_DIR%\\a.cur"),
            r"C:\Temp\x\a.cur"
        );
        assert_eq!(expand_env_vars(r"C:\Windows\a.cur"), r"C:\Windows\a.cur");
        assert_eq!(expand_env_vars("%NO_EXISTE_XYZ%\\a"), r"%NO_EXISTE_XYZ%\a");
        std::env::remove_var("WOWCURSORS_TEST_DIR");
    }

    // --- BE-26: CSV de esquemas -------------------------------------------

    #[test]
    fn csv_esquema_escapa_metacaracteres() {
        assert_eq!(
            escape_csv_field(r"C:\x\wow-arrow.cur"),
            r"C:\x\wow-arrow.cur"
        );
        assert_eq!(escape_csv_field(r"C:\a,b\c.cur"), "\"C:\\a,b\\c.cur\"");
        assert_eq!(escape_csv_field("a;b"), "\"a;b\"");
        assert_eq!(escape_csv_field(r#"a"b"#), r#""a""b""#);
        assert_eq!(escape_csv_field("a\nb"), "\"a\nb\"");
        assert_eq!(escape_csv_field(""), "");
    }

    #[test]
    fn csv_esquema_arma_los_17_campos_en_orden() {
        let paths = vec![
            ("Arrow".to_string(), PathBuf::from(r"C:\x\wow-arrow.cur")),
            ("Wait".to_string(), PathBuf::from(r"C:\x\wow-wait.cur")),
        ];
        let line = scheme_csv_line(&paths).expect("rutas UTF-8");
        let campos: Vec<&str> = line.split(',').collect();
        assert_eq!(campos.len(), ORDER.len());
        assert_eq!(campos[0], r"C:\x\wow-arrow.cur");
        // ORDER: Arrow, Help, AppStarting, Wait, ...
        assert_eq!(campos[3], r"C:\x\wow-wait.cur");
        assert_eq!(campos[16], "");
    }

    #[test]
    fn csv_esquema_falla_claro_con_ruta_no_utf8() {
        // BE-24: el CSV del registro es texto; una ruta no-UTF8 se rechaza antes
        // de tocar el registro en vez de guardar U+FFFD.
        use std::os::windows::ffi::OsStringExt;
        let raro = OsString::from_wide(&[0xD800, 0x0041]);
        assert!(raro.to_str().is_none(), "el fixture tiene que no ser UTF-8");
        let paths = vec![("Arrow".to_string(), PathBuf::from(raro))];
        let err = scheme_csv_line(&paths).expect_err("ruta no-UTF8 debe fallar");
        assert_eq!(err.kind(), ErrorKind::InvalidData);
        assert!(err.to_string().contains("no es UTF-8"), "{err}");
    }

    #[test]
    fn utf16_bytes_os_conserva_los_code_units_exactos() {
        // BE-24: sin to_string_lossy, un unpaired surrogate sobrevive byte a byte.
        use std::os::windows::ffi::OsStringExt;
        let raro = OsString::from_wide(&[0xD800, 0x0041]);
        assert_eq!(
            utf16_bytes_os(&raro),
            vec![0x00, 0xD8, 0x41, 0x00, 0x00, 0x00]
        );
    }

    // --- BE-24: copia cruda del backup para rutas no-UTF16 -----------------

    #[test]
    fn raw_string_units_y_crudo_solo_si_hace_falta() {
        // Una ruta normal (UTF-16 valido) no necesita copia cruda: asi el JSON del
        // backup queda igual que en v1.3.
        let normal = RegValue {
            bytes: utf16_bytes(r"C:\x\a.cur"),
            vtype: REG_SZ,
        };
        let units = raw_string_units(&normal).expect("valor de texto");
        assert_eq!(units, r"C:\x\a.cur".encode_utf16().collect::<Vec<_>>());
        assert_eq!(raw_si_hace_falta(&units), None);
        // Un unpaired surrogate si: el String lossy lo cambiaria por U+FFFD.
        let raro = RegValue {
            bytes: vec![0x00, 0xD8, 0x41, 0x00, 0x00, 0x00],
            vtype: REG_SZ,
        };
        let units = raw_string_units(&raro).expect("valor de texto");
        assert_eq!(units, vec![0xD800, 0x0041]);
        assert_eq!(raw_si_hace_falta(&units), Some(vec![0xD800, 0x0041]));
        // Tipo ajeno o bytes impares: se trata como ausente, no revienta.
        let dw = RegValue {
            bytes: 1u32.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        };
        assert_eq!(raw_string_units(&dw), None);
        let impar = RegValue {
            bytes: vec![0x41],
            vtype: REG_SZ,
        };
        assert_eq!(raw_string_units(&impar), None);
    }

    #[test]
    fn restaurar_backup_no_utf16_reusa_los_code_units_exactos() {
        // BE-24: values guarda el texto lossy (U+FFFD) y values_raw la copia
        // exacta; restaurar tiene que escribir la copia exacta, no el lossy.
        use crate::model::Backup;
        let lossy = String::from_utf16_lossy(&[0xD800, 0x0041]);
        assert!(lossy.contains('\u{FFFD}'));
        let mut values = BTreeMap::new();
        values.insert("Arrow".to_string(), lossy);
        let mut values_raw = BTreeMap::new();
        values_raw.insert("Arrow".to_string(), vec![0xD800, 0x0041]);
        let backup = Backup {
            default_name: "Windows Default".to_string(),
            values,
            values_raw,
            default_name_raw: None,
            captured_at: None,
        };
        assert_eq!(
            bytes_para_rol(&backup, "Arrow"),
            Some(vec![0x00, 0xD8, 0x41, 0x00, 0x00, 0x00]),
            "el rol con copia cruda se repone byte a byte"
        );
        // Un rol que el backup no tenia se borra (None), como antes de BE-24.
        assert_eq!(bytes_para_rol(&backup, "Wait"), None);
        // Ida y vuelta por JSON: la copia cruda sobrevive al archivo de config.
        let json = serde_json::to_string(&backup).expect("serializar backup");
        let vuelta: Backup = serde_json::from_str(&json).expect("deserializar backup");
        assert_eq!(vuelta.values_raw, backup.values_raw);
        // Y un backup sin rutas raras no agrega los campos nuevos al JSON.
        let limpio = Backup {
            default_name: "Windows Default".to_string(),
            values: BTreeMap::new(),
            ..Default::default()
        };
        let json = serde_json::to_string(&limpio).expect("serializar backup limpio");
        assert!(!json.contains("values_raw"), "{}", json);
        assert!(!json.contains("default_name_raw"), "{}", json);
    }

    #[test]
    fn work_area_rect_da_un_rectangulo_valido() {
        if let Some((x, y, w, h)) = work_area_rect() {
            assert!(
                w > 0 && h > 0,
                "work_area_rect dio un area vacia: {x},{y},{w},{h}"
            );
        }
    }

    // --- BE-07: lectura tolerante por tipo --------------------------------

    /// Valor REG_SZ valido con terminador nulo, como lo escribe Windows.
    fn reg_sz(s: &str) -> RegValue {
        RegValue {
            bytes: utf16_bytes(s),
            vtype: REG_SZ,
        }
    }

    #[test]
    fn lectura_tolerante_ignora_tipos_ajenos() {
        use winreg::enums::{REG_BINARY, REG_NONE};
        // El caso sano sigue andando.
        assert_eq!(
            decode_string_value(&reg_sz(r"C:\x\a.cur")).unwrap(),
            r"C:\x\a.cur"
        );
        // Un REG_DWORD donde se espera texto NO es un error fatal: da Err y el
        // llamador lo trata como ausente (BE-07).
        let dw = RegValue {
            bytes: 1u32.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        };
        let motivo = decode_string_value(&dw).unwrap_err();
        assert!(motivo.contains("REG_DWORD"), "{}", motivo);
        assert_eq!(decode_dword_value(&dw).unwrap(), 1);
        // Tipos que no son texto ni DWORD.
        for vtype in [REG_BINARY, REG_NONE] {
            let raw = RegValue {
                bytes: vec![1, 2, 3, 4],
                vtype,
            };
            assert!(decode_string_value(&raw).is_err());
            assert!(decode_dword_value(&raw).is_err());
        }
        // Un DWORD donde se espera texto, y viceversa.
        assert!(decode_dword_value(&reg_sz("x")).is_err());
        assert!(decode_string_value(&RegValue {
            bytes: vec![1, 2],
            vtype: REG_DWORD,
        })
        .is_err());
        // Texto con bytes impares: corrupto, se trata como ausente.
        assert!(decode_string_value(&RegValue {
            bytes: vec![0x41],
            vtype: REG_SZ,
        })
        .is_err());
        // El terminador nulo final no forma parte del valor.
        assert_eq!(decode_string_value(&reg_sz("")).unwrap(), "");
    }

    #[test]
    fn tipo_valor_nombra_los_tipos() {
        assert_eq!(tipo_valor(&REG_SZ), "REG_SZ");
        assert_eq!(tipo_valor(&REG_EXPAND_SZ), "REG_EXPAND_SZ");
        assert_eq!(tipo_valor(&REG_DWORD), "REG_DWORD");
        assert_eq!(tipo_valor(&winreg::enums::REG_BINARY), "REG_BINARY");
    }

    // --- BE-21: valor Run del autostart -----------------------------------

    #[test]
    fn autostart_parsea_el_valor_run() {
        assert_eq!(
            run_value_path(r#""C:\Apps\wow-cursors.exe" --apply"#),
            r"C:\Apps\wow-cursors.exe"
        );
        assert_eq!(
            run_value_path("  \"C:\\Apps\\wow-cursors.exe\"  "),
            r"C:\Apps\wow-cursors.exe"
        );
        assert_eq!(
            run_value_path(r"C:\Apps\wow-cursors.exe --apply"),
            r"C:\Apps\wow-cursors.exe"
        );
        assert_eq!(run_value_path(""), "");
        assert_eq!(run_value_path(r#""sin cerrar"#), "sin cerrar");
        // Misma ruta, distinta capitalizacion: Windows no distingue.
        assert!(same_path(
            r"C:\Apps\WoWCursors.exe",
            r"c:\apps\wowcursors.exe"
        ));
        assert!(!same_path(r"C:\Apps\a.exe", r"C:\Apps\b.exe"));
    }

    // --- BE-08 (parcial): el backup conserva la ausencia -------------------

    #[test]
    fn backup_conserva_la_ausencia() {
        let mut values = BTreeMap::new();
        values.insert("Arrow".to_string(), Some(r"C:\x\a.cur".to_string()));
        values.insert("Wait".to_string(), None);
        let snap = RegistrySnapshot {
            values,
            default_name: None,
            key_existed: true,
            ..Default::default()
        };
        let backup = backup_from_snapshot(&snap);
        assert_eq!(
            backup.values.get("Arrow").map(|s| s.as_str()),
            Some(r"C:\x\a.cur")
        );
        assert!(!backup.values.contains_key("Wait"));
        assert_eq!(backup.default_name, "");
    }

    /// Carpeta temporal unica por test (no toca el registro ni el perfil).
    fn temp_dir(nombre: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "wowc-winsys-{}-{}-{}-{}",
            nombre,
            std::process::id(),
            n,
            nanos
        ));
        std::fs::create_dir_all(&dir).expect("no pude crear el temp dir");
        dir
    }

    // --- BE-16: expansion de %VARS% como Windows --------------------------

    /// Lookup de mentira: ROOT, EMPTY, A y B existen; el resto no. Sin tocar el
    /// entorno real, asi los tests son deterministas.
    fn expand_test(s: &str) -> String {
        expand_env_vars_with(s, |nombre| match nombre {
            "ROOT" => Some(r"C:\Program Files\WoW".to_string()),
            "EMPTY" => Some(String::new()),
            "A" => Some("1".to_string()),
            "B" => Some("2".to_string()),
            _ => None,
        })
    }

    #[test]
    fn expand_una_variable_y_texto_alrededor() {
        assert_eq!(
            expand_test("%ROOT%\\Arrow.cur"),
            r"C:\Program Files\WoW\Arrow.cur"
        );
        assert_eq!(expand_test("x%ROOT%y"), r"xC:\Program Files\WoWy");
        assert_eq!(expand_test(r"C:\Windows\a.cur"), r"C:\Windows\a.cur");
        assert_eq!(expand_test(""), "");
    }

    #[test]
    fn expand_variable_inexistente_se_deja_cruda() {
        assert_eq!(expand_test("%NO_EXISTE%\\a.cur"), r"%NO_EXISTE%\a.cur");
        assert_eq!(
            expand_test(r"%NO_EXISTE%\..\%ROOT%"),
            r"%NO_EXISTE%\..\C:\Program Files\WoW"
        );
    }

    #[test]
    fn expand_porcentajes_raros_igual_que_windows() {
        // Windows no usa %% como escape: ExpandEnvironmentStringsW("100%%") da "100%%".
        assert_eq!(expand_test("%%"), "%%");
        assert_eq!(expand_test("100%%"), "100%%");
        assert_eq!(expand_test("50%"), "50%");
        assert_eq!(expand_test("% %"), "% %");
        // Un % suelto no invierte el resto de la cadena (el bug viejo si).
        assert_eq!(
            expand_test("100% de %ROOT%"),
            r"100% de C:\Program Files\WoW"
        );
        assert_eq!(expand_test("%ROOT%\\x%"), r"C:\Program Files\WoW\x%");
        assert_eq!(expand_test("%ROOT%%%"), r"C:\Program Files\WoW%%");
        assert_eq!(expand_test("%%%ROOT%"), r"%%C:\Program Files\WoW");
    }

    #[test]
    fn expand_adyacentes_vacias_y_sin_recursion() {
        assert_eq!(expand_test("%A%%B%"), "12");
        assert_eq!(
            expand_test("%ROOT%%ROOT%"),
            r"C:\Program Files\WoWC:\Program Files\WoW"
        );
        assert_eq!(expand_test("%EMPTY%"), "");
        assert_eq!(expand_test("%EMPTY%z"), "z");
        assert_eq!(expand_test("%A"), "%A");
        // El valor de una variable no se vuelve a escanear: una sola pasada.
        assert_eq!(
            expand_env_vars_with("%X%", |_| Some("%ROOT%".to_string())),
            "%ROOT%"
        );
    }

    #[test]
    fn expand_no_rompe_utf8() {
        assert_eq!(expand_test("ñ%ROOT%e"), "ñC:\\Program Files\\WoWe");
        assert_eq!(expand_test("%ROOT%€"), "C:\\Program Files\\WoW€");
    }

    #[test]
    fn expand_case_insensitive_de_verdad() {
        // En Windows los nombres de variables no distinguen mayusculas y el lookup
        // real (std::env::var) lo respeta.
        std::env::set_var("WOWCURSORS_TEST_CASE", r"C:\Temp\case");
        assert_eq!(
            expand_env_vars("%wowcursors_test_case%\\a.cur"),
            r"C:\Temp\case\a.cur"
        );
        std::env::remove_var("WOWCURSORS_TEST_CASE");
    }

    // --- BE-17: tamano de work area y DPI ---------------------------------

    #[test]
    fn rect_size_con_coordenadas_negativas_de_multi_monitor() {
        assert_eq!(rect_size(0, 0, 1920, 1040), Some((1920, 1040)));
        // Monitor a la izquierda del primario: el RECT arranca en negativo.
        assert_eq!(rect_size(-1920, 0, 0, 1080), Some((1920, 1080)));
        assert_eq!(rect_size(-2560, -100, -120, 980), Some((2440, 1080)));
    }

    #[test]
    fn rect_size_descarta_rects_raros() {
        assert_eq!(rect_size(0, 0, 0, 0), None); // vacio
        assert_eq!(rect_size(100, 100, 50, 50), None); // invertido
        assert_eq!(rect_size(0, 0, -1, 0), None); // ancho negativo
        assert_eq!(rect_size(i32::MIN, 0, i32::MAX, 0), None); // desborde
        assert_eq!(rect_size(0, 0, 100_000, 100), None); // absurdo
    }

    #[test]
    fn dpi_sane_acepta_las_escalas_de_windows_y_descarta_basura() {
        // 100%, 125%, 150% y 200% pasan tal cual.
        for (raw, saneado) in [(96u32, 96u32), (120, 120), (144, 144), (192, 192)] {
            assert_eq!(dpi_sane(raw), saneado);
        }
        assert_eq!(dpi_sane(0), 96);
        assert_eq!(dpi_sane(7), 96);
        assert_eq!(dpi_sane(100_000), 96);
        // Y el DPI real siempre cae en un rango con sentido.
        let real = system_dpi();
        assert!(
            (48..=1000).contains(&real),
            "system_dpi fuera de rango: {real}"
        );
    }

    // --- BE-18: temporales huerfanos de las escrituras atomicas -----------

    #[test]
    fn tmp_huerfano_por_nombre_y_edad() {
        let hace_2h = Some(Duration::from_secs(2 * 60 * 60));
        let recien = Some(Duration::from_secs(1));
        assert!(tmp_huerfano("wow-arrow.cur.123-456.tmp", hace_2h));
        assert!(tmp_huerfano("config.json.1-2-3.tmp", hace_2h));
        // Un temporal reciente puede ser de una escritura en curso: no se toca.
        assert!(!tmp_huerfano("wow-arrow.cur.123-456.tmp", recien));
        // Sin fecha de modificacion legible no se borra.
        assert!(!tmp_huerfano("wow-arrow.cur.123-456.tmp", None));
        // Archivos ajenos y cursores instalados no son temporales.
        assert!(!tmp_huerfano("otro-programa.tmp", hace_2h));
        assert!(!tmp_huerfano("wow-arrow.cur", hace_2h));
    }

    #[test]
    fn cleanup_orphans_borra_tmp_viejo_y_conserva_el_resto() {
        let dir = temp_dir("orphans");
        let tmp_viejo = dir.join("wow-arrow.cur.1-2.tmp");
        let tmp_nuevo = dir.join("wow-wait.cur.3-4.tmp");
        let cur_huerfano = dir.join("wow-viejo.cur");
        let cur_en_uso = dir.join("wow-en-uso.cur");
        let tmp_ajeno = dir.join("otro.tmp");
        for p in [
            &tmp_viejo,
            &tmp_nuevo,
            &cur_huerfano,
            &cur_en_uso,
            &tmp_ajeno,
        ] {
            std::fs::write(p, b"x").expect("no pude escribir el archivo de prueba");
        }
        // El tmp viejo simula un corte de luz de hace dos horas.
        let dos_horas = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(&tmp_viejo)
            .expect("no pude abrir el tmp");
        f.set_times(std::fs::FileTimes::new().set_modified(dos_horas))
            .expect("no pude tocar la fecha del tmp");
        drop(f);
        let keep: HashSet<String> = HashSet::from(["wow-en-uso.cur".to_string()]);
        let (removed, errs) = cleanup_orphans(&dir, &keep);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(removed, 2, "tmp viejo + cursor huerfano");
        assert!(!tmp_viejo.exists(), "el tmp viejo se tenia que borrar");
        assert!(
            !cur_huerfano.exists(),
            "el cursor huerfano se tenia que borrar"
        );
        assert!(tmp_nuevo.exists(), "un tmp reciente puede estar en uso");
        assert!(cur_en_uso.exists(), "lo que esta en uso no se borra");
        assert!(
            tmp_ajeno.exists(),
            "los temporales de otros programas no se tocan"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // --- BE-25: carpeta de cursores sin %LOCALAPPDATA% --------------------

    #[test]
    fn cursors_dir_usa_localappdata() {
        let d = cursors_dir_from(Some(PathBuf::from(r"C:\Users\u\AppData\Local")), None);
        assert_eq!(
            d,
            PathBuf::from(r"C:\Users\u\AppData\Local\Microsoft\Windows\Cursors\WoWCursors")
        );
    }

    #[test]
    fn cursors_dir_cae_al_perfil_si_falta_localappdata() {
        let d = cursors_dir_from(None, Some(PathBuf::from(r"C:\Users\u")));
        assert_eq!(
            d,
            PathBuf::from(r"C:\Users\u\AppData\Local\Microsoft\Windows\Cursors\WoWCursors")
        );
    }

    #[test]
    fn cursors_dir_sin_entorno_usa_el_cwd() {
        let d = cursors_dir_from(None, None);
        assert_eq!(
            d,
            PathBuf::from(".")
                .join("Microsoft")
                .join("Windows")
                .join("Cursors")
                .join(FOLDER)
        );
        assert!(cursors_dir().ends_with(FOLDER));
    }

    // --- BE-24: el valor Run se escribe sin to_string_lossy ---------------

    #[test]
    fn utf16_bytes_os_conserva_code_units_sueltos() {
        use std::os::windows::ffi::OsStringExt;
        // Una ruta de Windows puede tener code units sin par: to_string_lossy los
        // cambiaria por U+FFFD y el autostart apuntaria a otra ruta.
        let os = OsString::from_wide(&[0x41, 0xD800, 0x42]);
        let bytes = utf16_bytes_os(&os);
        assert_eq!(bytes.len(), 3 * 2 + 2);
        assert_eq!(&bytes[0..2], &0x41u16.to_le_bytes());
        assert_eq!(&bytes[2..4], &0xD800u16.to_le_bytes());
        assert_eq!(&bytes[4..6], &0x42u16.to_le_bytes());
        assert_eq!(&bytes[6..8], &[0, 0]);
        // Para texto normal da exactamente lo mismo que utf16_bytes.
        assert_eq!(
            utf16_bytes_os(OsStr::new(r"C:\x\a.cur")),
            utf16_bytes(r"C:\x\a.cur")
        );
    }

    // --- BE-28: current_exe cacheado --------------------------------------

    #[test]
    fn exe_actual_es_estable_y_es_una_ruta_real() {
        let a = exe_actual().expect("current_exe deberia andar");
        let b = exe_actual().expect("current_exe deberia andar");
        assert_eq!(a, b);
        assert!(a.is_absolute());
        assert!(!a.as_os_str().is_empty());
    }
}
