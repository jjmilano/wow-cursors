# -*- coding: utf-8 -*-
"""Genera las imagenes del README publico: docs/banner.png, docs/demo.gif y docs/roles.png."""
import json, os, sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIB = json.load(open(os.path.join(ROOT, "app", "assets", "library.json"), encoding="utf-8"))
ENTRIES = {e["id"]: e for e in LIB["entries"]}
ROLES = LIB["roles"]
DOCS = os.path.join(ROOT, "docs")
os.makedirs(DOCS, exist_ok=True)

F = "C:/Windows/Fonts/"
def font(name, size):
    return ImageFont.truetype(F + name, size)

GOLD = (244, 214, 139)
GOLD_D = (201, 162, 39)
CREAM = (232, 220, 192)
MUTED = (168, 152, 128)
BG0 = (14, 12, 10)
BG1 = (43, 30, 18)

TRIGGER = {
    "Arrow": "Escritorio, paneles y botones: el estado normal.",
    "Help": "Sobre una ayuda o un '?' de la interfaz.",
    "AppStarting": "Un programa esta arrancando y el mouse sigue libre.",
    "Wait": "El sistema esta ocupado y no acepta input.",
    "Crosshair": "Herramientas de dibujo o apuntar a un punto exacto.",
    "IBeam": "Sobre texto editable: un campo, un editor.",
    "NWPen": "Con lapiz digital sobre una tableta.",
    "No": "Una operacion no se puede soltar ahi.",
    "SizeAll": "Arrastrar una ventana o un panel.",
    "SizeNS": "Borde superior o inferior de una ventana.",
    "SizeWE": "Borde izquierdo o derecho de una ventana.",
    "SizeNWSE": "Esquina superior-izquierda / inferior-derecha.",
    "SizeNESW": "Esquina superior-derecha / inferior-izquierda.",
    "UpArrow": "Casi ningun programa lo usa: puede que no lo veas.",
    "Hand": "Sobre un link o cualquier cosa clickeable.",
    "Person": "Elegir una persona o un NPC.",
    "Pin": "Elegir una ubicacion en un mapa.",
}
WNAME = {
    "Arrow": "Normal Select", "Help": "Help Select", "AppStarting": "Working in Background",
    "Wait": "Busy", "Crosshair": "Precision Select", "IBeam": "Text Select",
    "NWPen": "Handwriting", "No": "Unavailable", "SizeAll": "Move", "SizeNS": "Vertical Resize",
    "SizeWE": "Horizontal Resize", "SizeNWSE": "Diagonal Resize 1", "SizeNESW": "Diagonal Resize 2",
    "UpArrow": "Alternate Select", "Hand": "Link Select", "Person": "Person Select",
    "Pin": "Location Select",
}


def frame(entry, n):
    p = os.path.join(ROOT, "app", "assets", entry["frames"][n])
    return Image.open(p).convert("RGBA")


def scaled(img, k):
    return img.resize((img.width * k, img.height * k), Image.NEAREST)


def background(w, h):
    img = Image.new("RGB", (w, h), BG0)
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / (h - 1)
        c = tuple(int(BG0[i] + (BG1[i] - BG0[i]) * (t ** 1.4)) for i in range(3))
        d.line([(0, y), (w, y)], fill=c)
    glow = Image.new("L", (w, h), 0)
    gd = ImageDraw.Draw(glow)
    gd.ellipse([w - 620, h // 2 - 320, w + 140, h // 2 + 320], fill=90)
    glow = glow.filter(ImageFilter.GaussianBlur(90))
    img = Image.composite(Image.new("RGB", (w, h), (92, 64, 24)), img, glow)
    return img


def paste_cursor(img, entry, n, x, y, k):
    c = scaled(frame(entry, n), k)
    pad = 30
    bw, bh = c.width + pad * 2, c.height + pad * 2
    mask = Image.new("L", (bw, bh), 0)
    mask.paste(c.split()[3], (pad, pad))
    halo = mask.filter(ImageFilter.GaussianBlur(16)).point(lambda v: int(v * 0.45))
    glow = Image.new("RGBA", (bw, bh), (255, 198, 108, 255))
    glow.putalpha(halo)
    shadow = Image.new("RGBA", (bw, bh), (0, 0, 0, 255))
    shadow.putalpha(mask.point(lambda v: int(v * 0.55)))
    base = img.convert("RGBA")
    base.alpha_composite(shadow, (x - pad + 4, y - pad + 5))
    base.alpha_composite(glow, (x - pad, y - pad))
    base.alpha_composite(c, (x, y))
    return base.convert("RGB")


def fit_font(d, text, name, size, max_w, min_size=9):
    while size > min_size:
        f = font(name, size)
        if d.textlength(text, font=f) <= max_w:
            return f
        size -= 1
    return font(name, min_size)


def wrap(d, text, fnt, width):
    words, lines, cur = text.split(), [], ""
    for w in words:
        t = (cur + " " + w).strip()
        if d.textlength(t, font=fnt) <= width:
            cur = t
        else:
            lines.append(cur)
            cur = w
    if cur:
        lines.append(cur)
    return lines


def banner():
    W, H = 1200, 340
    img = background(W, H)
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, W - 1, H - 1], outline=(*GOLD_D, 90))
    tfont = font("georgiab.ttf", 84)
    d.text((64, 118), "WoW Cursors", font=tfont, fill=GOLD, anchor="ls",
           stroke_width=2, stroke_fill=(60, 38, 10))
    tw = int(d.textlength("WoW Cursors", font=tfont))
    d.rectangle([66, 140, 66 + min(tw, 400), 143], fill=GOLD_D)
    t1 = "17 roles de cursor de Windows 10/11"
    t2 = "48 cursores de World of Warcraft, mapeados rol por rol."
    t3 = "App nativa en Rust  ·  Hotspots reales  ·  Animaciones derivadas"
    f1, f2, f3 = font("segoeui.ttf", 25), font("segoeui.ttf", 19), font("segoeuib.ttf", 18)
    d.text((66, 186), t1, font=f1, fill=CREAM, anchor="ls")
    d.text((66, 222), t2, font=f2, fill=MUTED, anchor="ls")
    d.text((66, 262), t3, font=f3, fill=(150, 128, 92), anchor="ls")
    text_right = 66 + int(max(d.textlength(t1, font=f1), d.textlength(t2, font=f2), d.textlength(t3, font=f3)))
    x0 = max(660, 64 + tw + 46, text_right + 40)
    step = (W - 40 - x0) // 3
    for i, rid in enumerate(("Arrow", "Hand", "Crosshair")):
        e = ENTRIES[[r for r in ROLES if r["id"] == rid][0]["default"]]
        px = x0 + i * step + max(0, (step - 160) // 2)
        img = paste_cursor(img, e, 0, px, 84, 5)
    img.save(os.path.join(DOCS, "banner.png"))
    print("banner ok")


def demo():
    W, H = 880, 240
    frames, durs = [], []
    for role in ROLES:
        e = ENTRIES[role["default"]]
        nf = e["nframes"]
        delay = max(60, int(e.get("delay", 120)))
        if nf == 1:
            seq, ms = [(0, 1300)], 1300
        else:
            loops = max(1, min(3, int(round(1500.0 / (nf * delay))) or 1))
            seq = [(n % nf, delay) for n in range(nf * loops)]
        for n, ms in seq:
            img = background(W, H)
            d = ImageDraw.Draw(img)
            d.rectangle([0, 0, W - 1, H - 1], outline=(*GOLD_D, 80))
            d.rounded_rectangle([26, 34, 226, 206], 10, fill=(24, 19, 14), outline=(*GOLD_D, 120))
            img = paste_cursor(img, e, n, 46, 54, 5)
            d = ImageDraw.Draw(img)
            d.text((258, 76), role["label"], font=font("segoeuib.ttf", 27), fill=GOLD, anchor="ls")
            d.text((258, 106), "Rol de Windows: " + role["id"], font=font("segoeui.ttf", 19), fill=(150, 132, 104), anchor="ls")
            f = font("segoeui.ttf", 21)
            y = 146
            for line in wrap(d, TRIGGER[role["id"]], f, W - 290)[:2]:
                d.text((258, y), line, font=f, fill=CREAM, anchor="ls")
                y += 30
            d.text((258, 206), e["label"] + ("  ·  " + str(nf) + " frames" if nf > 1 else ""), font=font("segoeui.ttf", 18), fill=MUTED, anchor="ls")
            frames.append(img.convert("P", palette=Image.ADAPTIVE, colors=64))
            durs.append(ms)
    frames[0].save(os.path.join(DOCS, "demo.gif"), save_all=True, append_images=frames[1:],
                   duration=durs, loop=0, optimize=True, disposal=2)
    print("demo ok:", len(frames), "frames,", sum(durs), "ms,", os.path.getsize(os.path.join(DOCS, "demo.gif")) // 1024, "KB")


def roles_sheet():
    cols, rows = 6, 3
    margin, gap, header, ch, footer = 24, 12, 128, 212, 40
    cw = (1200 - 2 * margin - (cols - 1) * gap) // cols
    W = margin * 2 + cols * cw + (cols - 1) * gap
    H = header + rows * ch + footer
    img = background(W, H)
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, W - 1, H - 1], outline=(*GOLD_D, 90))
    d.text((margin, 74), "WoW Cursors", font=font("georgiab.ttf", 46), fill=GOLD, anchor="ls",
           stroke_width=1, stroke_fill=(60, 38, 10))
    tw = int(d.textlength("WoW Cursors", font=font("georgiab.ttf", 46)))
    d.rectangle([margin + 2, 88, margin + 2 + min(tw, 260), 91], fill=GOLD_D)
    d.text((margin, 108), "Los 17 roles de cursor de Windows con el preset WoW completo",
           font=font("segoeui.ttf", 20), fill=CREAM, anchor="ls")
    d.text((W - margin, 108), "48 cursores  ·  10 animados  ·  Windows 10/11 x64",
           font=font("segoeui.ttf", 16), fill=MUTED, anchor="rs")
    for i, role in enumerate(ROLES):
        e = ENTRIES[role["default"]]
        col, row = i % cols, i // cols
        cx = margin + col * (cw + gap)
        cy = header + row * ch
        d.rounded_rectangle([cx + 4, cy, cx + cw - 8, cy + ch - 12], 9,
                            fill=(22, 17, 12), outline=(*GOLD_D, 110))
        c = scaled(frame(e, 0), 4)
        px = cx + (cw - c.width) // 2
        py = cy + 14 + max(0, (116 - c.height) // 2)
        img = paste_cursor(img, e, 0, px, py, 4)
        d = ImageDraw.Draw(img)
        d.text((cx + cw // 2, cy + 162), WNAME[role["id"]],
               font=fit_font(d, WNAME[role["id"]], "segoeuib.ttf", 14, cw - 14), fill=CREAM, anchor="ms")
        f = font("segoeui.ttf", 12)
        lines = wrap(d, e["label"], f, cw - 14)[:2]
        if len(lines) > 1:
            f = font("segoeui.ttf", 11)
            lines = wrap(d, e["label"], f, cw - 14)[:2]
        ly = cy + 184
        for line in lines:
            d.text((cx + cw // 2, ly), line, font=f, fill=MUTED, anchor="ms")
            ly += 14
    if len(ROLES) < cols * rows:
        i = len(ROLES)
        cx = margin + (i % cols) * (cw + gap)
        cy = header + (i // cols) * ch
        d.rounded_rectangle([cx + 4, cy, cx + cw - 8, cy + ch - 12], 9,
                            fill=(18, 14, 10), outline=(*GOLD_D, 60))
        d.text((cx + cw // 2, cy + 74), "Preset WoW completo", font=font("segoeuib.ttf", 15), fill=CREAM, anchor="ms")
        d.text((cx + cw // 2, cy + 98), "17 roles  ·  48 cursores", font=font("segoeui.ttf", 12), fill=MUTED, anchor="ms")
        d.text((cx + cw // 2, cy + 116), "10 animados  ·  Windows 10/11", font=font("segoeui.ttf", 12), fill=MUTED, anchor="ms")
    d.text((margin, H - 14), "Los 17 roles del preset WoW completo. Arte de World of Warcraft (Blizzard Entertainment) y cursors-4u.com; uso personal.",
           font=font("segoeui.ttf", 12), fill=(130, 112, 88), anchor="ls")
    d.text((W - margin, H - 14), "17 roles  ·  48 cursores", font=font("segoeui.ttf", 12), fill=(130, 112, 88), anchor="rs")
    img.save(os.path.join(DOCS, "roles.png"))
    print("roles ok:", W, "x", H)


if __name__ == "__main__":
    which = [a.lower() for a in sys.argv[1:]] or ["all"]
    if "all" in which or "banner" in which:
        banner()
    if "all" in which or "demo" in which:
        demo()
    if "all" in which or "roles" in which:
        roles_sheet()
