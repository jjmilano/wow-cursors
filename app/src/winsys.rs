//! Registro de Windows + aplicar el esquema de cursores.
//!
//! Lo importante de este modulo es que el registro se toca de forma transaccional:
//! antes de escribir se guarda un snapshot completo de lo que habia (17 valores,
//! nombre del esquema, "Scheme Source" y el registro de esquemas) y si algo falla a
//! mitad de camino se restaura tal cual estaba. Asi un error de Windows no deja al
//! usuario con medio esquema aplicado.

use crate::model::Backup;
use std::collections::{BTreeMap, HashSet};
use std::ffi::c_void;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use winreg::enums::{
    HKEY_CURRENT_USER, KEY_ALL_ACCESS, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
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

fn set_sz(key: &RegKey, name: &str, value: &str) -> std::io::Result<()> {
    key.set_raw_value(
        name,
        &RegValue {
            bytes: utf16_bytes(value),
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

fn read_value_string(key: &RegKey, name: &str) -> std::io::Result<Option<String>> {
    match key.get_value::<String, _>(name) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn read_value_dword(key: &RegKey, name: &str) -> std::io::Result<Option<u32>> {
    match key.get_value::<u32, _>(name) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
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

/// Lee el esquema actual. A diferencia de antes, un error del registro NO se
/// disfraza de "no hay nada instalado": devuelve el error para que la app avise.
pub fn read_current() -> Result<CurrentScheme, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(KEY, KEY_READ)
        .map_err(|e| format!("no pude abrir HKCU\\{}: {}", KEY, e))?;
    let mut out = CurrentScheme::default();
    for role in ORDER {
        let v = read_value_string(&key, role)
            .map_err(|e| format!("no pude leer HKCU\\{}\\{}: {}", KEY, role, e))?;
        out.values.insert(role.to_string(), v.unwrap_or_default());
    }
    out.default_name = read_value_string(&key, "")
        .map_err(|e| format!("no pude leer HKCU\\{} (valor por defecto): {}", KEY, e))?
        .unwrap_or_default();
    Ok(out)
}

/// Snapshot completo del registro antes de escribir, para poder volver atras.
#[derive(Debug, Clone, Default)]
pub struct RegistrySnapshot {
    values: BTreeMap<String, Option<String>>,
    default_name: Option<String>,
    source: Option<u32>,
    scheme_csv: Option<String>,
}

/// Guarda como estaba el registro ahora mismo (no lo modifica).
pub fn snapshot() -> std::io::Result<RegistrySnapshot> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = match hkcu.open_subkey_with_flags(KEY, KEY_READ) {
        Ok(k) => k,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(RegistrySnapshot {
                values: ORDER.iter().map(|r| (r.to_string(), None)).collect(),
                ..Default::default()
            });
        }
        Err(e) => return Err(e),
    };
    let mut snap = RegistrySnapshot::default();
    for role in ORDER {
        snap.values
            .insert(role.to_string(), read_value_string(&key, role)?);
    }
    snap.default_name = read_value_string(&key, "")?;
    snap.source = read_value_dword(&key, "Scheme Source")?;
    match hkcu.open_subkey_with_flags(SCHEMES, KEY_READ) {
        Ok(skey) => snap.scheme_csv = read_value_string(&skey, SCHEME_NAME)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(snap)
}

/// Deja el registro exactamente como estaba en el snapshot.
pub fn restore_snapshot(snap: &RegistrySnapshot) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for (role, value) in &snap.values {
        match value {
            Some(v) => set_expand(&key, role, v)?,
            None => delete_value_if_any(&key, role)?,
        }
    }
    match &snap.default_name {
        Some(v) => set_sz(&key, "", v)?,
        None => delete_value_if_any(&key, "")?,
    }
    match snap.source {
        Some(v) => set_dword(&key, "Scheme Source", v)?,
        None => delete_value_if_any(&key, "Scheme Source")?,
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
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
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

fn write_scheme_inner(paths: &[(String, String)]) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for (role, path) in paths {
        set_expand(&key, role, path)?;
    }
    set_sz(&key, "", SCHEME_NAME)?;
    set_dword(&key, "Scheme Source", 1)?;
    let (skey, _) = hkcu.create_subkey(SCHEMES)?;
    let joined = ORDER
        .iter()
        .map(|r| {
            paths
                .iter()
                .find(|(k, _)| k == r)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(",");
    set_expand(&skey, SCHEME_NAME, &joined)?;
    Ok(())
}

/// Escribe el esquema WoW de forma transaccional (rollback completo si algo falla).
pub fn write_scheme_tx(paths: &[(String, String)]) -> std::io::Result<()> {
    transact(|| write_scheme_inner(paths))
}

fn restore_backup_inner(backup: &Backup) -> std::io::Result<()> {
    let name = if backup.default_name.is_empty() {
        "Windows Default"
    } else {
        &backup.default_name
    };
    write_values_inner(&backup.values, name, Some(1))?;
    // El esquema guardado "WoW Cursors" apuntaba a nuestros archivos: ya no aplica.
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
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

fn backup_from_current(cur: &CurrentScheme) -> Backup {
    Backup {
        default_name: cur.default_name.clone(),
        values: cur.values.clone(),
        captured_at: now_iso_utc(),
    }
}

/// Candidato a backup: lo que haya hoy, salvo que ya sea nuestro esquema WoW
/// (en ese caso no vale la pena guardarlo como "previo").
pub fn backup_candidate() -> Result<Option<Backup>, String> {
    let cur = read_current()?;
    if cur.values.values().all(|v| v.is_empty()) && cur.default_name.trim().is_empty() {
        return Ok(None);
    }
    if is_ours(&cur) {
        return Ok(None);
    }
    Ok(Some(backup_from_current(&cur)))
}

/// Borra los wow-*.cur/ani de la carpeta que no estan en el set keep (nombres de
/// archivo). Devuelve (cantidad borrada, nombres con error).
pub fn cleanup_orphans(dir: &Path, keep: &HashSet<String>) -> (usize, Vec<String>) {
    let mut removed = 0usize;
    let mut errs = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, errs);
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if !(lower.starts_with("wow-") && (lower.ends_with(".cur") || lower.ends_with(".ani"))) {
            continue;
        }
        if keep.contains(&lower) {
            continue;
        }
        match std::fs::remove_file(ent.path()) {
            Ok(_) => removed += 1,
            Err(e) => errs.push(format!("{}: {}", name, e)),
        }
    }
    (removed, errs)
}

pub fn autostart_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) else {
        return false;
    };
    let v: String = key.get_value(AUTOSTART_NAME).unwrap_or_default();
    if v.trim().is_empty() {
        return false;
    }
    // Si el .exe se movio/renombro, el valor del Run apunta a una ruta vieja:
    // no lo mostramos como activo (el usuario tiene que volver a tildarlo).
    match std::env::current_exe() {
        Ok(exe) => {
            let path = v.trim().trim_start_matches('"');
            path.starts_with(&*exe.to_string_lossy())
        }
        Err(_) => true,
    }
}

pub fn set_autostart(enabled: bool) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY)?;
    if enabled {
        let exe = std::env::current_exe().map_err(std::io::Error::other)?;
        set_sz(
            &key,
            AUTOSTART_NAME,
            &format!("\"{}\" --apply", exe.display()),
        )?;
    } else {
        // Desactivar cuando ya estaba desactivado no es un error.
        delete_value_if_any(&key, AUTOSTART_NAME)?;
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

/// DPI del sistema; 96 si Windows no lo informa (fallback documentado).
pub fn system_dpi() -> u32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

/// Area de trabajo del monitor primario en pixeles fisicos (ancho, alto).
pub fn work_area() -> Option<(u32, u32)> {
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
    let w = (rect.right - rect.left).max(0) as u32;
    let h = (rect.bottom - rect.top).max(0) as u32;
    if w == 0 || h == 0 {
        None
    } else {
        Some((w, h))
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
    let parts: Vec<&str> = s.split('%').collect();
    if parts.len().is_multiple_of(2) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for (i, part) in parts.iter().enumerate() {
        if i % 2 == 0 {
            out.push_str(part);
            continue;
        }
        if part.is_empty() {
            out.push_str("%%");
            continue;
        }
        match std::env::var(part) {
            Ok(v) => out.push_str(&v),
            Err(_) => {
                out.push('%');
                out.push_str(part);
                out.push('%');
            }
        }
    }
    out
}

pub fn cursors_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Microsoft")
        .join("Windows")
        .join("Cursors")
        .join(FOLDER)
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
}
