#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Valida que app/assets/library.json sea consistente con app/assets/frames/.

Uso:
  python tools/validate.py                       # valida <repo>/app/assets/library.json
  python tools/validate.py ruta/a/library.json   # valida otro library.json

Chequea:
  - roles: exactamente los 17 ids de Windows esperados, sin duplicados;
  - entries: ids unicos, frames no vacio, nframes == len(frames);
  - cada frame: el archivo existe y sus dimensiones reales (PNG) coinciden con
    width/height declarados (default 32, igual que app/src/model.rs);
  - hotspot dentro de [0,width) x [0,height);
  - cada rol: default y recs apuntan a entries existentes;
  - cada preset: roles y cursores referenciados existen.

Sale con codigo 0 si todo esta OK y 1 si hay errores. No necesita Pillow.
"""
import argparse
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_LIB = ROOT / "app" / "assets" / "library.json"

# default de width/height en app/src/model.rs (fn default_dim)
DEFAULT_DIM = 32

# ids de los 17 roles de cursor de Windows
WINDOWS_ROLES = [
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No",
    "SizeAll", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "UpArrow", "Hand",
    "Person", "Pin",
]

PNG_SIG = b"\x89PNG\r\n\x1a\n"


def png_size(path):
    """Devuelve (ancho, alto) leyendo el IHDR del PNG. Lanza ValueError si no es PNG."""
    with open(path, "rb") as f:
        head = f.read(24)  # firma (8) + len (4) + 'IHDR' (4) + w (4) + h (4)
    if len(head) < 24 or head[:8] != PNG_SIG or head[12:16] != b"IHDR":
        raise ValueError("no es un PNG valido (falta la firma o el IHDR)")
    return struct.unpack(">II", head[16:24])


def validate(lib_path):
    errors = []
    stats = {"frames_ref": 0, "frames_checked": 0, "unique_files": 0,
             "dims_missing": 0, "presets": 0}

    def err(msg):
        errors.append(msg)

    try:
        lib = json.loads(lib_path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        print("ERROR: no existe el archivo:", lib_path)
        return 1
    except json.JSONDecodeError as e:
        print("ERROR: JSON invalido en", lib_path, "->", e)
        return 1
    if not isinstance(lib, dict):
        print("ERROR: la raiz del library.json no es un objeto")
        return 1

    assets = lib_path.parent
    roles = lib.get("roles")
    entries = lib.get("entries")
    presets = lib.get("presets", [])
    if not isinstance(roles, list):
        err("library.json: falta la lista 'roles'")
        roles = []
    if not isinstance(entries, list):
        err("library.json: falta la lista 'entries'")
        entries = []
    if not isinstance(presets, list):
        err("library.json: 'presets' no es una lista")
        presets = []

    # ---------- roles ----------
    role_ids = []
    for r in roles:
        if not isinstance(r, dict):
            err("roles: hay un elemento que no es un objeto")
            continue
        rid = r.get("id")
        if not isinstance(rid, str) or not rid:
            err("roles: hay un rol sin id")
            continue
        if rid in role_ids:
            err("rol duplicado: %s" % rid)
        role_ids.append(rid)
    rol_dups = {x for x in role_ids if role_ids.count(x) > 1}
    if len(roles) != len(WINDOWS_ROLES):
        err("se esperaban %d roles, hay %d" % (len(WINDOWS_ROLES), len(roles)))
    missing = [x for x in WINDOWS_ROLES if x not in role_ids]
    extra = sorted({x for x in role_ids if x not in WINDOWS_ROLES})
    if missing:
        err("roles faltantes: %s" % ", ".join(missing))
    if extra:
        err("roles inesperados: %s" % ", ".join(extra))

    # ---------- entries ----------
    entry_ids = []
    unique_files = set()
    for i, e in enumerate(entries):
        if not isinstance(e, dict):
            err("entries[%d]: no es un objeto" % i)
            continue
        eid = e.get("id")
        if not isinstance(eid, str) or not eid:
            err("entries[%d]: sin id" % i)
            eid = "entries[%d]" % i
        elif eid in entry_ids:
            err("entry duplicado: %s" % eid)
        else:
            entry_ids.append(eid)
        entry_name = eid

        # dimensiones declaradas (la app asume 32 si el campo falta)
        w = e.get("width", DEFAULT_DIM)
        h = e.get("height", DEFAULT_DIM)
        if "width" not in e or "height" not in e:
            stats["dims_missing"] += 1
        for field, val in (("width", w), ("height", h)):
            if not isinstance(val, int) or isinstance(val, bool) or val <= 0:
                err("%s: %s invalido (%r)" % (entry_name, field, val))
                if field == "width":
                    w = DEFAULT_DIM
                else:
                    h = DEFAULT_DIM

        # frames
        frames = e.get("frames")
        if not isinstance(frames, list) or not frames:
            err("%s: frames vacio o invalido" % entry_name)
            frames = []
        nframes = e.get("nframes")
        if not isinstance(nframes, int) or isinstance(nframes, bool):
            err("%s: nframes invalido (%r)" % (entry_name, nframes))
        elif nframes != len(frames):
            err("%s: nframes=%d pero len(frames)=%d" % (entry_name, nframes, len(frames)))

        # cada frame: existe, es PNG y mide lo declarado
        for rel in frames:
            stats["frames_ref"] += 1
            if not isinstance(rel, str) or not rel:
                err("%s: frame con ruta invalida (%r)" % (entry_name, rel))
                continue
            path = assets / rel
            if not path.is_file():
                err("%s: no existe el frame %s" % (entry_name, rel))
                continue
            try:
                real = png_size(path)
            except (OSError, ValueError) as exc:
                err("%s: %s (%s)" % (entry_name, rel, exc))
                continue
            if real != (w, h):
                err("%s: %s mide %dx%d, declarado %dx%d"
                    % (entry_name, rel, real[0], real[1], w, h))
            stats["frames_checked"] += 1
            unique_files.add(str(path.resolve()))

        # hotspot dentro del frame
        hot = e.get("hotspot")
        if (not isinstance(hot, list) or len(hot) != 2
                or any(not isinstance(v, int) or isinstance(v, bool) for v in hot)):
            err("%s: hotspot invalido (%r)" % (entry_name, hot))
        else:
            hx, hy = hot
            if not (0 <= hx < w and 0 <= hy < h):
                err("%s: hotspot %s fuera de [0,%d)x[0,%d)"
                    % (entry_name, hot, w, h))

    entry_set = set(entry_ids)

    # ---------- referencias de roles ----------
    for r in roles:
        if not isinstance(r, dict):
            continue
        rid = r.get("id", "?")
        default = r.get("default")
        if not isinstance(default, str) or default not in entry_set:
            err("rol %s: default '%s' no existe" % (rid, default))
        recs = r.get("recs", [])
        if not isinstance(recs, list):
            err("rol %s: 'recs' no es una lista" % rid)
            continue
        for rec in recs:
            if rec not in entry_set:
                err("rol %s: recomendado '%s' no existe" % (rid, rec))

    # ---------- presets ----------
    for p in presets:
        if not isinstance(p, dict):
            err("presets: hay un elemento que no es un objeto")
            continue
        pid = p.get("id", "?")
        assign = p.get("assign")
        if not isinstance(assign, dict):
            err("preset %s: 'assign' no es un objeto rol->cursor" % pid)
            continue
        for rid, eid in assign.items():
            if rid not in role_ids:
                err("preset %s: rol '%s' no existe" % (pid, rid))
            if eid not in entry_set:
                err("preset %s: cursor '%s' (rol %s) no existe" % (pid, eid, rid))
    stats["presets"] = len(presets)

    # ---------- resumen ----------
    ok_roles = "OK" if (len(roles) == len(WINDOWS_ROLES) and not missing
                        and not extra and not rol_dups) else "ERROR"
    print("library:", lib_path)
    print("frames :", assets)
    print("roles  : %d (ids de Windows: %s)" % (len(roles), ok_roles))
    print("entries: %d (%d ids unicos)" % (len(entries), len(entry_set)))
    print("frames : %d referencias, %d archivos unicos, %d verificados (PNG + dimensiones)"
          % (stats["frames_ref"], len(unique_files), stats["frames_checked"]))
    if stats["dims_missing"]:
        print("nota   : %d entries sin width/height declarados; se asume %d (default de la app)"
              % (stats["dims_missing"], DEFAULT_DIM))
    print("presets: %d" % stats["presets"])

    if errors:
        print()
        print("%d ERROR(ES):" % len(errors))
        for e in errors[:60]:
            print("  -", e)
        if len(errors) > 60:
            print("  ... y %d mas" % (len(errors) - 60))
        print()
        print("FALLO: library.json NO es consistente con frames/")
        return 1

    print()
    print("OK: library.json es consistente con frames/")
    return 0


def main():
    ap = argparse.ArgumentParser(
        description="Valida app/assets/library.json contra app/assets/frames/.")
    ap.add_argument("library", nargs="?", default=None,
                    help="ruta al library.json (default: <repo>/app/assets/library.json)")
    args = ap.parse_args()
    lib_path = (Path(args.library).resolve() if args.library else DEFAULT_LIB.resolve())
    return validate(lib_path)


if __name__ == "__main__":
    sys.exit(main())
