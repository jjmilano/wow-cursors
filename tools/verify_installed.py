import os, sys, json, ctypes, ctypes.wintypes as wt
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import BASE
import winreg

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.LoadCursorFromFileW.restype = wt.HANDLE
user32.LoadCursorFromFileW.argtypes = [wt.LPCWSTR]
class ICONINFO(ctypes.Structure):
    _fields_ = [("fIcon", wt.BOOL), ("xHotspot", wt.DWORD), ("yHotspot", wt.DWORD),
                ("hbmMask", wt.HBITMAP), ("hbmColor", wt.HBITMAP)]
user32.GetIconInfo.argtypes = [wt.HANDLE, ctypes.POINTER(ICONINFO)]
gdi = ctypes.WinDLL("gdi32")
gdi.DeleteObject.argtypes = [wt.HANDLE]

ORDER = ["Arrow","Help","AppStarting","Wait","Crosshair","IBeam","NWPen","No",
         "SizeAll","SizeNS","SizeWE","SizeNWSE","SizeNESW","UpArrow","Hand","Person","Pin"]

def nframes(data):
    import struct
    if data[:4] != b"RIFF":
        return 1
    pos, n = 12, 0
    while pos + 8 <= len(data):
        cid = data[pos:pos+4]; sz = struct.unpack("<I", data[pos+4:pos+8])[0]
        body = data[pos+8:pos+8+sz]
        if cid == b"LIST" and body[:4] == b"fram":
            p = 4
            while p + 8 <= len(body):
                sid = body[p:p+4]; ssz = struct.unpack("<I", body[p+4:p+8])[0]
                if sid == b"icon":
                    n += 1
                p += 8 + ssz + (ssz & 1)
        pos += 8 + sz + (sz & 1)
    return n

k = winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\Cursors")
print("%-12s %-8s %-9s %-7s %s" % ("ROL", "CARGA", "HOTSPOT", "FRAMES", "ARCHIVO"))
ok_all = True
for role in ORDER:
    try:
        path, _ = winreg.QueryValueEx(k, role)
    except FileNotFoundError:
        print("%-12s %-8s %s" % (role, "FALTA", "(sin valor en el registro)"))
        ok_all = False
        continue
    if not os.path.exists(path):
        print("%-12s %-8s %s" % (role, "NO EXISTE", path))
        ok_all = False
        continue
    h = user32.LoadCursorFromFileW(path)
    hot = None
    if h:
        ii = ICONINFO()
        if user32.GetIconInfo(h, ctypes.byref(ii)):
            hot = (ii.xHotspot, ii.yHotspot)
            if ii.hbmMask: gdi.DeleteObject(ii.hbmMask)
            if ii.hbmColor: gdi.DeleteObject(ii.hbmColor)
    n = nframes(open(path, "rb").read())
    if not h:
        ok_all = False
    print("%-12s %-8s %-9s %-7s %s" % (role, "OK" if h else "FALLA", hot, n, os.path.basename(path)))
print()
print("TODO CARGA OK:", ok_all)
