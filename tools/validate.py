#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Valida que app/assets/library.json sea consistente con app/assets/frames/.

Uso:
  python tools/validate.py                       # valida <repo>/app/assets/library.json
  python tools/validate.py ruta/a/library.json   # valida otro library.json
  python tools/validate.py --no-pillow           # fuerza el decodificador PNG interno

Chequea:
  - roles: exactamente los 17 ids de Windows esperados, sin duplicados;
  - entries: ids unicos, frames no vacio, nframes == len(frames), hotspot y
    nframes con el tipo esperado;
  - cada frame: el archivo existe, es un PNG que decodifica y sus dimensiones
    reales coinciden con width/height declarados (default 32, igual que
    app/src/model.rs);
  - hotspot dentro de [0,width) x [0,height) y con alpha > 0 (pixel visible) en
    todos los frames de la entrada;
  - frames byte-identicos por sha1: dentro de una misma animacion se cuentan
    (ping-pong) y entre entries distintas se reportan como aviso;
  - cada rol: default y recs apuntan a entries existentes;
  - cada preset: roles y cursores referenciados existen.

El alpha se verifica con Pillow si esta instalado. Sin Pillow el script usa un
decodificador PNG interno (RGBA de 8 bits, sin interlace) y sigue chequeando lo
mismo. Sale con codigo 0 si todo esta OK y 1 si hay errores (los avisos no
fallan).
"""
import argparse
import hashlib
import json
import struct
import sys
import zlib
from pathlib import Path

try:
    import PIL
    from PIL import Image
except ImportError:  # sin Pillow se usa el decodificador PNG interno
    PIL = None
    Image = None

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


def _compact(items, limit=6):
    """Achica una lista para los mensajes: 'a, b, c y N mas'."""
    items = [str(x) for x in items]
    if len(items) <= limit:
        return ", ".join(items)
    return ", ".join(items[:limit]) + " y %d mas" % (len(items) - limit)


def _decode_png_rgba(path):
    """Decodifica un PNG RGBA de 8 bits sin interlace usando solo la stdlib.

    Es el fallback cuando Pillow no esta instalado. Devuelve (ancho, alto, bytes
    RGBA). No soporta otros PNG (paleta, 16 bits, interlazado).
    """
    data = path.read_bytes()
    if data[:8] != PNG_SIG:
        raise ValueError("no es un PNG valido (falta la firma)")
    pos = 8
    width = height = depth = ctype = interlace = None
    idat = bytearray()
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos:pos + 4])[0]
        ctag = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + length]
        if len(chunk) != length:
            raise ValueError("PNG truncado en el chunk %r" % ctag)
        pos += 12 + length
        if ctag == b"IHDR":
            width, height, depth, ctype, _comp, _filt, interlace = struct.unpack(
                ">IIBBBBB", chunk)
        elif ctag == b"IDAT":
            idat.extend(chunk)
        elif ctag == b"IEND":
            break
    if width is None:
        raise ValueError("PNG sin IHDR")
    if depth != 8 or ctype != 6 or interlace != 0:
        raise ValueError("PNG no soportado por el decodificador interno (se espera "
                         "RGBA de 8 bits sin interlace; instala Pillow)")
    raw = zlib.decompress(bytes(idat))
    stride = width * 4
    if len(raw) != (stride + 1) * height:
        raise ValueError("datos IDAT con largo inesperado")
    out = bytearray(width * height * 4)
    prev = bytearray(stride)
    ip = 0
    for y in range(height):
        ftype = raw[ip]
        ip += 1
        line = bytearray(raw[ip:ip + stride])
        ip += stride
        if ftype == 1:      # Sub
            for x in range(4, stride):
                line[x] = (line[x] + line[x - 4]) & 0xFF
        elif ftype == 2:    # Up
            for x in range(stride):
                line[x] = (line[x] + prev[x]) & 0xFF
        elif ftype == 3:    # Average
            for x in range(stride):
                left = line[x - 4] if x >= 4 else 0
                line[x] = (line[x] + ((left + prev[x]) >> 1)) & 0xFF
        elif ftype == 4:    # Paeth
            for x in range(stride):
                a = line[x - 4] if x >= 4 else 0
                b = prev[x]
                c = prev[x - 4] if x >= 4 else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 0xFF
        elif ftype != 0:    # 0 = None (sin filtro)
            raise ValueError("filtro PNG invalido: %d" % ftype)
        out[y * stride:(y + 1) * stride] = line
        prev = line
    return width, height, bytes(out)


def load_rgba(path, use_pillow=True):
    """Devuelve (ancho, alto, bytes RGBA) de un PNG decodificado completo."""
    if use_pillow and Image is not None:
        with Image.open(path) as im:
            im.load()
            rgba = im.convert("RGBA")
            return rgba.size[0], rgba.size[1], rgba.tobytes()
    return _decode_png_rgba(path)


def decoder_name(use_pillow=True):
    """Nombre del decodificador en uso (para el reporte)."""
    if use_pillow and Image is not None:
        return "Pillow %s" % getattr(PIL, "__version__", "?")
    return "interno (stdlib)"


def validate(lib_path, use_pillow=True):
    errors = []
    warnings = []
    stats = {"frames_ref": 0, "frames_checked": 0, "unique_files": 0,
             "dims_missing": 0, "presets": 0, "decoded": 0,
             "hotspots_checked": 0, "hotspot_frames": 0,
             "dup_intra": 0, "dup_inter": 0}
    # sha1 por archivo y sha1 -> [(entry, ruta)] para detectar frames identicos
    sha_by_file = {}
    refs_by_sha = {}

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

        # cada frame: existe, decodifica (PNG) y mide lo declarado
        decoded = []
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
                real_w, real_h, pixels = load_rgba(path, use_pillow)
            except (OSError, ValueError, zlib.error) as exc:
                err("%s: %s no decodifica (%s)" % (entry_name, rel, exc))
                continue
            stats["frames_checked"] += 1
            stats["decoded"] += 1
            if (real_w, real_h) != (w, h):
                err("%s: %s mide %dx%d, declarado %dx%d"
                    % (entry_name, rel, real_w, real_h, w, h))
            resolved = str(path.resolve())
            unique_files.add(resolved)
            if resolved not in sha_by_file:
                sha_by_file[resolved] = hashlib.sha1(path.read_bytes()).hexdigest()
            refs_by_sha.setdefault(sha_by_file[resolved], []).append((entry_name, rel))
            decoded.append((rel, real_w, real_h, pixels))

        # hotspot: dentro del frame y sobre un pixel visible en TODOS los frames
        hot = e.get("hotspot")
        if (not isinstance(hot, list) or len(hot) != 2
                or any(not isinstance(v, int) or isinstance(v, bool) for v in hot)):
            err("%s: hotspot invalido (%r)" % (entry_name, hot))
        else:
            hx, hy = hot
            if not (0 <= hx < w and 0 <= hy < h):
                err("%s: hotspot %s fuera de [0,%d)x[0,%d)"
                    % (entry_name, hot, w, h))
            elif decoded:
                stats["hotspots_checked"] += 1
                transparentes = []
                for rel, real_w, real_h, pixels in decoded:
                    if not (0 <= hx < real_w and 0 <= hy < real_h):
                        continue  # la discrepancia de tamano ya se reporto arriba
                    if pixels[(hy * real_w + hx) * 4 + 3] == 0:
                        transparentes.append(rel)
                    stats["hotspot_frames"] += 1
                if transparentes:
                    err("%s: hotspot %s transparente en %d frame(s): %s"
                        % (entry_name, hot, len(transparentes),
                           _compact(transparentes)))

    # ---------- frames byte-identicos (sha1) ----------
    for sha in sorted(refs_by_sha):
        refs = refs_by_sha[sha]
        if len(refs) < 2:
            continue
        if len({name for name, _ in refs}) == 1:
            # dentro de una misma animacion (p. ej. ping-pong) es esperado
            stats["dup_intra"] += 1
        else:
            stats["dup_inter"] += 1
            warnings.append("PNG identicos entre entries distintas: %s"
                            % _compact(["%s/%s" % (name, rel) for name, rel in refs]))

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
    print("frames : %d referencias, %d archivos unicos, %d decodificados"
          % (stats["frames_ref"], len(unique_files), stats["frames_checked"]))
    print("decoder: %s" % decoder_name(use_pillow))
    print("hotspot: %d entries con alpha > 0 en el hotspot, %d frames"
          % (stats["hotspots_checked"], stats["hotspot_frames"]))
    if stats["dims_missing"]:
        print("nota   : %d entries sin width/height declarados; se asume %d (default de la app)"
              % (stats["dims_missing"], DEFAULT_DIM))
    print("presets: %d" % stats["presets"])
    print("dups   : %d grupo(s) repetidos dentro de una animacion, %d entre entries distintas"
          % (stats["dup_intra"], stats["dup_inter"]))

    if warnings:
        print()
        print("%d AVISO(S):" % len(warnings))
        for aviso in warnings[:20]:
            print("  -", aviso)
        if len(warnings) > 20:
            print("  ... y %d mas" % (len(warnings) - 20))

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
    ap.add_argument("--no-pillow", action="store_true",
                    help="fuerza el decodificador PNG interno (sin Pillow); "
                         "util para probar el fallback")
    args = ap.parse_args()
    lib_path = (Path(args.library).resolve() if args.library else DEFAULT_LIB.resolve())
    return validate(lib_path, use_pillow=not args.no_pillow)


if __name__ == "__main__":
    sys.exit(main())
