import os, sys, json, struct, ctypes, ctypes.wintypes as wt
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import BASE
from PIL import Image, ImageDraw
import winreg

PV = os.path.join(BASE, "preview")
ORDER = ["Arrow","Help","AppStarting","Wait","Crosshair","IBeam","NWPen","No",
         "SizeAll","SizeNS","SizeWE","SizeNWSE","SizeNESW","UpArrow","Hand","Person","Pin"]
PRETTY = {"Arrow":"Normal Select","Help":"Help Select","AppStarting":"Working in Bg",
          "Wait":"Busy","Crosshair":"Precision","IBeam":"Text Select","NWPen":"Handwriting",
          "No":"Unavailable","SizeAll":"Move","SizeNS":"Vertical Resize","SizeWE":"Horizontal Resize",
          "SizeNWSE":"Diag Resize 1","SizeNESW":"Diag Resize 2","UpArrow":"Alternate","Hand":"Link Select",
          "Person":"Person Select","Pin":"Location Select"}

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.LoadCursorFromFileW.restype = wt.HANDLE
user32.LoadCursorFromFileW.argtypes = [wt.LPCWSTR]
class ICONINFO(ctypes.Structure):
    _fields_ = [("fIcon", wt.BOOL), ("xHotspot", wt.DWORD), ("yHotspot", wt.DWORD),
                ("hbmMask", wt.HBITMAP), ("hbmColor", wt.HBITMAP)]
user32.GetIconInfo.argtypes = [wt.HANDLE, ctypes.POINTER(ICONINFO)]
gdi = ctypes.WinDLL("gdi32"); gdi.DeleteObject.argtypes = [wt.HANDLE]

def frames_of(data):
    if data[:4] != b"RIFF":
        return [data]
    pos, out = 12, []
    while pos + 8 <= len(data):
        cid = data[pos:pos+4]; sz = struct.unpack("<I", data[pos+4:pos+8])[0]
        body = data[pos+8:pos+8+sz]
        if cid == b"LIST" and body[:4] == b"fram":
            p = 4
            while p + 8 <= len(body):
                sid = body[p:p+4]; ssz = struct.unpack("<I", body[p+4:p+8])[0]
                if sid == b"icon":
                    out.append(body[p+8:p+8+ssz])
                p += 8 + ssz + (ssz & 1)
        pos += 8 + sz + (sz & 1)
    return out

def cur_pixels(buf):
    off = struct.unpack("<I", buf[6+12:6+16])[0]
    blob = buf[off:]
    hs, w, h2, pl, bpp = struct.unpack("<IiiHH", blob[0:16])
    h = h2 // 2; px = blob[hs:]
    im = Image.new("RGBA", (w, h)); pim = im.load(); row = w*4
    for y in range(h):
        base = (h-1-y)*row
        for x in range(w):
            b, g, r, a = px[base+x*4:base+x*4+4]
            pim[x, y] = (r, g, b, a)
    return im

k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\Cursors")
rows = []
for role in ORDER:
    path, _ = winreg.QueryValueEx(k, role)
    h = user32.LoadCursorFromFileW(path)
    hot = None
    if h:
        ii = ICONINFO()
        if user32.GetIconInfo(h, ctypes.byref(ii)):
            hot = (ii.xHotspot, ii.yHotspot)
            if ii.hbmMask: gdi.DeleteObject(ii.hbmMask)
            if ii.hbmColor: gdi.DeleteObject(ii.hbmColor)
    fr = frames_of(open(path, "rb").read())
    ims = [cur_pixels(f) for f in fr]
    rows.append((role, ims, hot))

SC = 4; CELL = 32*SC; PAD = 12; LBL = 30
COLS = 6
n = len(rows); nrows = (n + COLS - 1) // COLS
W = COLS * (CELL + PAD) + PAD
H = nrows * (CELL + LBL + PAD) + PAD + 26
canvas = Image.new("RGBA", (W, H), (26, 24, 21, 255))
d = ImageDraw.Draw(canvas)
d.text((PAD, 6), "Cursores instalados y vivos (4x)  -  punto rojo = hotspot", fill=(255, 209, 0, 255))
try:
    f = ImageFont.truetype("segoeui.ttf", 13)
except Exception:
    f = None
for i, (role, ims, hot) in enumerate(rows):
    cx = PAD + (i % COLS) * (CELL + PAD)
    cy = PAD + 22 + (i // COLS) * (CELL + LBL + PAD)
    # checkerboard
    for yy in range(0, CELL, 16):
        for xx in range(0, CELL, 16):
            col = (52, 50, 46, 255) if ((xx//16 + yy//16) % 2 == 0) else (38, 36, 33, 255)
            d.rectangle([cx+xx, cy+yy, cx+xx+15, cy+yy+15], fill=col)
    im = ims[0].resize((CELL, CELL), Image.NEAREST)
    canvas.alpha_composite(im, (cx, cy))
    if hot:
        hx, hy = hot[0]*SC + cx, hot[1]*SC + cy
        d.ellipse([hx-2, hy-2, hx+2, hy+2], fill=(255, 40, 40, 255))
    d.text((cx, cy + CELL + 4), PRETTY.get(role, role), fill=(230, 226, 216, 255), font=f)
    if len(ims) > 1:
        d.text((cx + CELL - 22, cy + CELL + 4), "%df" % len(ims), fill=(255, 209, 0, 255), font=f)
out = os.path.join(PV, "final_sheet.png")
canvas.save(out)
print("saved", out, canvas.size)
