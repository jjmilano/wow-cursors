//! Registro de Windows + aplicar el esquema de cursores.

use crate::model::Backup;
use std::collections::{BTreeMap, HashSet};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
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

/// Esquema vivo en el registro ahora mismo (valores por rol + nombre del esquema).
#[derive(Debug, Clone, Default)]
pub struct CurrentScheme {
    pub default_name: String,
    pub values: BTreeMap<String, String>,
}

pub fn read_current() -> CurrentScheme {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut out = CurrentScheme::default();
    let Ok(key) = hkcu.open_subkey_with_flags(KEY, KEY_READ) else {
        return out;
    };
    for role in ORDER {
        let v: String = key.get_value(role).unwrap_or_default();
        out.values.insert(role.to_string(), v);
    }
    out.default_name = key.get_value("").unwrap_or_default();
    out
}

/// Candidato a backup: lo que haya hoy, salvo que ya sea nuestro esquema WoW
/// (en ese caso no vale la pena guardarlo como "previo").
pub fn backup_candidate() -> Option<Backup> {
    let cur = read_current();
    let any = cur.values.values().any(|v| !v.is_empty());
    if !any {
        return None;
    }
    let ours = cur.default_name == SCHEME_NAME
        && cur
            .values
            .values()
            .all(|v| v.is_empty() || v.contains(FOLDER));
    if ours {
        return None;
    }
    Some(Backup {
        default_name: cur.default_name,
        values: cur.values,
    })
}

fn write_values(
    values: &BTreeMap<String, String>,
    default_name: &str,
    source: u32,
) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for role in ORDER {
        let v = values.get(role).map(|s| s.as_str()).unwrap_or("");
        set_expand(&key, role, v)?;
    }
    let _ = key.set_raw_value(
        "",
        &RegValue {
            bytes: utf16_bytes(default_name),
            vtype: REG_SZ,
        },
    );
    let _ = key.set_raw_value(
        "Scheme Source",
        &RegValue {
            bytes: source.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        },
    );
    Ok(())
}

/// Vuelve a escribir un backup previo del usuario.
pub fn restore_backup(backup: &Backup) -> std::io::Result<()> {
    let name = if backup.default_name.is_empty() {
        "Windows Default"
    } else {
        &backup.default_name
    };
    write_values(&backup.values, name, 1)?;
    // El esquema guardado "WoW Cursors" apuntaba a nuestros archivos: ya no aplica.
    delete_scheme_registration();
    Ok(())
}

fn delete_scheme_registration() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(skey) = hkcu.open_subkey_with_flags(SCHEMES, KEY_ALL_ACCESS) {
        let _ = skey.delete_value(SCHEME_NAME);
    }
}

pub fn write_scheme(paths: &[(String, String)]) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for (role, path) in paths {
        set_expand(&key, role, path)?;
    }
    let _ = key.set_raw_value(
        "",
        &RegValue {
            bytes: utf16_bytes(SCHEME_NAME),
            vtype: REG_SZ,
        },
    );
    let _ = key.set_raw_value(
        "Scheme Source",
        &RegValue {
            bytes: 1u32.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        },
    );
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

pub fn clear_scheme() -> std::io::Result<()> {
    let empty = BTreeMap::new();
    write_values(&empty, "Windows Default", 2)?;
    delete_scheme_registration();
    Ok(())
}

/// Borra los wow-*.cur/ani de la carpeta que no estan en `keep` (nombres de archivo).
/// Devuelve (cantidad borrada, nombres con error).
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
        let exe = std::env::current_exe()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        key.set_value(AUTOSTART_NAME, &format!("\"{}\" --apply", exe.display()))?;
    } else {
        let _ = key.delete_value(AUTOSTART_NAME);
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

/// Oculta la consola que Windows le asigna a un .exe de subsystem consola
/// cuando se abre desde el Explorador (sin esto aparece una ventana negra).
pub fn hide_console_if_gui() {
    unsafe {
        let hwnd = windows_sys::Win32::System::Console::GetConsoleWindow();
        if !hwnd.is_null() {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, 0);
        }
    }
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
