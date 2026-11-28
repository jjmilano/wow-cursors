
import base64, io, json, os, re, sys
from PIL import Image

BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
CSS  = os.path.join(BASE, "css")
OUT  = os.path.join(BASE, "preview")

FRAME_RE = re.compile(r'(\d+(?:\.\d+)?)%\s*\{\s*cursor:\s*url\("data:image/webp;base64,([^"]+)"\)\s*(-?\d+)\s+(-?\d+)\s*,\s*auto', re.S)

def parse(path):
    s = open(path, encoding="utf-8").read()
    frames, hotspot = [], None
    for pct, b64, x, y in FRAME_RE.findall(s):
        img = Image.open(io.BytesIO(base64.b64decode(b64)))
        img.load()
        frames.append((float(pct), img.convert("RGBA")))
        hotspot = (int(x), int(y))
    # fallback: non-keyframe static form
    if not frames:
        m = re.search(r'cursor:\s*url\("data:image/webp;base64,([^"]+)"\)\s*(-?\d+)\s+(-?\d+)', s, re.S)
        if m:
            img = Image.open(io.BytesIO(base64.b64decode(m.group(1)))); img.load()
            frames.append((0.0, img.convert("RGBA")))
            hotspot = (int(m.group(2)), int(m.group(3)))
    return frames, hotspot

def checker(w, h, sq=4):
    im = Image.new("RGBA", (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            px[x, y] = (60,60,60,255) if ((x//sq + y//sq) % 2 == 0) else (95,95,95,255)
    return im

names = sorted(f[:-4] for f in os.listdir(CSS) if f.endswith(".css"))
report = []
sheets = []
for n in names:
    frames, hs = parse(os.path.join(CSS, n + ".css"))
    report.append({"name": n, "frames": len(frames), "hotspot": hs,
                   "sizes": sorted({f[1].size for f in frames})})
    if frames:
        sheets.append((n, frames, hs))

json.dump(report, open(os.path.join(BASE, "report.json"), "w"), indent=1)
print(json.dumps(report, indent=1))
