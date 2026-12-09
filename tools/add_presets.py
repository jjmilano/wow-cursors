"""Agrega/refresca los presets de la libreria a partir de los defaults de cada rol."""
import json
from pathlib import Path

here = Path(__file__).resolve().parent.parent
path = here / "app" / "assets" / "library.json"
lib = json.loads(path.read_text(encoding="utf-8"))

defaults = {r["id"]: r["default"] for r in lib["roles"]}
suave = {
    "Arrow": "gauntlet", "Help": "quest-done", "AppStarting": "gauntlet",
    "Wait": "gauntlet-cast", "Crosshair": "crosshairs", "IBeam": "custom-ibeam",
    "NWPen": "custom-ibeam", "No": "custom-no", "SizeAll": "cursormove",
    "SizeNS": "cursormove", "SizeWE": "cursormove", "SizeNWSE": "size-right",
    "SizeNESW": "size-left", "UpArrow": "openhand-small", "Hand": "openhand",
    "Person": "talk", "Pin": "map-pin",
}
assert set(suave) == set(defaults), "el preset suave no cubre todos los roles"

lib["presets"] = [
    {"id": "clasico", "label": "WoW completo", "assign": defaults},
    {"id": "suave", "label": "Suave (sin animaciones)", "assign": suave},
]
path.write_text(json.dumps(lib, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print("presets:", [p["id"] for p in lib["presets"]], "roles:", len(defaults))
