#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""rolemap.py - contact sheet de QA del mapeo rol de Windows -> cursor de WoW.

Lee app/assets/library.json y los PNG de app/assets/frames/, toma el orden de
los 17 roles de app/src/winsys.rs (const ORDER) y genera:

    preview/roles-final.png      contact sheet base
    preview/roles-final-2x.png   la misma composicion al doble

Cada celda muestra:
  * fondo del preview bicolor (#2b2b2b arriba / #e8e8e8 abajo),
  * el cursor a 32x32 nativo y un zoom 4x nearest-neighbor,
  * una cruz roja fina en el hotspot sobre el zoom 4x,
  * '<role id>' / label de Windows / 'cursor: <entry id>',
  * una tira con (hasta) 5 frames de animacion al 2x (1 frame si es estatico).

Uso:  python tools/rolemap.py

Solo lee library.json / frames / winsys.rs; escribe unicamente en preview/.
"""

from __future__ import annotations

import json
import math
import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

# ------------------------------------------------------------------ paths ---
BASE = Path(__file__).resolve().parent.parent
ASSETS = BASE / "app" / "assets"
LIB_PATH = ASSETS / "library.json"
FRAMES_DIR = ASSETS / "frames"
WINSYS_PATH = BASE / "app" / "src" / "winsys.rs"
PREVIEW_DIR = BASE / "preview"

# Unicas rutas absolutas permitidas: las fuentes de Windows (con fallback).
FONT_REG_PATH = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD_PATH = Path("C:/Windows/Fonts/segoeuib.ttf")

ART_SIZE = 32            # todos los frames de la libreria son PNG 32x32

# --------------------------------------------------------------- colores ---
BG_SHEET = (16, 16, 16)
BG_PREVIEW_DARK = (0x2B, 0x2B, 0x2B)
BG_PREVIEW_LIGHT = (0xE8, 0xE8, 0xE8)
BG_LABEL = (0x17, 0x17, 0x17)
BG_STRIP = (0x1B, 0x1B, 0x1B)
BORDER_CELL = (0x4A, 0x4A, 0x4A)
BORDER_WARN = (0xFF, 0x7A, 0x1A)
TXT_ID = (0xF4, 0xF4, 0xF4)
TXT_LABEL = (0x9F, 0xB3, 0xC8)
TXT_ENTRY = (0xD9, 0xB2, 0x5F)
TXT_META = (0xC9, 0xC9, 0xC9)
TXT_HOTSPOT = (0xFF, 0x9A, 0x9A)   # dato del hotspot, en rojo suave (liga con la cruz)
TXT_TITLE = (0xF2, 0xF2, 0xF2)
TXT_SUB = (0x9A, 0xA4, 0xAE)
TXT_OK = (0x7A, 0xC0, 0x7A)
TXT_WARN = (0xFF, 0xB0, 0x50)
HOTSPOT_RED = (0xFF, 0x2B, 0x2B)

# --------------------------------------------------------------- metrics ---
# Todas las medidas estan en "unidades base" y se multiplican por la escala s
# (1 = sheet normal, 2 = sheet 2x). Asi el texto queda nitido en ambas.
NATIVE = 32              # tamano nativo del arte
ZOOM = 128               # zoom 4x nearest
PREVIEW_H = 132          # banda de preview (bicolor)
LABEL_H = 58             # banda de etiquetas
STRIP_H = 70             # banda de la tira de frames (2x = 64 + aire)
CELL_W = 360
CELL_H = PREVIEW_H + LABEL_H + STRIP_H   # 260
STRIP_FRAME = 64         # frames de la tira al 2x
STRIP_GAP = 2
STRIP_MAX = 5
PAD = 14
GAP = 12
COLS = 4
TITLE_H = 56
FOOTER_H = 22

ZOOM_X = 10              # x del zoom dentro de la celda
ZOOM_Y = 2               # y del zoom dentro de la celda
NATIVE_X = ZOOM_X + ZOOM + 10     # 148
NATIVE_Y = PREVIEW_H / 2 - NATIVE / 2   # 50
LABEL_TEXT_X = 10
LABEL_Y1 = 3
LABEL_Y2 = 22
LABEL_Y3 = 38
INFO_Y1 = 11             # bloque de datos a la derecha del icono nativo
INFO_DY = 14
INFO_FONT = 10

# ---------------------------------------------------------------- fuentes ---
_FONT_CACHE: dict = {}
_FONT_FALLBACK_WARNED = False


def get_font(size: int, bold: bool = False):
    """Devuelve la fuente pedida; fallback a la default de PIL si no existe."""
    global _FONT_FALLBACK_WARNED
    key = (int(size), bool(bold))
    if key in _FONT_CACHE:
        return _FONT_CACHE[key]
    path = FONT_BOLD_PATH if bold else FONT_REG_PATH
    font = None
    try:
        font = ImageFont.truetype(str(path), int(size))
    except Exception:
        try:
            font = ImageFont.load_default(size=int(size))
        except TypeError:      # Pillow muy viejo
            font = ImageFont.load_default()
        if not _FONT_FALLBACK_WARNED:
            print(f"[rolemap] WARN: no se pudo cargar {path}; uso la fuente default de PIL")
            _FONT_FALLBACK_WARNED = True
    _FONT_CACHE[key] = font
    return font


def draw_text(draw, xy, text, font, fill, anchor="lt"):
    """draw.text con fallback por si la fuente no soporta anchors."""
    try:
        draw.text(xy, text, font=font, fill=fill, anchor=anchor)
    except (ValueError, TypeError):
        draw.text(xy, text, font=font, fill=fill)


# ------------------------------------------------------------ datos source ---
def read_order():
    """Lee la const ORDER de app/src/winsys.rs.

    Devuelve (ids, nota, issues). Si no se puede parsear devuelve (None, motivo, issues).
    """
    issues = []
    if not WINSYS_PATH.exists():
        return None, "winsys.rs no encontrado", [("WARN", f"no existe {rel(WINSYS_PATH)}; uso el orden de library.json")]
    src = WINSYS_PATH.read_text(encoding="utf-8", errors="replace")
    m = re.search(
        r"const\s+ORDER\s*:\s*\[\s*&str\s*;\s*(\d+)\s*\]\s*=\s*\[(.*?)\]\s*;",
        src,
        re.S,
    )
    if not m:
        return None, "ORDER no parseable", [("WARN", "no pude parsear const ORDER de winsys.rs; uso library.json")]
    declared = int(m.group(1))
    ids = re.findall(r'"([^"]+)"', m.group(2))
    if declared != len(ids):
        issues.append(("WARN", f"winsys.rs ORDER declara [&str; {declared}] pero tiene {len(ids)} ids"))
    note = "app/src/winsys.rs ORDER"
    return ids, note, issues


def rel(path: Path) -> str:
    try:
        return str(path.relative_to(BASE))
    except ValueError:
        return str(path)


def load_entry_frames(entry):
    """Carga y valida los frames de una entry. Devuelve (imgs, issues)."""
    issues = []
    eid = entry.get("id", "?")
    frame_refs = entry.get("frames") or []
    imgs = []
    for i, frame_rel in enumerate(frame_refs):
        p = ASSETS / frame_rel
        if not p.exists():
            issues.append(("ERROR", f"{eid}: falta el frame '{frame_rel}'"))
            continue
        try:
            im = Image.open(p)
            im.load()
            im = im.convert("RGBA")
        except Exception as exc:            # noqa: BLE001 - queremos reportar cualquier fallo
            issues.append(("ERROR", f"{eid}: no pude abrir '{frame_rel}': {exc}"))
            continue
        if im.size != (ART_SIZE, ART_SIZE):
            issues.append(("ERROR", f"{eid}: '{frame_rel}' mide {im.size[0]}x{im.size[1]} (esperado 32x32)"))
            im = im.resize((ART_SIZE, ART_SIZE), Image.LANCZOS)
        if im.getbbox() is None:
            issues.append(("WARN", f"{eid}: '{frame_rel}' esta 100% transparente"))
        imgs.append(im)

    n_refs = len(frame_refs)
    nframes = entry.get("nframes")
    if isinstance(nframes, int) and nframes != n_refs:
        issues.append(("WARN", f"{eid}: nframes={nframes} pero frames={n_refs}"))
    animated = bool(entry.get("animated"))
    if animated and n_refs < 2:
        issues.append(("WARN", f"{eid}: animated=true con {n_refs} frame(s)"))
    if not animated and n_refs > 1:
        issues.append(("WARN", f"{eid}: animated=false con {n_refs} frames"))
    delay = entry.get("delay", 0)
    if not isinstance(delay, (int, float)) or delay < 0:
        issues.append(("WARN", f"{eid}: delay invalido ({delay!r})"))
    hs = entry.get("hotspot") or [0, 0]
    if (
        not isinstance(hs, (list, tuple))
        or len(hs) != 2
        or any((not isinstance(v, int)) or v < 0 or v >= ART_SIZE for v in hs)
    ):
        issues.append(("WARN", f"{eid}: hotspot fuera de rango ({hs!r})"))
    # frames consecutivos identicos: sospechoso en una animacion
    if len(imgs) > 1:
        dup = [i for i in range(1, len(imgs)) if imgs[i].tobytes() == imgs[i - 1].tobytes()]
        if dup:
            issues.append(("WARN", f"{eid}: frame(s) duplicado(s) respecto al anterior: {dup}"))
        if all(im.tobytes() == imgs[0].tobytes() for im in imgs):
            issues.append(("WARN", f"{eid}: animacion con todos los frames identicos"))
    return imgs, issues


def sampled_indices(n: int, k: int = STRIP_MAX):
    """Hasta k indices repartidos uniformemente en 0..n-1 (sin repetir)."""
    if n <= 0:
        return []
    if n <= k:
        return list(range(n))
    if k == 1:
        return [0]
    idx = [round(i * (n - 1) / (k - 1)) for i in range(k)]
    out = []
    for i in idx:
        if i not in out:
            out.append(i)
    return out


# --------------------------------------------------------------- dibujo ---
def draw_cell(img, draw, x, y, s, role, entry, frames_by_entry, cell_issues):
    """Dibuja una celda de rol en (x, y) con escala s."""
    P = lambda v: int(round(v * s))   # noqa: E731
    cw, ch = P(CELL_W), P(CELL_H)
    pv = P(PREVIEW_H)
    half = P(PREVIEW_H / 2)

    # fondo bicolor del preview + bandas
    draw.rectangle([x, y, x + cw - 1, y + half - 1], fill=BG_PREVIEW_DARK)
    draw.rectangle([x, y + half, x + cw - 1, y + pv - 1], fill=BG_PREVIEW_LIGHT)
    draw.rectangle([x, y + pv, x + cw - 1, y + pv + P(LABEL_H) - 1], fill=BG_LABEL)
    draw.rectangle([x, y + pv + P(LABEL_H), x + cw - 1, y + ch - 1], fill=BG_STRIP)

    imgs = frames_by_entry.get(entry["id"], []) if entry else []
    eid = role.get("default", "?")

    if entry and imgs:
        native = imgs[0]
        # zoom 4x nearest-neighbor
        zx, zy = x + P(ZOOM_X), y + P(ZOOM_Y)
        zoom = native.resize((P(ZOOM), P(ZOOM)), Image.NEAREST)
        img.alpha_composite(zoom, (zx, zy))
        draw.rectangle([zx - 1, zy - 1, zx + P(ZOOM), zy + P(ZOOM)], outline=BORDER_CELL, width=max(1, s))

        # cursor nativo 32x32, centrado en la linea de corte del bicolor
        nx, ny = x + P(NATIVE_X), y + P(NATIVE_Y)
        img.alpha_composite(native, (nx, ny))
        draw.rectangle([nx - 1, ny - 1, nx + P(NATIVE), ny + P(NATIVE)], outline=BORDER_CELL, width=max(1, s))

        # cruz roja fina en el hotspot (sobre el zoom 4x)
        hs = entry.get("hotspot") or [0, 0]
        try:
            hx, hy = int(hs[0]), int(hs[1])
        except (TypeError, IndexError, ValueError):
            hx, hy = 0, 0
        hx = min(max(hx, 0), ART_SIZE - 1)
        hy = min(max(hy, 0), ART_SIZE - 1)
        cx = zx + P(hx * 4 + 2)
        cy = zy + P(hy * 4 + 2)
        lw = max(1, s)
        draw.line([(zx, cy), (zx + P(ZOOM) - 1, cy)], fill=HOTSPOT_RED, width=lw)
        draw.line([(cx, zy), (cx, zy + P(ZOOM) - 1)], fill=HOTSPOT_RED, width=lw)

        # tira de frames a 2x (1 frame si el cursor es estatico)
        strip = [imgs[i] for i in sampled_indices(len(imgs)) if i < len(imgs)]
        if strip:
            fw = P(STRIP_FRAME)
            total_w = len(strip) * fw + (len(strip) - 1) * P(STRIP_GAP)
            sx = x + (cw - total_w) // 2
            sy = y + pv + P(LABEL_H) + (P(STRIP_H) - fw) // 2
            for im in strip:
                frame = im.resize((fw, fw), Image.NEAREST)
                img.alpha_composite(frame, (sx, sy))
                draw.rectangle([sx - 1, sy - 1, sx + fw, sy + fw], outline=BORDER_CELL, width=1)
                sx += fw + P(STRIP_GAP)

        # bloque de datos del cursor, a la derecha del icono nativo
        n = len(entry.get("frames") or [])
        delay = entry.get("delay", 0)
        anim = bool(entry.get("animated")) or n > 1
        info = [
            f"hotspot ({hx},{hy})",
            f"delay {delay} ms",
            f"{n} frame" + ("" if n == 1 else "s") + (" · animado" if anim else " · estático"),
        ]
        ix = x + P(NATIVE_X + NATIVE + 14)
        info_cols = (TXT_HOTSPOT, TXT_META, TXT_META)
        for j, line in enumerate(info):
            draw_text(draw, (ix, y + P(INFO_Y1) + P(INFO_DY) * j), line,
                      get_font(P(INFO_FONT)), info_cols[j])
    else:
        draw_text(draw, (x + cw // 2, y + pv // 2), "SIN ENTRY", get_font(P(15), True), HOTSPOT_RED, anchor="mm")

    # etiquetas: role id / label de Windows / cursor: entry id
    ly = y + pv
    draw_text(draw, (x + P(LABEL_TEXT_X), ly + P(LABEL_Y1)), str(role.get("id", "?")),
              get_font(P(13), True), TXT_ID)
    draw_text(draw, (x + P(LABEL_TEXT_X), ly + P(LABEL_Y2)), str(role.get("label", "")),
              get_font(P(11)), TXT_LABEL)
    draw_text(draw, (x + P(LABEL_TEXT_X), ly + P(LABEL_Y3)), f"cursor: {eid}",
              get_font(P(10)), TXT_ENTRY)

    if cell_issues:
        draw_text(draw, (x + cw - P(10), y + P(5)), "ANOMALÍA",
                  get_font(P(9), True), BORDER_WARN, anchor="rt")

    border = BORDER_WARN if cell_issues else BORDER_CELL
    draw.rectangle([x, y, x + cw - 1, y + ch - 1], outline=border, width=max(1, s))


def build_sheet(s, cells, frames_by_entry, order_note, anomalies, out_name):
    """Arma el contact sheet completo a escala s. Devuelve (img, w, h)."""
    P = lambda v: int(round(v * s))   # noqa: E731
    cw, ch = P(CELL_W), P(CELL_H)
    rows = math.ceil(len(cells) / COLS) if cells else 1
    sheet_w = 2 * P(PAD) + COLS * cw + (COLS - 1) * P(GAP)
    sheet_h = P(TITLE_H) + P(PAD) + rows * ch + (rows - 1) * P(GAP) + P(FOOTER_H)

    img = Image.new("RGBA", (sheet_w, sheet_h), BG_SHEET + (255,))
    draw = ImageDraw.Draw(img)

    # cabecera
    draw_text(draw, (P(PAD), P(10)), "WoW Cursors — control de calidad del mapeo rol de Windows → cursor",
              get_font(P(20), True), TXT_TITLE)
    sub = (f"{len(cells)} roles · orden de {order_note} · arte nativo 32×32 + zoom 4× nearest · "
           f"cruz roja = hotspot · tira inferior = frames de animación (2×)")
    draw_text(draw, (P(PAD), P(38)), sub, get_font(P(10)), TXT_SUB)
    draw_text(draw, (sheet_w - P(PAD), P(12)), f"escala {s}×", get_font(P(10)), TXT_SUB, anchor="rt")
    draw.line([(0, P(TITLE_H) - 1), (sheet_w, P(TITLE_H) - 1)], fill=(47, 47, 47), width=max(1, s))

    for i, (role, entry, cell_issues) in enumerate(cells):
        cx = P(PAD) + (i % COLS) * (cw + P(GAP))
        cy = P(TITLE_H) + P(PAD) + (i // COLS) * (ch + P(GAP))
        draw_cell(img, draw, cx, cy, s, role, entry, frames_by_entry, cell_issues)

    # pie
    fy = sheet_h - P(FOOTER_H) + P(5)
    if anomalies:
        txt = f"{len(anomalies)} anomalía(s) detectada(s) — detalle en la consola"
        col = TXT_WARN
    else:
        txt = "Sin anomalías detectadas en el mapeo"
        col = TXT_OK
    draw_text(draw, (P(PAD), fy), txt, get_font(P(10)), col)
    draw_text(draw, (sheet_w - P(PAD), fy), f"{out_name} · {sheet_w}×{sheet_h} px · escala {s}×",
              get_font(P(10)), TXT_SUB, anchor="rt")
    return img, sheet_w, sheet_h


# ------------------------------------------------------------------ main ---
def main():
    if not LIB_PATH.exists():
        print(f"[rolemap] ERROR: no existe {rel(LIB_PATH)}", file=sys.stderr)
        return 1
    data = json.loads(LIB_PATH.read_text(encoding="utf-8"))
    lib_name = data.get("name", "?")
    roles = data.get("roles") or []
    entries_list = data.get("entries") or []
    entries = {e.get("id"): e for e in entries_list if e.get("id")}

    all_issues = []   # lista de (kind, mensaje): ERROR / WARN / INFO

    # ---- orden de los roles (winsys.rs ORDER, fallback library.json) ----
    order_ids, order_note, order_issues = read_order()
    all_issues.extend(order_issues)
    role_map = {r.get("id"): r for r in roles}
    lib_order = [r.get("id") for r in roles]

    if order_ids:
        order_ids = [i for i in order_ids if i in role_map] + [i for i in lib_order if i not in order_ids]
    else:
        order_ids = lib_order
        order_note = "library.json (fallback)"

    if [r.get("id") for r in roles] != [i for i in order_ids if i in role_map]:
        missing_src = [i for i in order_ids if i not in role_map]
        missing_lib = [i for i in lib_order if i not in order_ids]
        if missing_src:
            all_issues.append(("WARN", f"ORDER de winsys.rs pide roles que no existen en library.json: {missing_src}"))
        if missing_lib:
            all_issues.append(("WARN", f"roles de library.json que no estan en ORDER: {missing_lib}"))
        if not missing_src and not missing_lib:
            all_issues.append(("WARN", "el orden de winsys.rs ORDER difiere del orden de library.json (uso winsys.rs)"))

    ordered_roles = [role_map[i] for i in order_ids if i in role_map]

    # ---- frames + validacion de cada entry ----
    frames_by_entry = {}
    entry_issues = {}
    n_frames_refs = 0
    for e in entries_list:
        eid = e.get("id")
        n_frames_refs += len(e.get("frames") or [])
        imgs, issues = load_entry_frames(e)
        frames_by_entry[eid] = imgs
        if issues:
            entry_issues[eid] = issues
            all_issues.extend(issues)

    # ---- celdas: un rol de Windows -> su entry default ----
    cells = []
    unique_entries = []
    for role in ordered_roles:
        eid = role.get("default")
        entry = entries.get(eid)
        cell_issues = list(entry_issues.get(eid, []))
        if entry is None:
            msg = f"role {role.get('id')}: default '{eid}' no existe en entries"
            cell_issues.insert(0, ("ERROR", msg))
            all_issues.append(("ERROR", msg))
        elif eid not in unique_entries:
            unique_entries.append(eid)
        cells.append((role, entry, cell_issues))

    # ---- chequeos globales ----
    if len(ordered_roles) != 17:
        all_issues.append(("WARN", f"se esperaban 17 roles y hay {len(ordered_roles)}"))
    role_ids = [r.get("id") for r in ordered_roles]
    if len(set(role_ids)) != len(role_ids):
        all_issues.append(("WARN", "hay role ids duplicados"))
    for r in roles:
        for rec in r.get("recs") or []:
            if rec not in entries:
                all_issues.append(("WARN", f"role {r.get('id')}: rec '{rec}' no existe en entries"))
        if not r.get("label"):
            all_issues.append(("WARN", f"role {r.get('id')}: sin label de Windows"))

    referenced = {Path(fr).name for e in entries_list for fr in (e.get("frames") or [])}
    disk_pngs = {p.name for p in FRAMES_DIR.glob("*.png")} if FRAMES_DIR.exists() else set()
    unreferenced = sorted(disk_pngs - referenced)
    missing_disk = sorted(referenced - disk_pngs)
    if missing_disk:
        all_issues.append(("ERROR", f"{len(missing_disk)} PNG referenciados que no estan en frames/: {missing_disk[:6]}"))
    if unreferenced:
        all_issues.append(("INFO", f"{len(unreferenced)} PNG en frames/ sin referenciar (restos): {unreferenced[:6]}"))

    anomalies = [i for i in all_issues if i[0] in ("ERROR", "WARN")]

    # ---- render de las dos escalas ----
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
    outputs = []
    for s, name in ((1, "roles-final.png"), (2, "roles-final-2x.png")):
        img, w, h = build_sheet(s, cells, frames_by_entry, order_note, anomalies, name)
        out = PREVIEW_DIR / name
        img.convert("RGB").save(out, optimize=True)
        outputs.append((out, w, h, s))

    # ---- reporte ----
    print("[rolemap] WoW Cursors - QA del mapeo rol -> cursor")
    print(f"[rolemap] library : {rel(LIB_PATH)}  (name: {lib_name})")
    print(f"[rolemap] orden   : {order_note}")
    print(f"[rolemap] roles   : {len(ordered_roles)}  (Windows, en orden)")
    print(f"[rolemap] entries : {len(entries_list)} en library.json, {len(unique_entries)} unicos mostrados")
    print(f"[rolemap] frames  : {n_frames_refs} referenciados, {len(disk_pngs)} PNG en frames/")
    for out, w, h, s in outputs:
        size = out.stat().st_size
        print(f"[rolemap] OK       {rel(out)}  {size} bytes  ({w}x{h} px, escala {s}x)")

    errors = [i for i in all_issues if i[0] == "ERROR"]
    warns = [i for i in all_issues if i[0] == "WARN"]
    infos = [i for i in all_issues if i[0] == "INFO"]
    print(f"[rolemap] anomalias: {len(errors)} error(es), {len(warns)} warning(s), {len(infos)} info")
    for kind, msg in all_issues:
        print(f"  {kind:5s} {msg}")

    # datos para el reporte del agente
    print("\n[rolemap] detalle por rol:")
    for role, entry, cell_issues in cells:
        e = entry
        if e:
            n = len(e.get("frames") or [])
            print(f"  {role.get('id'):12s} -> {e.get('id'):22s} frames={n:2d} hotspot={e.get('hotspot')} "
                  f"delay={e.get('delay')} {'ANIM' if e.get('animated') else 'static'}"
                  + (f"  [{len(cell_issues)} issue(s)]" if cell_issues else ""))
        else:
            print(f"  {role.get('id'):12s} -> FALTA entry '{role.get('default')}'")
    return 0


if __name__ == "__main__":
    sys.exit(main())
