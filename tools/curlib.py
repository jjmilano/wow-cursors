
import os, json, struct, hashlib, math
from pathlib import Path
from PIL import Image, ImageDraw

BASE = str(Path(__file__).resolve().parent.parent)
PNG  = os.path.join(BASE, "png")
OUT  = os.path.join(BASE, "out")
PV   = os.path.join(BASE, "preview")
os.makedirs(OUT, exist_ok=True)

# ---------- art loader ----------
def art(name, state="on", size=32):
    for cand in (f"Pointer {name} {state} 32x32.png", f"Pointer {name} {state}.png"):
        p = os.path.join(PNG, cand)
        if os.path.exists(p):
            im = Image.open(p).convert("RGBA")
            if im.size != (size, size):
                im = im.resize((size, size), Image.LANCZOS)
            return im
    for cand in (f"Pointer {name} off 32x32.png", f"Pointer {name} off.png"):
        p = os.path.join(PNG, cand)
        if os.path.exists(p):
            im = Image.open(p).convert("RGBA")
            return im if im.size == (size, size) else im.resize((size, size), Image.LANCZOS)
    raise FileNotFoundError(name)

def bbox(im):
    return im.split()[3].point(lambda v: 255 if v > 8 else 0).getbbox()

def top_left_hotspot(im, pad=0):
    b = bbox(im)
    return (min(b[0] + pad, 31), min(b[1] + pad, 31))

# ---------- cur / ani writers ----------
def cur_bytes(img, hx, hy):
    w, h = img.size
    hdr = struct.pack("<IiiHHIIiiII", 40, w, h*2, 1, 32, 0, 0, 0, 0, 0, 0)
    px = bytearray()
    for y in range(h-1, -1, -1):
        for x in range(w):
            r, g, b, a = img.getpixel((x, y))
            px += bytes((b, g, r, a))
    stride = ((w + 31)//32)*4
    mask = bytearray()
    for y in range(h-1, -1, -1):
        bits = bytearray(stride)
        for x in range(w):
            if img.getpixel((x, y))[3] < 128:
                bits[x//8] |= 0x80 >> (x % 8)
        mask += bits
    image = hdr + bytes(px) + bytes(mask)
    d = struct.pack("<HHH", 0, 2, 1)
    d += struct.pack("<BBBBHHII", w % 256, h % 256, 0, 0, hx, hy, len(image), 22)
    return d + image

def write_cur(path, img, hx, hy):
    open(path, "wb").write(cur_bytes(img, hx, hy))

def _chunk(cid, body):
    b = cid + struct.pack("<I", len(body)) + body
    return b + (b"\0" if len(body) & 1 else b"")

def write_ani(path, frames, hx, hy, delays):
    icons = b"".join(_chunk(b"icon", cur_bytes(f, hx, hy)) for f in frames)
    fram  = _chunk(b"LIST", b"fram" + icons)
    anih  = _chunk(b"anih", struct.pack("<IIIIIIIII", 36, len(frames), len(frames), 32, 32, 32, 1,
                                        max(1, round(sum(delays)/len(delays)/16.6667)), 0x1))
    rate  = _chunk(b"rate", b"".join(struct.pack("<I", d) for d in delays))
    seq   = _chunk(b"seq ", b"".join(struct.pack("<I", i) for i in range(len(frames))))
    inam  = _chunk(b"LIST", b"INFO" + _chunk(b"INAM", os.path.basename(path).encode() + b"\0"))
    body  = b"ACON" + inam + anih + rate + seq + fram
    data  = b"RIFF" + struct.pack("<I", len(body)) + body
    data += b"\0" if len(data) & 1 else b""
    open(path, "wb").write(data)

# ---------- rotation helpers (exact for 90 deg / mirror) ----------
def rot90(im, times=1):  return im.rotate(-90*times, expand=False)
def mirror(im):          return im.transpose(Image.FLIP_LEFT_RIGHT)

# ---------- custom: gold I-beam ----------
def make_ibeam():
    im = Image.new("RGBA", (32, 32), (0,0,0,0)); d = ImageDraw.Draw(im)
    BLACK, GOLD, LIGHT, DARK = (12,10,6,255), (255,209,0,255), (255,244,190,255), (150,110,0,255)
    def bar(x0, y0, x1, y1):
        d.rectangle([x0-1, y0-1, x1+1, y1+1], fill=BLACK)
        d.rectangle([x0, y0, x1, y1], fill=GOLD)
        if x1-x0 >= 1: d.line([x0, y0, x1, y0], fill=LIGHT)
        if y1-y0 >= 1: d.line([x0, y0+0, x0, y1], fill=LIGHT)
        if x1-x0 >= 1: d.line([x0, y1, x1, y1], fill=DARK)
    bar(11, 5, 20, 6)     # top serif
    bar(15, 6, 16, 25)    # stem
    bar(11, 25, 20, 26)   # bottom serif
    return im

# ---------- custom: arrow + spinner (Working in Background) ----------
def emptiest_spot(im, box=9):
    a = im.split()[3].load(); w, h = im.size
    best, bs = None, -1
    for y in range(0, h-box+1):
        for x in range(0, w-box+1):
            s = sum(1 for yy in range(y, y+box) for xx in range(x, x+box) if a[xx, yy] < 16)
            if s > bs: bs, best = s, (x, y)
    return best, bs

def make_working(base, frames_n=12, box=10):
    out = []
    spot, score = emptiest_spot(base, box)
    cx, cy = spot[0] + box/2 - 0.5, spot[1] + box/2 - 0.5
    rad = box/2 - 1.2
    for i in range(frames_n):
        im = base.copy(); d = ImageDraw.Draw(im)
        for k in range(5):
            ang = 2*math.pi*((i/frames_n) + k/12.0) - math.pi/2
            x, y = cx + rad*math.cos(ang), cy + rad*math.sin(ang)
            bright = 255 - k*38
            col = (bright, int(bright*0.82), 0, 255)
            d.ellipse([x-1, y-1, x+1, y+1], fill=col)
        out.append(im)
    return out, spot, score

# ---------- tuned spinner + no-bar (v2) ----------
def make_working_v2(base, frames_n=12, cx=26.0, cy=5.5, rad=3.2, dots=6, dot=1):
    out = []
    for i in range(frames_n):
        im = base.copy(); d = ImageDraw.Draw(im)
        for k in range(dots):
            ang = 2*math.pi*((i/frames_n) + k/float(dots)) - math.pi/2
            x, y = cx + rad*math.cos(ang), cy + rad*math.sin(ang)
            bright = 255 - k*28
            # dark halo then gold dot
            d.ellipse([x-dot-1, y-dot-1, x+dot+1, y+dot+1], fill=(20,14,4,235))
            d.ellipse([x-dot, y-dot, x+dot, y+dot], fill=(bright, int(bright*0.80), 0, 255))
        out.append(im)
    return out

# ---------- recorte por predicado (para derivar cursores de un mismo arte) ----------
def mask_keep(im, keep):
    """keep(x, y) -> bool. Deja solo los pixeles donde keep es True."""
    out = Image.new("RGBA", im.size, (0, 0, 0, 0)); s = im.load(); d = out.load()
    for y in range(im.height):
        for x in range(im.width):
            if keep(x, y):
                d[x, y] = s[x, y]
    return out

# ---------- crossfade (para animar glow sin inventar frames) ----------
def crossfade(a, b, t):
    pa = a.convert("RGBa"); pb = b.convert("RGBa")
    return Image.blend(pa, pb, t).convert("RGBA")
