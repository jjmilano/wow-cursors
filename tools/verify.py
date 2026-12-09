#!/usr/bin/env python3
# -*- coding: utf-8 -*-
r"""Verifica el esquema "WoW Cursors" tal como quedo INSTALADO en Windows.

Es de solo lectura: NO escribe el registro ni modifica archivos. Lee:
  - app/assets/library.json                  (17 roles, entries con frames/hotspot)
  - %APPDATA%\WoWCursors\config.json         (assign rol -> cursor, last_applied)
  - HKCU\Control Panel\Cursors               (valor por rol, (default), Scheme Source)
  - HKCU\Control Panel\Cursors\Schemes       (valor "WoW Cursors")
  - %LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors   (archivos .cur/.ani)

Para cada uno de los 17 roles de app/src/winsys.rs (const ORDER) chequea:
  1. que el registro tenga un valor y que apunte a la carpeta WoWCursors;
  2. que el archivo exista y que su extension sea .ani si la entrada asignada
     tiene mas de un frame, o .cur si tiene uno (app/src/assets.rs);
  3. que el nombre sea "wow-<rol>-<cursor>.<ext>" (formato nuevo) o el formato
     viejo "wow-<rol>.<ext>" (se reporta como AVISO "legacy");
  4. que cargue de verdad con user32!LoadCursorFromFileW (ctypes);
  5. que parsee como .cur (ICONDIR con imagenes 16/24/32/48 y hotspot por
     imagen) o como .ani (RIFF ACON con un .cur por frame), que tenga frames,
     que las imagenes sean cuadradas de 16/24/32/48 (o multiplos de 32) y que
     el hotspot de la imagen de 32px sea exactamente el de library.json
     (tolerancia 0; si es .ani, frame por frame). Ver app/src/curwriter.rs.

Ademas valida el estado global: valor (default) del esquema, "Scheme Source",
`SchemesWoW Cursors` (17 rutas en el orden de ORDER), config.last_applied
y que no haya archivos wow-* huerfanos en la carpeta instalada.

Uso:
  python tools/verify.py          # reporte legible: una linea por rol + resumen
  python tools/verify.py --json   # el mismo reporte como JSON a stdout (sin archivos)

Sale con codigo 0 si no hay errores (los avisos no fallan) y 1 si hay errores
o drift. Usa solo la stdlib: winreg, ctypes, struct, json, argparse.
"""

import argparse
import ctypes
import json
import os
import re
import struct
import sys
from pathlib import Path

try:
    import winreg
except ImportError:  # pragma: no cover - verify.py es solo para Windows
    winreg = None

# ---------------------------------------------------------------------------
# Rutas y constantes. Espejo de las que usa la app:
#   app/src/winsys.rs    -> KEY, SCHEMES, SCHEME_NAME, FOLDER, ORDER
#   app/src/assets.rs    -> cursor_filename() / file_id()
#   app/src/model.rs     -> default_dim = 32
#   app/src/curwriter.rs -> tamanos 16/24/32/48, scaled_hotspot()
# ---------------------------------------------------------------------------
ROOT = Path(__file__).resolve().parent.parent
LIB_PATH = ROOT / "app" / "assets" / "library.json"
WINSYS_PATH = ROOT / "app" / "src" / "winsys.rs"

SCHEME_NAME = "WoW Cursors"
FOLDER = "WoWCursors"
KEY_CURSORS = r"Control Panel\Cursors"
KEY_SCHEMES = KEY_CURSORS + r"\Schemes"

# Copia de winsys::ORDER por si no se puede parsear el .rs (avisa igual).
FALLBACK_ORDER = [
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No",
    "SizeAll", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "UpArrow", "Hand",
    "Person", "Pin",
]

DEFAULT_DIM = 32          # model.rs: default de width/height si el JSON no los trae
CANON_ICON_SIZES = (16, 24, 32, 48)  # lo que escribe curwriter::build_cur

OK = "OK"
AVISO = "AVISO"
ERROR = "ERROR"


# ---------------------------------------------------------------------------
# Helpers generales
# ---------------------------------------------------------------------------
def rel(path):
    """Ruta relativa al repo (para los mensajes); si esta fuera, la deja igual."""
    try:
        return str(Path(path).resolve().relative_to(ROOT))
    except (ValueError, OSError):
        return str(path)


def load_json(path):
    """Lee un JSON. Devuelve (data, error)."""
    try:
        with open(path, "r", encoding="utf-8") as f:
            return json.load(f), None
    except FileNotFoundError:
        return None, "no existe {}".format(rel(path))
    except (OSError, ValueError) as exc:
        return None, "no pude leer {}: {}".format(rel(path), exc)


def _compact(items, limit=5):
    """Achica una lista para los mensajes: 'a, b, c y N mas'."""
    text = [str(x) for x in items]
    if len(text) <= limit:
        return ", ".join(text)
    return ", ".join(text[:limit]) + " y {} mas".format(len(text) - limit)


def _norm_path(value):
    """Normaliza una ruta para comparar (variables de entorno, mayusculas, ..)."""
    value = os.path.expandvars((value or "").strip())
    if not value:
        return ""
    return os.path.normcase(os.path.normpath(value))


def cursors_dir():
    r"""Carpeta instalada: %LOCALAPPDATA%\Microsoft\Windows\Cursors\WoWCursors."""
    base = os.environ.get("LOCALAPPDATA")
    return (Path(base) if base else Path(".")) / "Microsoft" / "Windows" / "Cursors" / FOLDER


def config_path():
    r"""Config de la app: %APPDATA%\WoWCursors\config.json."""
    base = os.environ.get("APPDATA")
    return (Path(base) if base else Path(".")) / "WoWCursors" / "config.json"


# ---------------------------------------------------------------------------
# Lectura del registro (solo lectura, sin admin: HKCU)
# ---------------------------------------------------------------------------
def _qvalue(key, name):
    """QueryValueEx que no revienta si el valor no existe: devuelve (valor, tipo)."""
    try:
        return winreg.QueryValueEx(key, name)
    except OSError:
        return None, None


def read_registry(order):
    r"""Lee HKCU\Control Panel\Cursors. Devuelve (dict, error)."""
    if winreg is None:
        return None, "winreg no disponible (esto no es Windows?)"
    info = {"roles": {}, "default": "", "scheme_source": None, "types": {}}
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY_CURSORS, 0, winreg.KEY_READ) as key:
            for role in order:
                value, vtype = _qvalue(key, role)
                info["roles"][role] = "" if value is None else str(value)
                info["types"][role] = vtype
            value, _ = _qvalue(key, "")
            info["default"] = "" if value is None else str(value)
            value, _ = _qvalue(key, "Scheme Source")
            info["scheme_source"] = value
    except OSError as exc:
        return None, "no pude abrir HKCU\\{}: {}".format(KEY_CURSORS, exc)
    return info, None


def read_scheme_value():
    r"""Lee el valor HKCU\...\Schemes\WoW Cursors. Devuelve (valor, error)."""
    if winreg is None:
        return None, "winreg no disponible (esto no es Windows?)"
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY_SCHEMES, 0, winreg.KEY_READ) as key:
            value, _ = _qvalue(key, SCHEME_NAME)
            if value is None:
                return None, "no existe el valor '{}'".format(SCHEME_NAME)
            return str(value), None
    except FileNotFoundError:
        return None, "no existe la clave HKCU\\{}".format(KEY_SCHEMES)
    except OSError as exc:
        return None, "no pude abrir HKCU\\{}: {}".format(KEY_SCHEMES, exc)


# ---------------------------------------------------------------------------
# ORDER, nombres de archivo y hotspot: espejo de la app
# ---------------------------------------------------------------------------
def read_order():
    """Lee const ORDER de app/src/winsys.rs. Devuelve (roles, aviso, origen)."""
    try:
        src = WINSYS_PATH.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        return list(FALLBACK_ORDER), "no pude leer winsys.rs ({}); uso la lista fija".format(exc), "lista fija"
    match = re.search(
        r"const\s+ORDER\s*:\s*\[\s*&str\s*;\s*(\d+)\s*\]\s*=\s*\[(.*?)\]\s*;",
        src, re.S)
    if not match:
        return list(FALLBACK_ORDER), "no pude parsear const ORDER de winsys.rs; uso la lista fija", "lista fija"
    declarados = int(match.group(1))
    roles = re.findall(r'"([^"]+)"', match.group(2))
    if declarados != len(roles) or len(roles) != 17:
        return (roles or list(FALLBACK_ORDER),
                "ORDER declara [&str; {}] pero tiene {} ids".format(declarados, len(roles)),
                rel(WINSYS_PATH))
    return roles, None, rel(WINSYS_PATH)


def file_id(entry_id):
    """Igual que assets::file_id: id seguro para un nombre de archivo."""
    out = []
    for ch in entry_id:
        if ch.isascii() and (ch.isalnum() or ch in "-_"):
            out.append(ch.lower())
        else:
            out.append("_")
    return "".join(out)


def _entry_frames(entry):
    frames = entry.get("frames") if isinstance(entry, dict) else None
    return frames if isinstance(frames, list) else []


def entry_ext(entry):
    """Extension que escribe la app: .ani si tiene >1 frame, .cur si no."""
    return "ani" if len(_entry_frames(entry)) > 1 else "cur"


def cursor_filename(role_id, entry):
    """Nombre nuevo: wow-<rol>-<cursor>.<ext> (assets::cursor_filename)."""
    return "wow-{}-{}.{}".format(role_id.lower(), file_id(entry.get("id", "")), entry_ext(entry))


def scaled_hotspot(value, src, dst):
    """Igual que curwriter::scaled_hotspot (para artes que no sean 32x32)."""
    if src <= 0 or dst <= 0:
        return value
    return min(int(value) * dst // src, dst - 1)


def expected_hotspot(entry):
    """Hotspot esperado de la imagen de 32px, o None si el JSON es invalido."""
    try:
        hx, hy = entry.get("hotspot") or [0, 0]
        hx, hy = int(hx), int(hy)
        width = int(entry.get("width", DEFAULT_DIM) or DEFAULT_DIM)
        height = int(entry.get("height", DEFAULT_DIM) or DEFAULT_DIM)
    except (TypeError, ValueError):
        return None
    return scaled_hotspot(hx, width, 32), scaled_hotspot(hy, height, 32)


# ---------------------------------------------------------------------------
# Carga real con Windows (user32!LoadCursorFromFileW)
# ---------------------------------------------------------------------------
_USER32 = None


def load_cursor_from_file(path):
    """Carga el .cur/.ani con user32. Devuelve (ok, detalle_de_error)."""
    global _USER32
    if not hasattr(ctypes, "WinDLL"):
        return False, "ctypes.WinDLL no disponible (esto no es Windows?)"
    if _USER32 is None:
        _USER32 = ctypes.WinDLL("user32", use_last_error=True)
        _USER32.LoadCursorFromFileW.restype = ctypes.c_void_p
        _USER32.LoadCursorFromFileW.argtypes = [ctypes.c_wchar_p]
    handle = _USER32.LoadCursorFromFileW(str(path))
    err = ctypes.get_last_error()
    if handle:
        return True, None
    return False, "error Win32 {}".format(err)


# ---------------------------------------------------------------------------
# Parser .cur / .ani (espejo de curwriter.rs)
# ---------------------------------------------------------------------------
class CursorParseError(Exception):
    """El archivo no tiene el formato .cur/.ani que escribe la app."""


def _parse_cur_images(blob):
    """Parsea un blob .cur y devuelve la lista de imagenes del ICONDIR."""
    if len(blob) < 6:
        raise CursorParseError("archivo demasiado corto ({} bytes)".format(len(blob)))
    _reserved, ctype, count = struct.unpack_from("<HHH", blob, 0)
    if ctype != 2:
        raise CursorParseError("no es un .cur (ICONDIR type={})".format(ctype))
    if count == 0:
        raise CursorParseError("ICONDIR sin imagenes")
    images = []
    for idx in range(count):
        off_dir = 6 + 16 * idx
        if off_dir + 16 > len(blob):
            raise CursorParseError("entrada {} del ICONDIR truncada".format(idx))
        bw, bh, _colors, _res, hx, hy, size, off = struct.unpack_from("<BBBBHHII", blob, off_dir)
        w = bw or 256       # en el ICONDIR un 0 significa 256
        h = bh or 256
        if size < 40 or off + size > len(blob):
            raise CursorParseError("imagen {} fuera del archivo (off={}, size={})".format(idx, off, size))
        dib = blob[off:off + size]
        hdr, dib_w, dib_h2, _planes, bpp, compression = struct.unpack_from("<IiiHHI", dib, 0)
        if hdr < 40:
            raise CursorParseError("imagen {}: DIB con header de {} bytes".format(idx, hdr))
        if compression != 0:
            raise CursorParseError("imagen {}: DIB comprimido (compression={})".format(idx, compression))
        if bpp not in (24, 32):
            raise CursorParseError("imagen {}: {} bpp no soportado".format(idx, bpp))
        dib_h = abs(dib_h2) // 2   # el DIB de un cursor guarda XOR+AND: alto real = h/2
        if dib_w <= 0 or dib_h <= 0:
            raise CursorParseError("imagen {}: dimension invalida {}x{}".format(idx, dib_w, dib_h))
        # bytes esperados: header + pixeles XOR + mascara AND (filas alineadas a 4)
        xor_row = dib_w * (bpp // 8)
        and_stride = ((dib_w + 31) // 32) * 4
        need = hdr + xor_row * dib_h + and_stride * dib_h
        if len(dib) < need:
            raise CursorParseError("imagen {}: DIB truncado ({} de {} bytes)".format(idx, len(dib), need))
        images.append({
            "w": w, "h": h, "hx": hx, "hy": hy,
            "dib_w": dib_w, "dib_h": dib_h, "bpp": bpp,
        })
    return images


def _iter_chunks(buf, start, end):
    """Itera los chunks RIFF (id, body) entre start y end."""
    pos = start
    while pos + 8 <= end:
        cid = bytes(buf[pos:pos + 4])
        size = struct.unpack_from("<I", buf, pos + 4)[0]
        body_start = pos + 8
        body_end = body_start + size
        if body_end > end:
            raise CursorParseError(
                "chunk {} truncado (faltan {} bytes)".format(cid.decode("latin-1", "replace"),
                                                             body_end - end))
        yield cid, buf[body_start:body_end]
        pos = body_end + (size & 1)   # los chunks impares van con byte de relleno


def _parse_ani(data):
    """Parsea un .ani RIFF ACON: chunks anih + LIST fram con .cur por frame."""
    if len(data) < 12 or data[8:12] != b"ACON":
        raise CursorParseError("RIFF sin form type ACON")
    frames = []
    anih_frames = None
    riff_ok = struct.unpack_from("<I", data, 4)[0] + 8 == len(data)
    for cid, body in _iter_chunks(data, 12, len(data)):
        if cid == b"anih" and len(body) >= 36:
            anih_frames = struct.unpack_from("<I", body, 4)[0]
        elif cid == b"LIST" and body[:4] == b"fram":
            for sid, sbody in _iter_chunks(body, 4, len(body)):
                if sid == b"icon":
                    frames.append(_parse_cur_images(sbody))
    if not frames:
        raise CursorParseError("el .ani no tiene frames 'icon'")
    return {"kind": "ani", "frames": frames, "anih_frames": anih_frames, "riff_ok": riff_ok}


def parse_cursor_bytes(data):
    """Parsea bytes .cur o .ani. Devuelve {kind, frames, anih_frames, riff_ok}."""
    if data[:4] == b"RIFF":
        return _parse_ani(data)
    return {"kind": "cur", "frames": [_parse_cur_images(data)], "anih_frames": None, "riff_ok": None}


# ---------------------------------------------------------------------------
# Listado de la carpeta instalada
# ---------------------------------------------------------------------------
def list_wow_files(directory):
    """Nombres wow-*.cur/.ani de la carpeta. Devuelve (lista, error)."""
    try:
        if not directory.is_dir():
            return [], "no existe la carpeta {}".format(directory)
        names = []
        for item in directory.iterdir():
            if not item.is_file():
                continue
            low = item.name.lower()
            if low.startswith("wow-") and (low.endswith(".cur") or low.endswith(".ani")):
                names.append(item.name)
        return sorted(names), None
    except OSError as exc:
        return [], "no pude listar {}: {}".format(directory, exc)


# ---------------------------------------------------------------------------
# Chequeo de un rol
# ---------------------------------------------------------------------------
def _push(lista, mensaje):
    """Agrega un mensaje sin repetirlo (varios frames pueden dar el mismo error)."""
    if mensaje not in lista:
        lista.append(mensaje)


def _size_ok(width, height):
    """Cuadrada y de 16/24/32/48 (lo que escribe la app) o multiplo de 32."""
    return width == height and (width in CANON_ICON_SIZES or width % 32 == 0)


def _finish(info):
    """Calcula el estado final del rol a partir de errores/avisos."""
    if info["errors"]:
        info["status"] = ERROR
    elif info["warnings"]:
        info["status"] = AVISO
    else:
        info["status"] = OK
    return info


def check_role(role, assigned, entry, reg_value, cdir):
    """Verifica un rol contra el registro y el archivo instalado.

    Devuelve un dict con status, motivos y los datos parseados del archivo.
    Separado de build_report() para poder testearlo sin tocar el registro.
    """
    errors, warnings = [], []
    info = {
        "role": role,
        "entry": assigned,
        "registry_value": reg_value or "",
        "expected_name": None,
        "file_name": None,
        "file_format": None,
        "exists": False,
        "loads": None,
        "kind": None,
        "frames": None,
        "image_sizes": [],
        "hotspot_32": [],
        "expected_hotspot": None,
        "status": OK,
        "errors": errors,
        "warnings": warnings,
    }

    if not assigned:
        errors.append("config.json no asigna un cursor para este rol")
    elif entry is None:
        errors.append("el cursor asignado '{}' no existe en library.json".format(assigned))

    expected_name = cursor_filename(role, entry) if entry else None
    ext = entry_ext(entry) if entry else None
    info["expected_name"] = expected_name
    if entry:
        hot = expected_hotspot(entry)
        if hot is None:
            warnings.append("library.json: hotspot invalido en '{}' (no puedo comparar)".format(assigned))
        info["expected_hotspot"] = list(hot) if hot else None

    # 1) valor del registro
    value = os.path.expandvars((reg_value or "").strip())
    if not value:
        errors.append("sin valor en HKCU\\{} para este rol".format(KEY_CURSORS))
        return _finish(info)
    path = Path(value)
    name = path.name.lower()
    info["file_name"] = path.name

    # 2) formato del nombre: nuevo, legacy o inesperado
    if expected_name:
        if name == expected_name:
            info["file_format"] = "nuevo"
        elif re.fullmatch(r"wow-" + re.escape(role.lower()) + r"\.(cur|ani)", name):
            info["file_format"] = "legacy"
            warnings.append("nombre legacy '{}' (sin id de cursor; la app ahora escribe '{}')"
                            .format(path.name, expected_name))
        else:
            info["file_format"] = "otro"
            errors.append("el registro apunta a '{}' en vez de '{}'".format(path.name, expected_name))
    else:
        info["file_format"] = "?"

    # 3) extension segun la cantidad de frames de la entrada asignada
    suffix = path.suffix.lower()
    ext_mismatch = bool(ext) and suffix != "." + ext
    if ext_mismatch:
        errors.append("extension '{}' pero la entrada '{}' tiene {} frame(s) (se esperaba .{})"
                      .format(suffix or "?", assigned, len(_entry_frames(entry)), ext))

    # 4) el archivo existe y esta en la carpeta que administra la app
    info["exists"] = path.is_file()
    if not info["exists"]:
        errors.append("no existe el archivo {}".format(path))
        return _finish(info)
    if _norm_path(str(path.parent)) != _norm_path(str(cdir)):
        errors.append("el archivo esta fuera de la carpeta esperada ({})".format(cdir))

    # 5) Windows lo tiene que poder cargar de verdad
    ok, load_err = load_cursor_from_file(path)
    info["loads"] = ok
    if not ok:
        errors.append("LoadCursorFromFileW fallo ({})".format(load_err))

    # 6) parseo del formato .cur / .ani
    try:
        data = path.read_bytes()
    except OSError as exc:
        errors.append("no pude leer el archivo: {}".format(exc))
        return _finish(info)
    try:
        parsed = parse_cursor_bytes(data)
    except CursorParseError as exc:
        errors.append("formato invalido: {}".format(exc))
        return _finish(info)

    frames = parsed["frames"]
    info["kind"] = parsed["kind"]
    info["frames"] = len(frames)
    info["image_sizes"] = sorted({im["w"] for fs in frames for im in fs if im["w"] == im["h"]})
    if not frames:
        errors.append("el archivo no tiene frames")
        return _finish(info)

    if parsed["kind"] == "ani":
        if parsed["anih_frames"] is not None and parsed["anih_frames"] != len(frames):
            warnings.append("el bloque anih declara {} frame(s) y hay {} icono(s)"
                            .format(parsed["anih_frames"], len(frames)))
        if parsed["riff_ok"] is False:
            warnings.append("el tamano declarado en la cabecera RIFF no coincide con el archivo")

    # 7) imagenes: cuadradas, tamano esperado y coherentes con el DIB
    malas, sin_32, dib_malos, bpps = [], [], [], set()
    for fi, images in enumerate(frames):
        if not images:
            errors.append("frame {}: sin imagenes".format(fi))
            continue
        for im in images:
            if not _size_ok(im["w"], im["h"]):
                if (im["w"], im["h"]) not in malas:
                    malas.append((im["w"], im["h"]))
            if (im["dib_w"], im["dib_h"]) != (im["w"], im["h"]):
                if (fi, im["w"], im["h"], im["dib_w"], im["dib_h"]) not in dib_malos:
                    dib_malos.append((fi, im["w"], im["h"], im["dib_w"], im["dib_h"]))
            if im["bpp"] != 32:
                bpps.add(im["bpp"])
        if not any(im["w"] == 32 and im["h"] == 32 for im in images):
            sin_32.append(fi)
    if malas:
        errors.append("imagenes de tamano inesperado: {} (se esperan cuadradas de 16/24/32/48 "
                      "o multiplos de 32)".format(", ".join("{}x{}".format(w, h) for w, h in malas[:4])))
    if sin_32:
        errors.append("frames sin imagen de 32x32: {}".format(_compact(sin_32)))
    if dib_malos:
        fi, w, h, dw, dh = dib_malos[0]
        errors.append("frame {}: el ICONDIR dice {}x{} pero el DIB mide {}x{}".format(fi, w, h, dw, dh))
    if bpps:
        warnings.append("bpp inesperado: {} (la app escribe 32)".format(
            ", ".join(str(b) for b in sorted(bpps))))

    # 8) hotspot de la imagen de 32px == library.json (tolerancia 0, frame por frame)
    esperado = expected_hotspot(entry) if entry else None
    hotspots, distintos = [], []
    for fi, images in enumerate(frames):
        img32 = next((im for im in images if im["w"] == 32 and im["h"] == 32), None)
        if img32 is None:
            continue
        hot = (img32["hx"], img32["hy"])
        hotspots.append([hot[0], hot[1]])
        if esperado is not None and hot != esperado:
            distintos.append((fi, hot))
    info["hotspot_32"] = hotspots
    if esperado is not None:
        info["expected_hotspot"] = list(esperado)
        if distintos:
            mostrados = ", ".join("frame {}: ({},{})".format(fi, hx, hy) for fi, (hx, hy) in distintos[:3])
            mas = "" if len(distintos) <= 3 else " y {} frame(s) mas".format(len(distintos) - 3)
            errors.append("hotspot de la imagen 32px distinto ({}; library.json: ({},{}))"
                          .format(mostrados + mas, esperado[0], esperado[1]))

    # 9) cantidad de frames del archivo vs la entrada (drift de build viejo)
    if entry and not ext_mismatch:
        n_entrada = len(_entry_frames(entry))
        if n_entrada and len(frames) != n_entrada:
            warnings.append("el archivo tiene {} frame(s) y la entrada '{}' declara {}"
                            .format(len(frames), assigned, n_entrada))

    return _finish(info)


# ---------------------------------------------------------------------------
# Chequeos globales
# ---------------------------------------------------------------------------
def build_report():
    """Arma el reporte completo (dict) con roles, chequeos globales y resumen."""
    order, order_warn, order_source = read_order()
    lib, lib_err = load_json(LIB_PATH)
    cfg, cfg_err = load_json(config_path())
    reg, reg_err = read_registry(order)
    scheme, scheme_err = read_scheme_value()
    cdir = cursors_dir()
    dir_files, dir_err = list_wow_files(cdir)

    entries = {}
    if isinstance(lib, dict):
        for e in lib.get("entries") or []:
            if isinstance(e, dict) and isinstance(e.get("id"), str):
                entries[e["id"]] = e
    assign = {}
    if isinstance(cfg, dict):
        raw = cfg.get("assign")
        if isinstance(raw, dict):
            assign = {k: v for k, v in raw.items() if isinstance(v, str)}

    # ---- roles ----
    roles_out = []
    for role in order:
        assigned = assign.get(role)
        entry = entries.get(assigned) if assigned else None
        reg_value = reg["roles"].get(role, "") if reg else ""
        roles_out.append(check_role(role, assigned, entry, reg_value, cdir))

    # ---- chequeos globales ----
    checks = []

    def check(name, status, detail):
        checks.append({"check": name, "status": status, "detail": detail})

    # winsys.rs ORDER (fuente de la lista de roles)
    if order_warn:
        check("winsys.rs ORDER", AVISO, order_warn)
    else:
        check("winsys.rs ORDER", OK, "{} roles leidos de {}".format(len(order), order_source))

    # variables de entorno
    faltan_env = [n for n in ("APPDATA", "LOCALAPPDATA") if not os.environ.get(n)]
    if faltan_env:
        check("variables de entorno", ERROR, "faltan: " + ", ".join(faltan_env))
    else:
        check("variables de entorno", OK, "APPDATA y LOCALAPPDATA definidas")

    # library.json: roles y cursores
    if lib is None:
        check("library.json", ERROR, lib_err)
    else:
        ids = [r.get("id") for r in lib.get("roles") or [] if isinstance(r, dict)]
        faltan = [r for r in order if r not in ids]
        sobran = [r for r in ids if r not in order]
        if faltan:
            check("library.json: roles", ERROR, "faltan: " + _compact(faltan))
        elif sobran:
            check("library.json: roles", ERROR, "roles de mas: " + _compact(sobran))
        elif len(ids) != len(order):
            check("library.json: roles", ERROR, "hay {} roles (se esperan {})".format(len(ids), len(order)))
        elif ids != order:
            check("library.json: roles", AVISO, "los ids estan pero en otro orden que ORDER")
        else:
            check("library.json: roles", OK, "{} roles con los ids de ORDER".format(len(ids)))
        if not entries:
            check("library.json: cursores", ERROR, "no hay cursores (entries)")
        else:
            check("library.json: cursores", OK, "{} cursores definidos".format(len(entries)))

    # config.json: assign de los 17 roles a cursores existentes
    if cfg is None:
        check("config.json: assign", ERROR, cfg_err)
    else:
        sin = [r for r in order if not assign.get(r)]
        malos = [r for r in order if assign.get(r) and assign[r] not in entries]
        if sin:
            check("config.json: assign", ERROR, "roles sin cursor: " + _compact(sin))
        elif malos:
            check("config.json: assign", ERROR, "apuntan a cursores inexistentes: " + _compact(malos))
        else:
            check("config.json: assign", OK, "{}/{} roles asignados a cursores existentes"
                  .format(len(order), len(order)))

    # registro: clave accesible
    if reg is None:
        check("registro HKCU", ERROR, reg_err)
    else:
        check("registro HKCU", OK, "HKCU\\{} accesible".format(KEY_CURSORS))

    # valor (default) del esquema activo
    if reg is None:
        check("esquema activo (default)", ERROR, "no pude leer el registro")
    elif reg["default"] == SCHEME_NAME:
        check("esquema activo (default)", OK, "'{}'".format(SCHEME_NAME))
    else:
        check("esquema activo (default)", ERROR, "el valor (default) es '{}' (se esperaba '{}')"
              .format(reg["default"], SCHEME_NAME))

    # Scheme Source == 1
    if reg is None:
        check("Scheme Source", ERROR, "no pude leer el registro")
    elif reg["scheme_source"] == 1:
        check("Scheme Source", OK, "1")
    elif reg["scheme_source"] is None:
        check("Scheme Source", ERROR, "no existe el valor")
    else:
        check("Scheme Source", ERROR, "es {!r} (se esperaba 1)".format(reg["scheme_source"]))

    # SchemesWoW Cursors: 17 rutas en el orden de ORDER, iguales al registro
    if scheme_err:
        check("Schemes\\WoW Cursors", ERROR, scheme_err)
    else:
        partes = [p.strip() for p in (scheme or "").split(",")]
        if len(partes) != len(order):
            check("Schemes\\WoW Cursors", ERROR, "tiene {} rutas (se esperan {})"
                  .format(len(partes), len(order)))
        else:
            mal = [role for role, parte in zip(order, partes)
                   if _norm_path(parte) != _norm_path(reg["roles"].get(role, "") if reg else "")]
            if mal:
                check("Schemes\\WoW Cursors", ERROR, "no coincide con el registro en: " + _compact(mal))
            else:
                check("Schemes\\WoW Cursors", OK,
                      "las {} rutas coinciden con los valores por rol, en el orden de ORDER"
                      .format(len(order)))

    # config.last_applied
    if cfg is None:
        check("config.json: last_applied", ERROR, cfg_err)
    else:
        valor = str(cfg.get("last_applied") or "")
        if valor == SCHEME_NAME:
            check("config.json: last_applied", OK, "'{}'".format(SCHEME_NAME))
        else:
            check("config.json: last_applied", ERROR, "es '{}' (se esperaba '{}')"
                  .format(valor, SCHEME_NAME))

    # carpeta instalada y archivos huerfanos
    referenciados = set()
    if reg is not None:
        for role in order:
            value = os.path.expandvars((reg["roles"].get(role) or "").strip())
            if value:
                referenciados.add(Path(value).name.lower())
    esperados = set()
    for role in order:
        entry = entries.get(assign.get(role)) if assign.get(role) else None
        if entry:
            esperados.add(cursor_filename(role, entry))
    if dir_err:
        check("carpeta WoWCursors", ERROR, dir_err)
    else:
        huerfanos = [n for n in dir_files
                     if n.lower() not in esperados and n.lower() not in referenciados]
        if huerfanos:
            check("carpeta WoWCursors", ERROR, "{} huerfano(s) (ningun rol los usa): {}"
                  .format(len(huerfanos), _compact(huerfanos)))
        else:
            check("carpeta WoWCursors", OK, "{} archivo(s) wow-*.cur/.ani, sin huerfanos"
                  .format(len(dir_files)))

    # ---- resumen ----
    roles_ok = sum(1 for r in roles_out if r["status"] == OK)
    roles_warn = sum(1 for r in roles_out if r["status"] == AVISO)
    roles_err = sum(1 for r in roles_out if r["status"] == ERROR)
    glob_ok = sum(1 for c in checks if c["status"] == OK)
    glob_warn = sum(1 for c in checks if c["status"] == AVISO)
    glob_err = sum(1 for c in checks if c["status"] == ERROR)
    n_errores = roles_err + glob_err
    n_avisos = roles_warn + glob_warn
    summary = {
        "roles_total": len(roles_out),
        "roles_ok": roles_ok,
        "roles_warn": roles_warn,
        "roles_err": roles_err,
        "checks_total": len(checks),
        "checks_ok": glob_ok,
        "checks_warn": glob_warn,
        "checks_err": glob_err,
        "errors": n_errores,
        "warnings": n_avisos,
    }
    return {
        "ok": n_errores == 0,
        "exit_code": 0 if n_errores == 0 else 1,
        "environment": {
            "library": rel(LIB_PATH),
            "config": str(config_path()),
            "cursors_dir": str(cdir),
            "registry": "HKCU\\" + KEY_CURSORS,
            "schemes_registry": "HKCU\\" + KEY_SCHEMES,
            "order_source": order_source,
        },
        "global": checks,
        "roles": roles_out,
        "summary": summary,
    }


# ---------------------------------------------------------------------------
# Salida
# ---------------------------------------------------------------------------
def _motivo_rol(info):
    """Texto corto con el motivo del estado del rol."""
    partes = list(info["errors"]) + list(info["warnings"])
    if not partes and info["status"] == OK:
        tamanos = "/".join(str(s) for s in info["image_sizes"]) or "?"
        hotspots = info["hotspot_32"]
        hot = "({},{})".format(hotspots[0][0], hotspots[0][1]) if hotspots else "-"
        partes.append("registro, nombre, extension y carga OK; {} frame(s); imagenes {}; hotspot {}"
                      .format(info["frames"], tamanos, hot))
    return "; ".join(partes)


def print_human(report):
    """Imprime el reporte legible (una linea por rol + resumen)."""
    env = report["environment"]
    print("Verificando el esquema instalado '{}' (solo lectura)".format(SCHEME_NAME))
    print("  library : {}".format(env["library"]))
    print("  config  : {}".format(env["config"]))
    print("  carpeta : {}".format(env["cursors_dir"]))
    print("  registro: {}".format(env["registry"]))
    print("  orden   : {}".format(env["order_source"]))
    print()

    print("Chequeos globales:")
    ancho_check = max([len(c["check"]) for c in report["global"]] + [8])
    for c in report["global"]:
        print("  [{:<5}] {:<{w}} {}".format(c["status"], c["check"], c["detail"], w=ancho_check))
    print()

    roles = report["roles"]
    ancho_rol = max([len(r["role"]) for r in roles] + [11])
    ancho_entry = max([len(r["entry"] or "-") for r in roles] + [12])
    ancho_file = max([len(r["file_name"] or "-") for r in roles] + [20])
    print("Roles ({}):".format(len(roles)))
    for r in roles:
        print("  [{:<5}] {:<{rw}} {:<{ew}} {:<{fw}} {}".format(
            r["status"], r["role"], r["entry"] or "-", r["file_name"] or "-", _motivo_rol(r),
            rw=ancho_rol, ew=ancho_entry, fw=ancho_file))
    print()

    s = report["summary"]
    print("Resumen: {}/{} roles OK, {} aviso(s), {} error(es)".format(
        s["roles_ok"], s["roles_total"], s["roles_warn"], s["roles_err"]))
    print("         chequeos globales: {}/{} OK, {} aviso(s), {} error(es)".format(
        s["checks_ok"], s["checks_total"], s["checks_warn"], s["checks_err"]))
    if report["ok"]:
        if s["warnings"]:
            print("RESULTADO: OK (con {} aviso(s); los avisos no fallan)".format(s["warnings"]))
        else:
            print("RESULTADO: OK")
    else:
        print("RESULTADO: FALLO ({} error(es) o drift)".format(s["errors"]))


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------
def parse_args(argv=None):
    ap = argparse.ArgumentParser(
        description="Verifica el esquema de cursores 'WoW Cursors' instalado en Windows "
                    "(solo lectura: no escribe registro ni archivos).")
    ap.add_argument("--json", action="store_true",
                    help="imprime el reporte como JSON en stdout (no escribe archivos)")
    return ap.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    report = build_report()
    if args.json:
        json.dump(report, sys.stdout, ensure_ascii=True, indent=2)
        print()
    else:
        print_human(report)
    return report["exit_code"]


if __name__ == "__main__":
    sys.exit(main())
