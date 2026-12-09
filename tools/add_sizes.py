import sys, os, json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from curlib import art, mask_keep

BASE = str(Path(__file__).resolve().parent.parent)
LIB = os.path.join(BASE, "app", "assets", "library.json")
FDIR = os.path.join(BASE, "app", "assets", "frames")

cm = art("cursormove", "on")
cx = cy = 15.5
# Doble flecha vertical: eje central, mas las cabezas que se abren cerca de las puntas.
# (recortar solo por una banda de x dejaba restos de los brazos horizontales en +)
keep_v = lambda x, y: abs(x - cx) <= 3.5 or (abs(y - cy) >= 6 and abs(x - cx) <= 6.5)
# Idem horizontal, con los ejes intercambiados.
keep_h = lambda x, y: abs(y - cy) <= 3.5 or (abs(x - cx) >= 6 and abs(y - cy) <= 6.5)

specs = [
    ("size-ns", "Resize vertical", "Las flechas de 'Mover' de WoW recortadas al eje vertical (arriba/abajo).", keep_v),
    ("size-we", "Resize horizontal", "El mismo cursor de 'Mover' recortado al eje horizontal (izquierda/derecha).", keep_h),
]

lib = json.load(open(LIB, encoding="utf-8"))
lib["entries"] = [e for e in lib["entries"] if e["id"] not in ("size-ns", "size-we")]

for eid, label, desc, keep in specs:
    img = mask_keep(cm, keep)
    name = eid + "-0.png"
    img.save(os.path.join(FDIR, name))
    entry = {
        "id": eid, "label": label, "desc": desc, "group": "wow",
        "hotspot": [16, 16], "delay": 0, "animated": False,
        "frames": ["frames/" + name], "nframes": 1,
    }
    idx = next((i for i, e in enumerate(lib["entries"]) if e["id"] == "cursormove"), -1)
    lib["entries"].insert(idx + 1, entry)

for r in lib["roles"]:
    if r["id"] == "SizeNS":
        r["default"] = "size-ns"
    if r["id"] == "SizeWE":
        r["default"] = "size-we"

json.dump(lib, open(LIB, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("entries:", len(lib["entries"]))

cfg = os.path.join(os.environ["APPDATA"], "WoWCursors", "config.json")
if os.path.exists(cfg):
    os.remove(cfg)
    print("config borrada")
