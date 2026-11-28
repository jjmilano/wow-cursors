
import os, struct, io, tempfile
from PIL import Image, ImageDraw, ImageFont
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
OUT  = os.path.join(BASE, "preview")
OLD  = os.path.join(os.environ["LOCALAPPDATA"], "Microsoft", "Windows", "Cursors", "WoW_Cursor_Pack")

def ani_frames(path):
    b = open(path, "rb").read()
    pos = 12; frames = []
    while pos + 8 <= len(b):
        cid = b[pos:pos+4]; sz = struct.unpack("<I", b[pos+4:pos+8])[0]; body = b[pos+8:pos+8+sz]
        if cid == b"LIST" and body[:4] == b"fram":
            p = 4
            while p + 8 <= len(body):
                sid = body[p:p+4]; ssz = struct.unpack("<I", body[p+4:p+8])[0]
                if sid == b"icon": frames.append(body[p+8:p+8+ssz])
                p += 8 + ssz + (ssz & 1)
        pos += 8 + sz + (sz & 1)
    return frames

tmp = os.path.join(tempfile.gettempdir(), "one.cur")
items = []
for f in sorted(os.listdir(OLD)):
    if not f.lower().endswith(".ani"): continue
    try:
        fr = ani_frames(os.path.join(OLD, f))
        open(tmp, "wb").write(fr[0])
        im = Image.open(tmp); im.load(); im = im.convert("RGBA")
        items.append((f, im, len(fr)))
    except Exception as e:
        items.append((f, None, f"{type(e).__name__}:{str(e)[:30]}"))

Z = 4
font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 11)
cols = 5; cw, ch = 32*Z+10, 32*Z+30
rows = (len(items)+cols-1)//cols
c = Image.new("RGB", (cols*cw+10, rows*ch+10), (30,30,34)); d = ImageDraw.Draw(c)
for i,(f,im,nf) in enumerate(items):
    cx = 5 + (i%cols)*cw; cy = 5 + (i//cols)*ch
    if im:
        bg = Image.new("RGBA", im.size, (70,70,74,255)); bg.alpha_composite(im)
        c.paste(bg.convert("RGB").resize((im.width*Z, im.height*Z), Image.NEAREST), (cx, cy))
    d.text((cx, cy+32*Z+2), f.replace(".ani","")[:20], fill=(220,210,170), font=font)
    d.text((cx, cy+32*Z+14), f"n={nf} {im.size if im else ''}", fill=(140,140,150), font=font)
p = os.path.join(OUT, "oldpack.png"); c.save(p); print(p)
for f, im, nf in items: print(f, im.size if im else "-", nf)
