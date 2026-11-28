
import json, os, re
from PIL import Image, ImageDraw, ImageFont
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
PNG  = os.path.join(BASE, "png")
OUT  = os.path.join(BASE, "preview")
Z = 4

info = json.load(open(os.path.join(PNG, "imageinfo.json"), encoding="utf-8"))
pairs = {}
singles = []
for title in info:
    m = re.match(r"Pointer (.+?) (off|on)(?: 32x32)?\.png$", title)
    if m:
        pairs.setdefault(m.group(1), {})[m.group(2)] = title
    else:
        singles.append(title)

order = ["gauntlet","gauntlethq","openhand","openhandglow","small-openhand","small-openhandglow",
 "arrow","crosshairs","cursormove","size","sizeleft","sizeright","Map pin","maploc","unknown2",
 "inspect","talk","sword","pickup","mail","flight","hearth","bag","gear",
 "quest","questdone","lock","unlock","repair","repairhammer","item","lootall",
 "trainer","buy","sell","cash","mine","herb","skin","sawblade","fishinghook","wildpet","mount",
 "driver","gunner","ferry","stablemaster","battlemaster","campaignquest","disarmtrap","thumbsup","thumbsdown","Teleport"]

names = [n for n in order if n in pairs] + [n for n in sorted(pairs) if n not in order]

try: font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 13)
except Exception: font = ImageFont.load_default()

def checker(w,h,sq=8):
    im = Image.new("RGB",(w,h)); d=ImageDraw.Draw(im)
    for y in range(0,h,sq):
        for x in range(0,w,sq):
            d.rectangle([x,y,x+sq-1,y+sq-1], fill=(58,58,58) if ((x//sq)+(y//sq))%2==0 else (92,92,92))
    return im

per = 16; cols = 4
for si in range(0, len(names), per):
    chunk = names[si:si+per]
    cellw, cellh = 32*Z*2+18, 32*Z+26
    W = cols*cellw + 12
    rows = (len(chunk)+cols-1)//cols
    H = rows*cellh + 12
    canvas = Image.new("RGB",(W,H),(24,24,26)); d = ImageDraw.Draw(canvas)
    for i, n in enumerate(chunk):
        cx = 8 + (i%cols)*cellw
        cy = 8 + (i//cols)*cellh
        d.text((cx, cy), n, fill=(230,220,180), font=font)
        for j, st in enumerate(("off","on")):
            t = pairs[n].get(st)
            if not t: continue
            p = os.path.join(PNG, t)
            if not os.path.exists(p): continue
            im = Image.open(p).convert("RGBA")
            bg = checker(*im.size)
            big = im.resize((im.width*Z, im.height*Z), Image.NEAREST)
            buf = Image.new("RGB",(im.width*Z, im.height*Z))
            buf.paste(checker(im.width*Z, im.height*Z),(0,0))
            buf.paste(big,(0,0),big)
            canvas.paste(buf,(cx + j*(32*Z+4), cy+16))
            d.text((cx + j*(32*Z+4), cy+16+32*Z+1), st, fill=(120,200,255) if st=="on" else (160,160,160), font=font)
    p = os.path.join(OUT, f"pairs_{si//per+1}.png")
    canvas.save(p); print(p, canvas.size, len(chunk))
print("total pairs", len(names))
print("singles", singles[:10])
