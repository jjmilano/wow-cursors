# -*- coding: utf-8 -*-
"""Agrega 'recs' (cursores recomendados para cada rol) a app/assets/library.json.

Idempotente. Va DESPUES de make_assets.py / add_working.py / add_sizes.py / fix_hand.py,
porque make_assets.py reescribe el JSON y se lleva el campo.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIB = os.path.join(ROOT, "app", "assets", "library.json")

# rol de Windows -> cursores que tienen sentido ahi, en orden de recomendacion
RECS = {
    "Arrow": ["gauntlet", "4u-pointer", "4u-wow-pointer-2", "4u-wow-pointer-5", "4u-wow-pointer-7"],
    "Help": ["quest-done", "quest-start", "quest-interact", "campaign-quest", "legendary-quest"],
    "AppStarting": ["gauntlet-working", "gauntlet", "4u-pointer"],
    "Wait": ["gauntlet-cast", "4u-wow-pointer-4", "gauntlet"],
    "Crosshair": ["crosshairs", "unknown2"],
    "IBeam": ["custom-ibeam"],
    "NWPen": ["custom-ibeam"],
    "No": ["custom-no"],
    "SizeAll": ["cursormove", "size-panel"],
    "SizeNS": ["size-ns", "cursormove"],
    "SizeWE": ["size-we", "cursormove"],
    "SizeNWSE": ["size-right", "size-left", "size-panel"],
    "SizeNESW": ["size-left", "size-right", "size-panel"],
    "UpArrow": ["openhand-small", "openhand", "openhand-glow", "openhand-pulse"],
    "Hand": ["openhand-pulse", "openhand", "openhand-glow", "openhand-small"],
    "Person": ["talk", "inspect", "gear"],
    "Pin": ["map-pin", "crosshairs"],
}

lib = json.load(open(LIB, encoding="utf-8"))
ids = {e["id"] for e in lib["entries"]}
bad = []
roles = []
for r in lib["roles"]:
    recs = [i for i in RECS.get(r["id"], [r["default"]]) if i in ids]
    for i in RECS.get(r["id"], []):
        if i not in ids:
            bad.append(i)
    if r["default"] not in recs:
        recs.insert(0, r["default"])
    roles.append({
        "id": r["id"], "label": r["label"], "why": r["why"],
        "default": r["default"], "recs": recs, "group": r["group"],
    })
lib["roles"] = roles
json.dump(lib, open(LIB, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("roles con recomendados:", sum(1 for r in roles if r["recs"]), "| total recs:", sum(len(r["recs"]) for r in roles))
if bad:
    print("AVISO ids inexistentes:", sorted(set(bad)))
    sys.exit(1)
