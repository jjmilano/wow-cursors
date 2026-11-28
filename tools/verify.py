
import sys, os, json, ctypes, ctypes.wintypes as wt
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
from PIL import ImageFont

PACK = os.path.join(BASE, "pack"); PV = os.path.join(BASE, "preview")
man = json.load(open(os.path.join(PACK, "manifest.json"), encoding="utf-8"))

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.LoadCursorFromFileW.restype = wt.HANDLE
user32.LoadCursorFromFileW.argtypes = [wt.LPCWSTR]
class ICONINFO(ctypes.Structure):
    _fields_ = [("fIcon", wt.BOOL), ("xHotspot", wt.DWORD), ("yHotspot", wt.DWORD),
                ("hbmMask", wt.HBITMAP), ("hbmColor", wt.HBITMAP)]
user32.GetIconInfo.argtypes = [wt.HANDLE, ctypes.POINTER(ICONINFO)]
gdi = ctypes.WinDLL("gdi32")
gdi.DeleteObject.argtypes = [wt.HANDLE]

def alpha_frames(data):
    # reuse curlib writer structures: parse generated file back
    import struct
    if data[:4] != b"RIFF":
        return [data]
    pos, frames = 12, []
    while pos + 8 <= len(data):
        cid = data[pos:pos+4]; sz = struct.unpack("<I", data[pos+4:pos+8])[0]
        body = data[pos+8:pos+8+sz]
        if cid == b"LIST" and body[:4] == b"fram":
            p = 4
            while p + 8 <= len(body):
                sid = body[p:p+4]; ssz = struct.unpack("<I", body[p+4:p+8])[0]
                if sid == b"icon": frames.append(body[p+8:p+8+ssz])
                p += 8 + ssz + (ssz & 1)
        pos += 8 + sz + (sz & 1)
    return frames

def cur_pixels(buf):
    import struct
    off = struct.unpack("<I", buf[6+12:6+16])[0]
    blob = buf[off:]
    hs, w, h2, pl, bpp = struct.unpack("<IiiHH", blob[0:16])
    h = h2//2; px = blob[hs:]
    im = Image.new("RGBA",(w,h)); pim = im.load(); row = w*4
    for y in range(h):
        base = (h-1-y)*row
        for x in range(w):
            b,g,r,a = px[base+x*4:base+x*4+4]; pim[x,y] = (r,g,b,a)
    return im

report = []
for r in man["roles"]:
    p = os.path.join(PACK, r["file"])
    h = user32.LoadCursorFromFileW(p)
    ok = bool(h)
    hot = None
    if ok:
        ii = ICONINFO()
        if user32.GetIconInfo(h, ctypes.byref(ii)):
            hot = (ii.xHotspot, ii.yHotspot)
            if ii.hbmMask: gdi.DeleteObject(ii.hbmMask)
            if ii.hbmColor: gdi.DeleteObject(ii.hbmColor)
    data = open(p, "rb").read()
    frames = alpha_frames(data)
    imgs = [cur_pixels(f) for f in frames]
    report.append({"role": r["role"], "file": r["file"], "loads": ok, "hotspot_windows": hot,
                   "hotspot_manifest": r["hotspot"], "nframes_file": len(frames), "frames": len(imgs)})
    print(f'{r["role"]:12} load={ok} win_hs={hot} man_hs={tuple(r["hotspot"])} frames={len(imgs)}')

json.dump(report, open(os.path.join(PACK, "verify.json"), "w"), indent=1)
print("ALL LOAD OK:", all(x["loads"] for x in report))
print("HOTSPOT MATCH:", all(tuple(x["hotspot_windows"]) == tuple(x["hotspot_manifest"]) for x in report if x["hotspot_windows"]))
