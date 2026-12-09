
"""Instala el pack WoW Classic Cursors y lo aplica al usuario actual.
Uso:
  python install.py            -> instala archivos + registro + aplica
  python install.py --restore  -> vuelve al esquema previo (backup)
"""
import sys, os, json, shutil, ctypes, ctypes.wintypes as wt
import winreg
from pathlib import Path

BASE = str(Path(__file__).resolve().parent.parent)
PACK = os.path.join(BASE, "pack")
KEY = r"Control Panel\Cursors"
SCHEMES_KEY = r"Control Panel\Cursors\Schemes"
SCHEME_NAME = "WoW Classic Cursors"
FOLDER = "WoW_Classic_Cursors"

ORDER = ["Arrow","Help","AppStarting","Wait","Crosshair","IBeam","NWPen","No","SizeAll",
         "SizeNS","SizeWE","SizeNWSE","SizeNESW","UpArrow","Hand","Person","Pin"]

user32 = ctypes.WinDLL("user32", use_last_error=True)

def apply_cursors():
    SPI_SETCURSORS = 0x0057
    SPIF_UPDATEINIFILE, SPIF_SENDCHANGE = 0x01, 0x02
    # OJO: en Win11 SPI_SETCURSORS + SPIF_UPDATEINIFILE devuelve FALSE (err 6);
    # con SPIF_SENDCHANGE solo, funciona. El registro ya esta escrito.
    ok = user32.SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE)
    err = ctypes.get_last_error()
    # broadcast WM_SETTINGCHANGE
    WM_SETTINGCHANGE = 0x001A
    HWND_BROADCAST = 0xFFFF
    SMTO_ABORTIFHUNG = 0x0002
    res = wt.DWORD(0)
    user32.SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, ctypes.c_wchar_p("Control Panel\\Cursors"),
                               SMTO_ABORTIFHUNG, 1000, ctypes.byref(res))
    return bool(ok), err

def target_dir():
    base = os.environ.get("LOCALAPPDATA") or os.path.join(os.path.expanduser("~"), "AppData", "Local")
    return os.path.join(base, "Microsoft", "Windows", "Cursors", FOLDER)

def read_key():
    k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY, 0, winreg.KEY_READ)
    out = {"__default__": None}
    i = 0
    while True:
        try:
            n, v, t = winreg.EnumValue(k, i)
        except OSError:
            break
        out[n] = v; i += 1
    try:
        out["__default__"] = winreg.QueryValueEx(k, "")[0]
    except OSError:
        pass
    winreg.CloseKey(k)
    return out

def backup():
    data = read_key()
    path = os.path.join(PACK, "backup-cursors.json")
    json.dump(data, open(path, "w", encoding="utf-8"), indent=1)
    return path, data

def install():
    man = json.load(open(os.path.join(PACK, "manifest.json"), encoding="utf-8"))
    tdir = target_dir()
    os.makedirs(tdir, exist_ok=True)
    paths = {}
    for r in man["roles"]:
        src = os.path.join(PACK, r["file"])
        dst = os.path.join(tdir, r["file"])
        shutil.copy2(src, dst)
        paths[r["role"]] = dst
    missing = [x for x in ORDER if x not in paths]
    assert not missing, f"faltan roles: {missing}"

    bpath, prev = backup()
    k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY, 0, winreg.KEY_ALL_ACCESS)
    for role in ORDER:
        winreg.SetValueEx(k, role, 0, winreg.REG_EXPAND_SZ, paths[role])
    winreg.SetValueEx(k, "", 0, winreg.REG_SZ, SCHEME_NAME)
    winreg.SetValueEx(k, "Scheme Source", 0, winreg.REG_DWORD, 1)
    winreg.CloseKey(k)

    # guardar el esquema (17 rutas separadas por coma, en el orden de Windows)
    try:
        ks = winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, SCHEMES_KEY, 0, winreg.KEY_ALL_ACCESS)
    except OSError:
        ks = winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, SCHEMES_KEY, 0, winreg.KEY_ALL_ACCESS)
    winreg.SetValueEx(ks, SCHEME_NAME, 0, winreg.REG_EXPAND_SZ, ",".join(paths[r] for r in ORDER))
    winreg.CloseKey(ks)

    ok, err = apply_cursors()
    return {"dir": tdir, "files": len(paths), "applied": ok, "err": err,
            "backup": bpath, "previous_default": prev.get("__default__"),
            "previous_arrow": prev.get("Arrow")}

def restore():
    bpath = os.path.join(PACK, "backup-cursors.json")
    data = json.load(open(bpath, encoding="utf-8"))
    k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY, 0, winreg.KEY_ALL_ACCESS)
    for name, val in data.items():
        if name == "__default__":
            if val is not None: winreg.SetValueEx(k, "", 0, winreg.REG_SZ, val)
            continue
        if isinstance(val, int):
            winreg.SetValueEx(k, name, 0, winreg.REG_DWORD, val)
        else:
            winreg.SetValueEx(k, name, 0, winreg.REG_EXPAND_SZ, val)
    winreg.CloseKey(k)
    ok, err = apply_cursors()
    return {"restored": True, "from": bpath, "applied": ok, "err": err}

if __name__ == "__main__":
    if "--restore" in sys.argv:
        print(json.dumps(restore(), indent=1, ensure_ascii=False))
    else:
        print(json.dumps(install(), indent=1, ensure_ascii=False))