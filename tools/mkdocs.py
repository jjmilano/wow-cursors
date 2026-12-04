# -*- coding: utf-8 -*-
"""Genera el banner y el GIF de demo para el README publico (docs/banner.png, docs/demo.gif)."""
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
    "UpArrow": "Menus contextuales y arrastrar y soltar.",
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
    d.text((66, 186), "17 cursores de World of Warcraft para Windows 11", font=font("segoeui.ttf", 25), fill=CREAM, anchor="ls")
    d.text((66, 222), "Mapeados rol por rol: guante, la manito, busy, resize, enlace, mapa.", font=font("segoeui.ttf", 19), fill=MUTED, anchor="ls")
    d.text((66, 262), "App en Rust  ·  Hotspots reales  ·  Animaciones autenticas", font=font("segoeuib.ttf", 18), fill=(150, 128, 92), anchor="ls")
    x0 = max(660, 64 + tw + 46)
    step = (W - 40 - x0) // 3
    for i, rid in enumerate(("Arrow", "Hand", "Crosshair")):
        e = ENTRIES[[r for r in ROLES if r["id"] == rid][0]["default"]]
        img = paste_cursor(img, e, 0, x0 + i * step + max(0, (step - 160) // 2) - 30, 80, 5)
    img.save(os.path.join(DOCS, "banner.png"))
    print("banner ok")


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
            frames.append(img.convert("P", palette=Image.ADAPTIVE, colors=96))
            durs.append(ms)
    frames[0].save(os.path.join(DOCS, "demo.gif"), save_all=True, append_images=frames[1:],
                   duration=durs, loop=0, optimize=True, disposal=2)
    print("demo ok:", len(frames), "frames,", sum(durs), "ms,", os.path.getsize(os.path.join(DOCS, "demo.gif")) // 1024, "KB")


if __name__ == "__main__":
    banner()
    demo()