
import base64, io, json, os, re
from PIL import Image, ImageDraw, ImageFont
exec(open(os.path.join(r"C:\Users\jjmil\Documents\Trainers\wow-cursors","tools","decode.py")).read().split("names = sorted")[0])

BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
CSS  = os.path.join(BASE, "css")
OUT  = os.path.join(BASE, "preview")
os.makedirs(OUT, exist_ok=True)

Z = 4  # upscale

def checker(w, h, sq=8):
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    for y in range(0, h, sq):
        for x in range(0, w, sq):
            d.rectangle([x, y, x+sq-1, y+sq-1], fill=(58,58,58) if ((x//sq)+(y//sq))%2==0 else (92,92,92))
    return im

def sheet(names, outname, cols=None):
    rows = []
    maxf = 0
    data = []
    for n in names:
        frames, hs = parse(os.path.join(CSS, n + ".css"))
        data.append((n, frames, hs))
        maxf = max(maxf, len(frames))
    cw = 32*Z + 10
    label_h = 20
    W = 190 + maxf*cw
    rowh = 32*Z + label_h + 12
    H = rowh*len(data) + 10
    canvas = Image.new("RGB", (W, H), (24,24,26))
    d = ImageDraw.Draw(canvas)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 13)
    except Exception:
        font = ImageFont.load_default()
    y = 5
    for n, frames, hs in data:
        d.text((6, y+2), n.replace("world-of-warcraft-",""), fill=(230,220,180), font=font)
        d.text((6, y+17), f"hs={hs}", fill=(150,150,160), font=font)
        x = 190
        for i, (pct, img) in enumerate(frames):
            cell = checker(32*Z, 32*Z)
            big = img.resize((32*Z, 32*Z), Image.NEAREST)
            cell.paste(big, (0,0), big)
            canvas.paste(cell, (x, y))
            # mark hotspot
            if hs:
                hx, hy = hs[0]*Z, hs[1]*Z
                d.rectangle([x+hx-2, y+hy-2, x+hx+2, y+hy+2], outline=(255,80,80))
            d.text((x, y+32*Z+2), f"{i}", fill=(150,150,150), font=font)
            x += cw
        y += rowh
    p = os.path.join(OUT, outname)
    canvas.save(p)
    print(p, canvas.size)

names = sorted(f[:-4] for f in os.listdir(CSS) if f.endswith(".css"))
sheet(names, "sheet_b1.png")
