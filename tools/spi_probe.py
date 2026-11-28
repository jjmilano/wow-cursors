
import ctypes, ctypes.wintypes as wt
u = ctypes.WinDLL("user32", use_last_error=True)
u.SystemParametersInfoW.argtypes = [wt.UINT, wt.UINT, ctypes.c_void_p, wt.UINT]
u.SystemParametersInfoW.restype = wt.BOOL
for flags in (0, 1, 2, 3):
    ctypes.set_last_error(0)
    ok = u.SystemParametersInfoW(0x0057, 0, None, flags)
    print("flags", flags, "->", bool(ok), "err", ctypes.get_last_error())
