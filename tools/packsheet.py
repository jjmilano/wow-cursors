
import sys, os, json
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
from PIL import ImageFont, ImageDraw
PACK = os.path.join(BASE, "pack"); PV = os.path.join(BASE, "preview")
man = json.load(open(os.path.join(PACK, "manifest.json"), encoding="utf-8"))

import struct
def frames_of(path):
    data = open(path,"rb").read()
    if data[:4] != b"RIFF":
        return [data]
    pos, out = 12, []
    while pos+8 <= len(data):
        cid = data[pos:pos+4]; sz = struct.unpack("<I", data[pos+4:pos+8])[0]
        body = data[pos+8:pos+8+sz]
        if cid == b"LIST" and body[:4] == b"fram":
            p = 4
            while p+8 <= len(body):
                sid = body[p:p+4]; ssz = struct.unpack("<I", body[p+4:p+8])[0]
                if sid == b"icon": out.append(body[p+8:p+8+ssz])
                p += 8+ssz+(ssz&1)
        pos += 8+sz+(sz&1)
    return out

def cur_pixels(buf):
    off = struct.unpack("<I", buf[6+12:6+16])[0]; blob = buf[off:]
    hs,w,h2,pl,bpp = struct.unpack("<IiiHH", blob[0:16]); h = h2//2
    px = blob[hs:]; im = Image.new("RGBA",(w,h)); p = im.load()
    for y in range(h):
        b0 = (h-1-y)*w*4
        for x in range(w):
            b,g,r,a = px[b0+x*4:b0+x*4+4]; p[x,y]=(r,g,b,a)
    return im

S = 4; CELL = 32*S
cols = 6
rows = (len(man["roles"])+cols-1)//cols
W = cols*(CELL+14)+14
# each cell: light bg on top half, dark on bottom half
H = rows*(CELL+34)+14
sheet = Image.new("RGB",(W,H),(28,28,30))
d = ImageDraw.Draw(sheet)
try: fnt = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 13)
except: fnt = ImageFont.load_default()

for i,r in enumerate(man["roles"]):
    fl = frames_of(os.path.join(PACK, r["file"]))
    ims = [cur_pixels(f) for f in fl]
    col, row = i%cols, i//cols
    x0 = 14+col*(CELL+14); y0 = 14+row*(CELL+34)
    # light
    d.rectangle([x0,y0,x0+CELL-1,y0+CELL//2-1], fill=(235,235,238))
    d.rectangle([x0,y0+CELL//2,x0+CELL-1,y0+CELL-1], fill=(35,35,38))
    d.rectangle([x0,y0,x0+CELL-1,y0+CELL-1], outline=(80,80,86))
    show = ims[0]
    big = show.resize((CELL,CELL), Image.NEAREST)
    sheet.paste(big, (x0,y0), big)
    # hotspot cross (only within first frame's light half readability) draw full
    hx,hy = r["hotspot"]
    px_ = x0 + hx*S + S//2; py_ = y0 + hy*S + S//2
    d.line([px_-5,py_,px_+5,py_], fill=(255,0,0), width=1)
    d.line([px_,py_-5,px_,py_+5], fill=(255,0,0), width=1)
    lbl = r["role"] + (f' ({len(ims)}f)' if len(ims)>1 else '')
    d.text((x0, y0+CELL+2), lbl, fill=(240,240,240), font=fnt)
sheet.save(os.path.join(PV,"pack_roles.png"))
print("saved", sheet.size)

# animation strips: working, busy, link
anims = [("wow-working.ani","AppStarting/Working"),("wow-busy.ani","Wait/Busy"),("wow-link.ani","Hand/Link")]
strip_frames = []
for fn,label in anims:
    fl = frames_of(os.path.join(PACK,fn)); strip_frames.append((label,[cur_pixels(f) for f in fl]))
maxn = max(len(f) for _,f in strip_frames)
SW = 14 + maxn*(32*3+6); SH = 14 + len(strip_frames)*(32*3+26)
st = Image.new("RGB",(SW,SH),(28,28,30)); ds = ImageDraw.Draw(st)
for j,(label,ims) in enumerate(strip_frames):
    y0 = 14+j*(32*3+26)
    ds.text((14,y0-1), label, fill=(240,240,240), font=fnt)
    for k,im in enumerate(ims):
        x0 = 14+k*(32*3+6); yy = y0+14
        ds.rectangle([x0,yy,x0+95,yy+95], fill=(60,60,66))
        b = im.resize((96,96), Image.NEAREST); st.paste(b,(x0,yy),b)
st.save(os.path.join(PV,"pack_anims.png"))
print("saved", st.size)
