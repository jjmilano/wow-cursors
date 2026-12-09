import sys, os, json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from curlib import art, make_working_v2

BASE = str(Path(__file__).resolve().parent.parent)
LIB = os.path.join(BASE, "app", "assets", "library.json")
FDIR = os.path.join(BASE, "app", "assets", "frames")

gaunt = art("gauntlet", "on")
frames = make_working_v2(gaunt, 12, cx=25.5, cy=6.5, rad=3.0)
rel = []
for i, f in enumerate(frames):
    name = "gauntlet-working-%d.png" % i
    f.save(os.path.join(FDIR, name))
    rel.append("frames/" + name)

lib = json.load(open(LIB, encoding="utf-8"))
lib["entries"] = [e for e in lib["entries"] if e["id"] != "gauntlet-working"]

entry = {
    "id": "gauntlet-working",
    "label": "Guante trabajando",
    "desc": "El guante con un anillo de orbes girando: 'trabajando en segundo plano'.",
    "group": "wow",
    "hotspot": [1, 1],
    "delay": 70,
    "animated": True,
    "frames": rel,
    "nframes": len(rel),
}
idx = next((i for i, e in enumerate(lib["entries"]) if e["id"] == "gauntlet-cast"), -1)
lib["entries"].insert(idx + 1, entry)

for r in lib["roles"]:
    if r["id"] == "AppStarting":
        r["default"] = "gauntlet-working"
    if r["id"] == "Wait":
        r["default"] = "gauntlet-cast"

json.dump(lib, open(LIB, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("frames:", len(rel), "->", FDIR)
print("entries:", len(lib["entries"]))
for r in lib["roles"]:
    if r["id"] in ("AppStarting", "Wait"):
        print(r["id"], "->", r["default"])

# borrar la config guardada para que tome los defaults nuevos
cfg = os.path.join(os.environ["APPDATA"], "WoWCursors", "config.json")
if os.path.exists(cfg):
    os.remove(cfg)
    print("config borrada:", cfg)
