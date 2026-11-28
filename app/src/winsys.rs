//! Registro de Windows + aplicar el esquema de cursores.

use std::ffi::c_void;
use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_DWORD, REG_EXPAND_SZ, REG_SZ};
use winreg::RegKey;
use winreg::RegValue;

pub const KEY: &str = r"Control Panel\Cursors";
pub const SCHEMES: &str = r"Control Panel\Cursors\Schemes";
pub const SCHEME_NAME: &str = "WoW Cursors";
pub const FOLDER: &str = "WoWCursors";

pub const ORDER: [&str; 17] = [
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No",
    "SizeAll", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "UpArrow", "Hand", "Person", "Pin",
];

fn utf16_bytes(s: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    for u in s.encode_utf16() { bytes.extend_from_slice(&u.to_le_bytes()); }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn set_expand(key: &RegKey, name: &str, value: &str) -> std::io::Result<()> {
    key.set_raw_value(name, &RegValue { bytes: utf16_bytes(value), vtype: REG_EXPAND_SZ })
}

pub fn write_scheme(paths: &[(String, String)]) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for (role, path) in paths {
        set_expand(&key, role, path)?;
    }
    // nombre del esquema (valor por defecto)
    let _ = key.set_raw_value("", &RegValue { bytes: utf16_bytes(SCHEME_NAME), vtype: REG_SZ });
    let _ = key.set_raw_value("Scheme Source", &RegValue { bytes: 1u32.to_le_bytes().to_vec(), vtype: REG_DWORD });

    // guardar el esquema en la lista de esquemas de Windows (17 rutas en orden)
    let (skey, _) = hkcu.create_subkey(SCHEMES)?;
    let joined = ORDER
        .iter()
        .map(|r| paths.iter().find(|(k, _)| k == r).map(|(_, v)| v.clone()).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(",");
    set_expand(&skey, SCHEME_NAME, &joined)?;
    Ok(())
}

pub fn clear_scheme() -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(KEY, KEY_ALL_ACCESS)?;
    for role in ORDER {
        set_expand(&key, role, "")?;
    }
    let _ = key.set_raw_value("", &RegValue { bytes: utf16_bytes("Windows Default"), vtype: REG_SZ });
    Ok(())
}

pub fn read_current() -> Vec<(String, String)> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut out = Vec::new();
    if let Ok(key) = hkcu.open_subkey(KEY) {
        for role in ORDER {
            if let Ok(v) = key.get_value::<String, _>(role) {
                out.push((role.to_string(), v));
            }
        }
    }
    out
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

pub fn cursors_dir() -> std::path::PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    base.join("Microsoft").join("Windows").join("Cursors").join(FOLDER)
}
