
import json, os
from PIL import Image
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
PNG  = os.path.join(BASE, "png")
info = json.load(open(os.path.join(PNG, "imageinfo.json"), encoding="utf-8"))
rows = []
for t in sorted(info):
    if info[t]["w"] not in (32,59,31,30): continue
    p = os.path.join(PNG, t)
    im = Image.open(p).convert("RGBA")
    a = im.split()[3]
    px = list(a.getdata())
    nz = sum(1 for v in px if v > 8)
    bbox = a.point(lambda v: 255 if v > 8 else 0).getbbox()
    rows.append((t, nz, bbox))
low = [r for r in rows if r[1] < 40]
print("EMPTY/NEARLY-EMPTY:", len(low))
for r in low: print("  ", r[0], r[1], r[2])
print("total", len(rows))
# print hotspot candidates (topmost/leftmost opaque) for a sample
for r in rows[:0]: pass
