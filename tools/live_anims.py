
import sys, os, ctypes, ctypes.wintypes as wt
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
from PIL import ImageDraw
u = ctypes.WinDLL("user32", use_last_error=True); g = ctypes.WinDLL("gdi32", use_last_error=True)
u.LoadCursorW.restype = wt.HANDLE; u.LoadCursorW.argtypes=[wt.HANDLE, wt.LPCWSTR]
u.GetDC.restype=ctypes.c_void_p; u.GetDC.argtypes=[wt.HANDLE]
u.ReleaseDC.restype=ctypes.c_int; u.ReleaseDC.argtypes=[wt.HANDLE, ctypes.c_void_p]
g.DeleteObject.argtypes=[wt.HANDLE]
class ICONINFO(ctypes.Structure):
    _fields_=[("fIcon",wt.BOOL),("xHotspot",wt.DWORD),("yHotspot",wt.DWORD),("hbmMask",wt.HBITMAP),("hbmColor",wt.HBITMAP)]
u.GetIconInfo.argtypes=[wt.HANDLE, ctypes.POINTER(ICONINFO)]
class BMIH(ctypes.Structure):
    _fields_=[("biSize",wt.DWORD),("biWidth",wt.LONG),("biHeight",wt.LONG),("biPlanes",wt.WORD),("biBitCount",wt.WORD),("biCompression",wt.DWORD),("biSizeImage",wt.DWORD),("biXPelsPerMeter",wt.LONG),("biYPelsPerMeter",wt.LONG),("biClrUsed",wt.DWORD),("biClrImportant",wt.DWORD)]
g.GetDIBits.argtypes=[ctypes.c_void_p, wt.HANDLE, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]
g.GetDIBits.restype=ctypes.c_int
g.GetObjectW.argtypes=[wt.HANDLE, ctypes.c_int, ctypes.c_void_p]

def live_img(sid):
    h = u.LoadCursorW(None, ctypes.cast(sid, wt.LPCWSTR))
    ii = ICONINFO(); u.GetIconInfo(h, ctypes.byref(ii))
    bm = BMIH(); bm.biSize=ctypes.sizeof(BMIH); g.GetObjectW(ii.hbmColor, ctypes.sizeof(BMIH), ctypes.byref(bm))
    w,hh = bm.biWidth, abs(bm.biHeight)
    buf = ctypes.create_string_buffer(w*hh*4)
    bi = BMIH(); bi.biSize=ctypes.sizeof(BMIH); bi.biWidth=w; bi.biHeight=-hh; bi.biPlanes=1; bi.biBitCount=32
    hdc = u.GetDC(None)
    g.GetDIBits(hdc, ii.hbmColor, 0, hh, buf, ctypes.byref(bi), 0)
    # mask
    mbuf = ctypes.create_string_buffer(((w+15)//16*2)*hh)
    mb = BMIH(); mb.biSize=ctypes.sizeof(BMIH); mb.biWidth=w; mb.biHeight=-hh; mb.biPlanes=1; mb.biBitCount=1
    g.GetDIBits(hdc, ii.hbmMask, 0, hh, mbuf, ctypes.byref(mb), 0)
    u.ReleaseDC(None, hdc)
    im = Image.new("RGBA",(w,hh)); p=im.load(); raw=buf.raw; mraw=mbuf.raw
    stride = ((w+15)//16)*2
    for y in range(hh):
        for x in range(w):
            b,gg,r,a = raw[(y*w+x)*4:(y*w+x)*4+4]
            bit = (mraw[y*stride + x//8] >> (7-(x%8))) & 1
            if a == 0 and bit == 0: a = 255
            p[x,y]=(r,gg,b,a)
    g.DeleteObject(ii.hbmMask); g.DeleteObject(ii.hbmColor)
    return im

ids = {"Hand":32649, "Wait":32514, "AppStarting":32650}
tiles=[]
for name,sid in ids.items():
    im = live_img(sid); tiles.append((name,im))
W = 3*(32*5+16)+16
sheet = Image.new("RGB",(W,32*5+40),(28,28,30)); d=ImageDraw.Draw(sheet)
for i,(name,im) in enumerate(tiles):
    x0 = 16+i*(32*5+16)
    d.rectangle([x0,16,x0+159,175], fill=(240,240,240))
    big = im.resize((160,160), Image.NEAREST); sheet.paste(big,(x0,16),big)
    d.text((x0,180), name, fill=(240,240,240))
sheet.save(os.path.join(BASE,"preview","live_anims.png"))
print("saved", sheet.size)