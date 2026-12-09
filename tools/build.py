
import sys, os, json, hashlib, math
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from curlib import *

from PIL import ImageFont

PACK = os.path.join(BASE, "pack"); os.makedirs(PACK, exist_ok=True)
PV   = os.path.join(BASE, "preview")

# ---------- derived art ----------
def crossfade(a, b, t):
    pa = a.convert("RGBa"); pb = b.convert("RGBa")
    out = Image.blend(pa, pb, t).convert("RGBA")
    return out

def mask_keep(im, keep):
    """keep(x,y) -> bool"""
    out = Image.new("RGBA", im.size, (0,0,0,0)); s = im.load(); d = out.load()
    for y in range(im.height):
        for x in range(im.width):
            if keep(x, y): d[x,y] = s[x,y]
    return out

def make_no(im):
    d = ImageDraw.Draw(im)
    BLACK, GOLD = (14,10,4,255), (255,209,0,255)
    d.line([(6,6),(26,26)], fill=BLACK, width=6)
    d.line([(8.5,8.5),(23.5,23.5)], fill=GOLD, width=3)
    return im

# ---------- build the 17 roles ----------
roles = []
def add(role, label, fname, frames, delays, hotspot, source, why, group):
    ext = ".ani" if len(frames) > 1 else ".cur"
    path = os.path.join(PACK, fname + ext)
    if len(frames) > 1:
        write_ani(path, frames, hotspot[0], hotspot[1], delays)
    else:
        write_cur(path, frames[0], hotspot[0], hotspot[1])
    roles.append({"role": role, "label": label, "file": fname + ext, "frames": len(frames),
                  "delays": delays if len(frames) > 1 else None, "hotspot": list(hotspot),
                  "source": source, "why": why, "group": group})

gaunt   = art("gauntlet", "on")
gaunt_c = art("gauntlet cast", "on")
gaunt_o = art("gauntlet cast", "off")

# Arrow
add("Arrow", "Normal Select", "wow-normal-select", [gaunt], [], (1,1),
    "Pointer gauntlet on (WoW, default desde Vanilla)", "Es EL cursor de WoW: el guante. Igual que el pack viejo pero autentico y con hotspot real.", "core")

# Help -> questdone "?"
add("Help", "Help Select", "wow-help", [art("questdone","on")], [], (0,0),
    "Pointer questdone on (el '?' de entrega de mision)", "Windows dibuja '?' para ayuda; en WoW el '?' significa 'anda a entregar/te falta algo'.", "core")

# Working in background
frames = make_working_v2(gaunt, 12, cx=25.5, cy=6.5, rad=3.0)
spot, score = (22,0), 0
add("AppStarting", "Working in Background", "wow-working", frames, [70]*12, (1,1),
    "gauntlet on + anillo dorado generado", "Windows muestra flecha+spinner cuando un programa arranca; el guante lleva 12 frames de orbe girando.", "core")

# Busy -> gauntlet cast pulse
wp = [crossfade(gaunt_o, gaunt_c, t) for t in (0.0, 0.35, 0.7, 1.0, 0.7, 0.35)]
add("Wait", "Busy", "wow-busy", wp, [130]*len(wp), (1,1),
    "Pointer gauntlet cast off/on en crossfade", "En WoW el guante se pone azul y brilla mientras casteas = 'estoy ocupado'.", "core")

# Crosshair
add("Crosshair", "Precision Select", "wow-crosshair", [art("crosshairs","on")], [], (16,16),
    "Pointer crosshairs on (Cata 4.0.3a)", "En WoW es el cursor de apuntar al suelo/AoE: circulo dorado + centro rojo.", "core")

# IBeam + NWPen
ibeam = make_ibeam()
add("IBeam", "Text Select", "wow-text", [ibeam], [], (16,16),
    "generado (paleta WoW)", "WoW no tiene cursor de texto; I-beam dorado con bisel para que combine.", "custom")
add("NWPen", "Handwriting", "wow-pen", [ibeam], [], (16,16),
    "generado (paleta WoW)", "Solo aparece con lapiz/tableta; mismo I-beam para no inventar arte.", "custom")

# No -> unknown2 ring + slash
no_im = art("unknown2", "on")
add("No", "Unavailable", "wow-unavailable", [make_no(no_im)], [], (16,16),
    "Pointer unknown2 on + barra diagonal", "WoW no tiene cursor de 'prohibido'; uso el anillo de unknown2 con la barra de prohibicion.", "custom")

# SizeAll + SizeNS/WE + diagonals
cm = art("cursormove", "on")
add("SizeAll", "Move", "wow-move", [cm], [], (16,16),
    "Pointer cursormove on (CursorMove, Vanilla)", "Las 4 flechas de mover: identico al original de WoW.", "size")
add("SizeNS", "Vertical Resize", "wow-size-ns",
    [mask_keep(cm, lambda x,y: abs(x-15.5) <= 3.5 or (abs(y-15.5) >= 6 and abs(x-15.5) <= 6.5))], [], (16,16),
    "cursormove recortado al eje vertical", "Windows necesita ↕; recorto los brazos horizontales del cursor de mover de WoW.", "size")
add("SizeWE", "Horizontal Resize", "wow-size-we",
    [mask_keep(cm, lambda x,y: abs(y-15.5) <= 3.5 or (abs(x-15.5) >= 6 and abs(y-15.5) <= 6.5))], [], (16,16),
    "cursormove recortado al eje horizontal", "Idem para ↔.", "size")
add("SizeNWSE", "Diagonal Resize 1", "wow-size-nwse", [art("sizeright","on")], [], (16,16),
    "Pointer sizeright on (WoD 6.1.0)", "La flecha ↖↘ autentica de resize de WoW.", "size")
add("SizeNESW", "Diagonal Resize 2", "wow-size-nesw", [art("sizeleft","on")], [], (16,16),
    "Pointer sizeleft on (WoD 6.1.0)", "La flecha ↗↙ autentica de resize de WoW.", "size")

# Alternate
add("UpArrow", "Alternate Select", "wow-alt", [art("small-openhand","on")], [], (6,5),
    "Pointer small-openhand on (WoD)", "La mano abierta chica: 'la mano que se abre'.", "core")

# Hand / link
ho, hn = art("openhand","off"), art("openhand","on")
hand = [crossfade(ho, hn, t) for t in (1.0, 0.62, 0.30, 0.62, 1.0)]
add("Hand", "Link Select", "wow-link", hand, [140]*len(hand), (3,2),
    "Pointer openhand off/on en crossfade", "La manito de WoW. Se abre/ilumina igual que cuando pasas el mouse sobre algo interactivo.", "core")

# Person
add("Person", "Person Select", "wow-person", [art("talk","on")], [], (0,0),
    "Pointer talk on (Vanilla)", "El globo de dialogo = persona/NPC con quien hablar.", "extra")

# Pin
add("Pin", "Location Select", "wow-pin", [art("Map pin","on")], [], (16,16),
    "Pointer Map pin on (SL 9.0.1)", "Pin de mapa para seleccionar ubicacion.", "extra")

manifest = {
    "name": "WoW Classic Cursors",
    "version": "1.0.0",
    "author": "jjmil",
    "game": "World of Warcraft (Vanilla / Classic Era)",
    "roles": roles,
}
json.dump(manifest, open(os.path.join(PACK, "manifest.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print("roles:", len(roles))
for r in roles:
    p = os.path.join(PACK, r["file"])
    print(f'  {r["role"]:12} {r["file"]:24} {r["frames"]:2}f {os.path.getsize(p):6}B hs={r["hotspot"]}')