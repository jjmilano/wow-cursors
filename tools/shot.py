import ctypes, time, sys
from ctypes import wintypes
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)   # per-monitor DPI aware
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()
from PIL import ImageGrab

u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.FindWindowW.restype = wintypes.HWND
u32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
u32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_uint]

title = sys.argv[1] if len(sys.argv) > 1 else "WoW Cursors"
out = sys.argv[2] if len(sys.argv) > 2 else r"preview\app-shot.png"

hwnd = None
for _ in range(40):
    hwnd = u32.FindWindowW(None, title)
    if hwnd:
        break
    time.sleep(0.25)
if not hwnd:
    print("NO WINDOW:", title)
    sys.exit(1)

HWND_TOPMOST = wintypes.HWND(-1)
SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW = 0x0002, 0x0001, 0x0040
u32.ShowWindow(hwnd, 9)
u32.SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW)
u32.SetForegroundWindow(hwnd)
time.sleep(1.5)

r = wintypes.RECT()
u32.GetWindowRect(hwnd, ctypes.byref(r))
print("rect", r.left, r.top, r.right, r.bottom)
img = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom), all_screens=True)
img.save(out)
print("saved", out, img.size)
