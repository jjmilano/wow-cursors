
import sys, os, json, ctypes, ctypes.wintypes as wt
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
import struct

PACK = os.path.join(BASE,"pack")
man = json.load(open(os.path.join(PACK,"manifest.json"), encoding="utf-8"))
IDS = {"Arrow":32512,"IBeam":32513,"Wait":32514,"Crosshair":32515,"UpArrow":32516,
       "NWPen":32631,"SizeNWSE":32642,"SizeNESW":32643,"SizeWE":32644,"SizeNS":32645,
       "SizeAll":32646,"No":32648,"Hand":32649,"AppStarting":32650,"Help":32651,
       "Pin":32671,"Person":32672}
u = ctypes.WinDLL("user32", use_last_error=True); g = ctypes.WinDLL("gdi32", use_last_error=True)
u.LoadCursorW.restype = wt.HANDLE; u.LoadCursorW.argtypes=[wt.HANDLE, wt.LPCWSTR]
class ICONINFO(ctypes.Structure):
    _fields_=[("fIcon",wt.BOOL),("xHotspot",wt.DWORD),("yHotspot",wt.DWORD),("hbmMask",wt.HBITMAP),("hbmColor",wt.HBITMAP)]
u.GetIconInfo.argtypes=[wt.HANDLE, ctypes.POINTER(ICONINFO)]
g.DeleteObject.argtypes=[wt.HANDLE]
g.DeleteObject.restype=wt.BOOL
class BMIH(ctypes.Structure):
    _fields_=[("biSize",wt.DWORD),("biWidth",wt.LONG),("biHeight",wt.LONG),("biPlanes",wt.WORD),
              ("biBitCount",wt.WORD),("biCompression",wt.DWORD),("biSizeImage",wt.DWORD),
              ("biXPelsPerMeter",wt.LONG),("biYPelsPerMeter",wt.LONG),("biClrUsed",wt.DWORD),("biClrImportant",wt.DWORD)]

def dib(hbm):
    bm = BMIH(); bm.biSize = ctypes.sizeof(BMIH)
    g.GetObjectW.argtypes=[wt.HANDLE, ctypes.c_int, ctypes.c_void_p]
    g.GetObjectW.restype = ctypes.c_int
    if not g.GetObjectW(hbm, ctypes.sizeof(BMIH), ctypes.byref(bm)): return None
    w,h = bm.biWidth, abs(bm.biHeight)
    buf = ctypes.create_string_buffer(w*h*4)
    bi = BMIH(); bi.biSize=ctypes.sizeof(BMIH); bi.biWidth=w; bi.biHeight=-h; bi.biPlanes=1
    bi.biBitCount=32; bi.biCompression=0
    u.GetDC.restype = ctypes.c_void_p; u.GetDC.argtypes = [wt.HANDLE]
    u.ReleaseDC.argtypes = [wt.HANDLE, ctypes.c_void_p]
    hdc = u.GetDC(None)
    g.GetDIBits.argtypes = [ctypes.c_void_p, wt.HANDLE, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]
    g.GetDIBits.restype = ctypes.c_int
    n = g.GetDIBits(hdc, hbm, 0, h, buf, ctypes.byref(bi), 0)
    u.ReleaseDC(None, hdc)
    if n == 0: return None
    im = Image.new("RGBA",(w,h)); p = im.load(); raw = buf.raw
    for y in range(h):
        for x in range(w):
            b,gg,r,a = raw[(y*w+x)*4:(y*w+x)*4+4]
            p[x,y]=(r,gg,b,a)
    return im

def our_frames(path):
    data=open(path,"rb").read()
    blobs=[]
    if data[:4]!=b"RIFF": blobs=[data]
    else:
        pos=12
        while pos+8<=len(data):
            cid=data[pos:pos+4]; sz=struct.unpack("<I",data[pos+4:pos+8])[0]; body=data[pos+8:pos+8+sz]
            if cid==b"LIST" and body[:4]==b"fram":
                q=4
                while q+8<=len(body):
                    sid=body[q:q+4]; ssz=struct.unpack("<I",body[q+4:q+8])[0]
                    if sid==b"icon": blobs.append(body[q+8:q+8+ssz])
                    q+=8+ssz+(ssz&1)
            pos+=8+sz+(sz&1)
    out=[]
    for blob in blobs:
        off=struct.unpack("<I",blob[6+12:6+16])[0]; b2=blob[off:]
        hs,w,h2,pl,bpp=struct.unpack("<IiiHH",b2[0:16]); h=h2//2; px=b2[hs:]
        im=Image.new("RGBA",(w,h)); p=im.load()
        for y in range(h):
            base=(h-1-y)*w*4
            for x in range(w):
                bb,gg2,rr,aa=px[base+x*4:base+x*4+4]; p[x,y]=(rr,gg2,bb,aa)
        out.append(im)
    return out

rows=[]
for r in man["roles"]:
    sid = IDS[r["role"]]
    h = u.LoadCursorW(None, ctypes.cast(sid, wt.LPCWSTR))
    ii = ICONINFO(); ok = h and u.GetIconInfo(h, ctypes.byref(ii))
    live = dib(ii.hbmColor) if ok else None
    if ok:
        if ii.hbmMask: g.DeleteObject(ii.hbmMask)
        if ii.hbmColor: g.DeleteObject(ii.hbmColor)
    frs = our_frames(os.path.join(PACK, r["file"]))
    best = None
    if live is not None:
        for f in frs:
            if f.size != live.size: continue
            # ignore alpha=0 pixels
            d = 0; n = 0
            la, fa = live.load(), f.load()
            for y in range(live.height):
                for x in range(live.width):
                    if fa[x,y][3] > 8:
                        n += 1
                        d += sum(abs(la[x,y][i]-fa[x,y][i]) for i in range(3))
            best = (d/max(n,1), live.size, n)
    rows.append((r["role"], sid, live.size if live else None, round(best[0],1) if best else None, best[2] if best else 0))

print(f'{"role":12} {"id":6} {"size":9} {"meanDiff":8} {"px":5}')
for role,sid,sz,d,n in rows:
    print(f'{role:12} {sid:<6} {str(sz):9} {str(d):8} {n:5}')