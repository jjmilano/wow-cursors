import sys, os, json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from curlib import art, crossfade

BASE = str(Path(__file__).resolve().parent.parent)
LIB = os.path.join(BASE, "app", "assets", "library.json")
FDIR = os.path.join(BASE, "app", "assets", "frames")

off, on = art("openhand", "off"), art("openhand", "on")
# Antes: (0.0, 0.5, 1.0, 1.0, 0.5) arrancaba en el frame oscuro. Ahora arranca
# encendido y hace un pulso suave sin llegar a apagarse del todo: se ve bien
# sobre fondos claros Y oscuros (el frame "off" es casi negro).
steps = (1.0, 0.62, 0.30, 0.62, 1.0)
rel = []
for i, t in enumerate(steps):
    f = crossfade(off, on, t)
    name = "openhand-pulse-%d.png" % i
    f.save(os.path.join(FDIR, name))
    rel.append("frames/" + name)

lib = json.load(open(LIB, encoding="utf-8"))
for e in lib["entries"]:
    if e["id"] == "openhand-pulse":
        e["frames"] = rel
        e["nframes"] = len(rel)
        e["delay"] = 140
        e["desc"] = "La misma mano, con un pulso de brillo como al pasar el mouse por un link."
json.dump(lib, open(LIB, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("frames:", len(rel))

cfg = os.path.join(os.environ["APPDATA"], "WoWCursors", "config.json")
if os.path.exists(cfg):
    os.remove(cfg)
