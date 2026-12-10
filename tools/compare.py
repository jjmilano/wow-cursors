#!/usr/bin/env python3
"""tools/compare.py - comparador pixel-perfect de capturas de WoW Cursors.

Compara dos capturas PNG del MISMO tamano (las que produce tools/shot.ps1:
1280x800 -> 1600x1000 px, 960x640 -> 1200x800, 860x540 -> 1075x675 a 125 %)
y responde: cuantos pixeles cambiaron, donde (regiones agrupadas) y deja una
imagen diff amplificada (rojo sobre gris) y recortes 2x opcionales.

Uso:
  python tools/compare.py a.png b.png
  python tools/compare.py a.png b.png --out preview/ui/diff.png
  python tools/compare.py a.png b.png --threshold 8 --regions
  python tools/compare.py a.png b.png --threshold 0 --json

Criterio de "pixel distinto": max(|dR|, |dG|, |dB|) > umbral (default 8/255).
Las regiones se agrupan en una grilla de tiles (16 px) con conectividad 8 y se
refinan al bounding box exacto de la mascara.

Salida: tabla legible (una linea por region) pensada para que la lea un agente.
Codigos de salida: 0 = identicas, 1 = distintas, 2 = error de uso/IO/PNG.
Requiere Pillow (PIL); no requiere numpy.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from collections import deque

try:
    from PIL import Image, ImageChops, ImageDraw, ImageStat
except Exception as exc:  # pragma: no cover - depende del entorno
    sys.stderr.write(
        "ERROR: falta Pillow (PIL).\n"
        "  Instalalo con: <python.exe> -m pip install pillow\n"
        "  (en esta maquina: C:/Users/jjmil/.dsh/dsh-runtimes/dsh-primary-runtime/"
        "dependencies/python/python.exe -m pip install pillow)\n"
        "detalle: " + str(exc) + "\n"
    )
    sys.exit(2)

DEFAULT_DIFF_OUT = "preview/ui/diff.png"
EXIT_SAME = 0
EXIT_DIFF = 1
EXIT_ERROR = 2


def die(message):
    sys.stderr.write("ERROR: " + message + "\n")
    sys.exit(EXIT_ERROR)


def load_rgb(path):
    if not os.path.isfile(path):
        die("no existe la imagen: " + path)
    try:
        with Image.open(path) as image:
            image.load()
            return image.convert("RGB")
    except Exception as exc:
        die("no pude leer/decodificar " + path + ": " + str(exc))


def channel_diff(a, b):
    """Mapa L con la diferencia maxima por canal (max(|dR|,|dG|,|dB|))."""
    diff = ImageChops.difference(a, b).convert("RGB")
    red, green, blue = diff.split()
    return ImageChops.lighter(ImageChops.lighter(red, green), blue)


def threshold_mask(diff, threshold):
    """L: 255 donde el pixel difiere mas que el umbral, 0 donde no."""
    limit = max(0, min(255, int(threshold)))
    return diff.point(lambda value: 255 if value > limit else 0)


def diff_stats(diff, mask, total_pixels):
    histogram = diff.histogram()
    nonzero = total_pixels - histogram[0]
    cumulative = 0
    p99 = 0
    if nonzero:
        for value in range(1, 256):
            cumulative += histogram[value]
            if cumulative >= nonzero * 0.99:
                p99 = value
                break
    mask_histogram = mask.histogram()
    differing = mask_histogram[255] if len(mask_histogram) > 255 else 0
    return {
        "differing_pixels": differing,
        "differing_pct": (100.0 * differing / total_pixels) if total_pixels else 0.0,
        "mean_abs": float(ImageStat.Stat(diff).mean[0]),
        "max_abs": int(diff.getextrema()[1]),
        "p99_abs": int(p99),
    }


def find_regions(mask, tile=16, min_pixels=1):
    """Agrupa los pixeles distintos en regiones: tiles conectados en 8, bbox exacta."""
    width, height = mask.size
    tiles_x = (width + tile - 1) // tile
    tiles_y = (height + tile - 1) // tile
    marked = bytearray(tiles_x * tiles_y)
    for ty in range(tiles_y):
        y0 = ty * tile
        y1 = min(height, y0 + tile)
        for tx in range(tiles_x):
            x0 = tx * tile
            x1 = min(width, x0 + tile)
            if mask.crop((x0, y0, x1, y1)).getbbox() is not None:
                marked[ty * tiles_x + tx] = 1

    visited = bytearray(tiles_x * tiles_y)
    regions = []
    for ty in range(tiles_y):
        for tx in range(tiles_x):
            index = ty * tiles_x + tx
            if not marked[index] or visited[index]:
                continue
            visited[index] = 1
            queue = deque([(tx, ty)])
            min_tx = max_tx = tx
            min_ty = max_ty = ty
            while queue:
                cx, cy = queue.popleft()
                min_tx = min(min_tx, cx)
                max_tx = max(max_tx, cx)
                min_ty = min(min_ty, cy)
                max_ty = max(max_ty, cy)
                for dy in (-1, 0, 1):
                    ny = cy + dy
                    if ny < 0 or ny >= tiles_y:
                        continue
                    for dx in (-1, 0, 1):
                        nx = cx + dx
                        if nx < 0 or nx >= tiles_x:
                            continue
                        neighbour = ny * tiles_x + nx
                        if marked[neighbour] and not visited[neighbour]:
                            visited[neighbour] = 1
                            queue.append((nx, ny))
            box = (
                min_tx * tile,
                min_ty * tile,
                min(width, (max_tx + 1) * tile),
                min(height, (max_ty + 1) * tile),
            )
            tight = mask.crop(box).getbbox()
            if tight is None:
                continue
            x0 = box[0] + tight[0]
            y0 = box[1] + tight[1]
            x1 = box[0] + tight[2]
            y1 = box[1] + tight[3]
            pixels = mask.crop((x0, y0, x1, y1)).histogram()[255]
            if pixels < min_pixels:
                continue
            regions.append({
                "bbox": [x0, y0, x1 - x0, y1 - y0],
                "pixels": pixels,
                "area": (x1 - x0) * (y1 - y0),
            })
    regions.sort(key=lambda region: (-region["pixels"], region["bbox"][1], region["bbox"][0]))
    return regions


def make_diff_image(a, diff, mask, amplify):
    """Diff amplificado: gris atenuado de A, rojo = magnitud de la diferencia."""
    gray = a.convert("L").point(lambda value: int(value * 0.45))
    amplified = diff.point(lambda value: min(255, int(value * amplify)))
    red = Image.new("L", a.size, 0)
    red.paste(Image.eval(amplified, lambda value: min(255, int(value + 80))), mask=mask)
    return Image.merge("RGB", [ImageChops.add(gray, red), gray, gray])


def annotate_diff(image, regions, limit):
    draw = ImageDraw.Draw(image)
    for number, region in enumerate(regions[:limit], 1):
        x, y, width, height = region["bbox"]
        draw.rectangle([x, y, x + width - 1, y + height - 1], outline=(0, 255, 255))
        text_y = y - 12 if y >= 12 else y + 2
        draw.text((x + 2, text_y), "#" + str(number), fill=(0, 255, 255))
    return image


def save_crops(a, b, regions, out_path, zoom, pad):
    """Recortes 2x lado a lado A | B de cada region (con borde de padding)."""
    stem = os.path.splitext(out_path)[0]
    written = []
    header = 16
    for number, region in enumerate(regions, 1):
        x, y, width, height = region["bbox"]
        left = max(0, x - pad)
        top = max(0, y - pad)
        right = min(a.width, x + width + pad)
        bottom = min(a.height, y + height + pad)
        crop_a = a.crop((left, top, right, bottom))
        crop_b = b.crop((left, top, right, bottom))
        crop_a = crop_a.resize((crop_a.width * zoom, crop_a.height * zoom), Image.NEAREST)
        crop_b = crop_b.resize((crop_b.width * zoom, crop_b.height * zoom), Image.NEAREST)
        canvas = Image.new("RGB", (crop_a.width * 2 + 4, crop_a.height + header), (32, 32, 32))
        canvas.paste(crop_a, (0, header))
        canvas.paste(crop_b, (crop_a.width + 4, header))
        ImageDraw.Draw(canvas).text(
            (2, 2),
            "#" + str(number) + "  A (ref) | B  bbox=" + ",".join(str(v) for v in region["bbox"]),
            fill=(255, 255, 255),
        )
        path = stem + "-r" + str(number).zfill(2) + "-2x.png"
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
        canvas.save(path)
        written.append(path)
    return written


def fmt_int(value):
    return format(int(value), ",d")


def build_report(args, a, b, stats, regions, files, identical):
    width, height = a.size
    lines = []
    lines.append("== compare.py  (" + str(a.width) + "x" + str(a.height) + " px)")
    lines.append("   A: " + args.a)
    lines.append("   B: " + args.b)
    lines.append(
        "   umbral: pixel distinto si max(|dR|,|dG|,|dB|) > "
        + str(args.threshold)
        + " ; regiones con tiles de "
        + str(args.tile)
        + " px"
    )
    lines.append(
        "   pixeles distintos: "
        + fmt_int(stats["differing_pixels"])
        + " de "
        + fmt_int(width * height)
        + " ("
        + format(stats["differing_pct"], ".4f")
        + " %)  |  diff max-canal: mean="
        + format(stats["mean_abs"], ".2f")
        + "  max="
        + str(stats["max_abs"])
        + "  p99(diff>0)="
        + str(stats["p99_abs"])
    )
    if regions:
        shown = min(len(regions), args.max_regions)
        lines.append("   regiones: " + fmt_int(len(regions)) + " (mostrando " + str(shown) + ")")
        lines.append("     #  bbox (x,y,w,h)            px distintos   % imagen   % region")
        for number, region in enumerate(regions[:shown], 1):
            x, y, region_w, region_h = region["bbox"]
            pct_image = 100.0 * region["pixels"] / (width * height)
            pct_region = 100.0 * region["pixels"] / region["area"] if region["area"] else 0.0
            lines.append(
                "     "
                + str(number).rjust(2)
                + "  "
                + (str(x) + "," + str(y) + "," + str(region_w) + "," + str(region_h)).ljust(20)
                + fmt_int(region["pixels"]).rjust(12)
                + "   "
                + format(pct_image, ".4f").rjust(8)
                + " %   "
                + format(pct_region, ".1f").rjust(6)
                + " %"
            )
        if len(regions) > shown:
            lines.append("     ... " + str(len(regions) - shown) + " region(es) mas (subi --max-regions)")
    else:
        lines.append("   regiones: 0")
    if "diff" in files:
        lines.append("   diff: " + files["diff"])
    else:
        lines.append("   diff: (no pedido; usa --out " + DEFAULT_DIFF_OUT + ")")
    if "crops" in files:
        lines.append("   recortes 2x: " + ", ".join(files["crops"]))
    elif args.regions:
        lines.append("   recortes 2x: (sin regiones que recortar)")
    if identical:
        lines.append(
            "RESULT: IDENTICAL - 0 px distintos (umbral " + str(args.threshold) + ")  [exit 0]"
        )
    else:
        lines.append(
            "RESULT: DIFFERENT - "
            + fmt_int(stats["differing_pixels"])
            + " px distintos ("
            + format(stats["differing_pct"], ".4f")
            + " %) en "
            + fmt_int(len(regions))
            + " region(es)  [exit 1]"
        )
    return "\n".join(lines)


def parse_args(argv):
    parser = argparse.ArgumentParser(
        prog="compare.py",
        description="Compara dos capturas PNG del mismo tamano y reporta diferencias pixel-perfect.",
    )
    parser.add_argument("a", help="captura de referencia (PNG)")
    parser.add_argument("b", help="captura a comparar (PNG del mismo tamano)")
    parser.add_argument("--out", default=None, help="ruta del diff PNG (ej. preview/ui/diff.png)")
    parser.add_argument("--threshold", type=int, default=8, help="umbral por canal 0..255 (default 8)")
    parser.add_argument("--regions", action="store_true", help="agrupar regiones y guardar recortes 2x")
    parser.add_argument("--tile", type=int, default=16, help="tile de agrupacion en px (default 16)")
    parser.add_argument("--min-region", type=int, default=1, help="pixeles minimos por region (default 1)")
    parser.add_argument("--max-regions", type=int, default=12, help="regiones a listar/anotar (default 12)")
    parser.add_argument("--amplify", type=float, default=4.0, help="amplificacion del rojo en el diff (default 4)")
    parser.add_argument("--zoom", type=int, default=2, help="zoom de los recortes (default 2)")
    parser.add_argument("--pad", type=int, default=6, help="padding de los recortes en px (default 6)")
    parser.add_argument("--json", action="store_true", help="salida JSON en vez de tabla")
    args = parser.parse_args(argv)
    if not 0 <= args.threshold <= 255:
        die("--threshold debe estar entre 0 y 255")
    if not 4 <= args.tile <= 256:
        die("--tile debe estar entre 4 y 256")
    if not 1 <= args.zoom <= 8:
        die("--zoom debe estar entre 1 y 8")
    if args.amplify <= 0:
        die("--amplify debe ser > 0")
    if args.max_regions < 1:
        die("--max-regions debe ser >= 1")
    return args


def main(argv=None):
    args = parse_args(argv)
    a = load_rgb(args.a)
    b = load_rgb(args.b)
    if a.size != b.size:
        die(
            "tamanos distintos: "
            + args.a
            + " = "
            + str(a.width)
            + "x"
            + str(a.height)
            + ", "
            + args.b
            + " = "
            + str(b.width)
            + "x"
            + str(b.height)
            + ". Compara solo capturas del mismo tamano (1280x800 / 960x640 / 860x540)."
        )

    width, height = a.size
    total_pixels = width * height
    diff = channel_diff(a, b)
    mask = threshold_mask(diff, args.threshold)
    stats = diff_stats(diff, mask, total_pixels)
    identical = stats["differing_pixels"] == 0
    regions = find_regions(mask, args.tile, args.min_region) if not identical else []

    files = {}
    if args.out or args.regions:
        out_path = args.out or DEFAULT_DIFF_OUT
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        diff_image = make_diff_image(a, diff, mask, args.amplify)
        if args.regions and regions:
            annotate_diff(diff_image, regions, args.max_regions)
        diff_image.save(out_path)
        files["diff"] = out_path
        if args.regions and regions:
            files["crops"] = save_crops(a, b, regions, out_path, args.zoom, args.pad)

    if args.json:
        payload = {
            "a": args.a,
            "b": args.b,
            "width": width,
            "height": height,
            "threshold": args.threshold,
            "identical": identical,
            "differing_pixels": stats["differing_pixels"],
            "differing_pct": round(stats["differing_pct"], 6),
            "mean_abs": round(stats["mean_abs"], 4),
            "max_abs": stats["max_abs"],
            "p99_abs": stats["p99_abs"],
            "regions": [
                {
                    "bbox": region["bbox"],
                    "pixels": region["pixels"],
                    "pct_image": round(100.0 * region["pixels"] / total_pixels, 6),
                }
                for region in regions
            ],
            "files": files,
            "exit_code": EXIT_SAME if identical else EXIT_DIFF,
        }
        print(json.dumps(payload, ensure_ascii=False, indent=1))
    else:
        print(build_report(args, a, b, stats, regions, files, identical))

    return EXIT_SAME if identical else EXIT_DIFF


if __name__ == "__main__":
    sys.exit(main())
