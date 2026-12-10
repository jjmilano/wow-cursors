
import sys, os, json, shutil
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from curlib import *

import base64, io, re
FRAME_RE = re.compile(r'(\d+(?:\.\d+)?)%\s*\{\s*cursor:\s*url\("data:image/webp;base64,([^"]+)"\)\s*(-?\d+)\s+(-?\d+)\s*,\s*auto', re.S)
def parse_css(path):
    s = open(path, encoding="utf-8").read()
    frames, hotspot = [], None
    for pct, b64, x, y in FRAME_RE.findall(s):
        img = Image.open(io.BytesIO(base64.b64decode(b64))); img.load()
        frames.append((float(pct), img.convert("RGBA")))
        hotspot = (int(x), int(y))
    return frames, hotspot


BASE = str(Path(__file__).resolve().parent.parent)
CSS  = os.path.join(BASE, "css")
APP  = os.path.join(BASE, "app")
FR   = os.path.join(APP, "assets", "frames")
os.makedirs(FR, exist_ok=True)
for f in os.listdir(FR):
    os.remove(os.path.join(FR, f))

def pulse(name, t_steps=(0.0,0.35,0.7,1.0,0.7,0.35), delay=130):
    off, on = art(name,"off"), art(name,"on")
    fr = [crossfade(off,on,t) for t in t_steps]
    return fr, delay

def pulse2(name, t_steps=(1.0,0.62,0.30,0.62,1.0), delay=140):
    return pulse(name, t_steps, delay)

# (id, label, desc, group, source, hotspot, anim)
W = [
 ("gauntlet","Guante de WoW","El cursor clasico de WoW desde Vanilla.",'wow',"gauntlet",(1,1),None),
 ("gauntlet-cast","Guante casteando","Glow azul: en WoW aparece mientras casteas una skill.",'wow',"gauntlet cast",(1,1),"pulse"),
 ("openhand","Mano abierta","La mano de 'esto se puede clickear' (WotLK).",'wow',"openhand",(7,3),None),
 ("openhand-pulse","Mano abierta alt","La misma mano, encendiedose y apagandose como al hacer hover.",'wow',"openhand",(7,3),"pulse2"),
 ("openhand-glow","Mano abierta brillante","Version glow de la mano abierta.",'wow',"openhandglow",(7,3),None),
 ("openhand-small","Mano chica","Version chica de la mano abierta (WoD).",'wow',"small-openhand",(12,6),None),
 ("crosshairs","Mira","Anillo dorado: apuntar a un lugar del suelo (Cata).",'wow',"crosshairs",(16,16),None),
 ("cursormove","Mover","Las 4 flechas de mover (Vanilla).",'wow',"cursormove",(16,16),None),
 ("size-left","Flecha diagonal 1","Flecha de resize ↗↙ (WoD).",'wow',"sizeleft",(16,16),None),
 ("size-right","Flecha diagonal 2","Flecha de resize ↖↘ (WoD).",'wow',"sizeright",(16,16),None),
 ("size-panel","Panel de resize","Cursor de resize con marco biselado.",'wow',"size",(0,0),None),
 ("quest-done","Signo de pregunta","Entregar mision: te falta volver al NPC.",'wow',"questdone",(0,0),None),
 ("quest-start","Signo de exclamacion","Mision nueva disponible.",'wow',"quest",(0,0),None),
 ("quest-interact","Interactuar con mision","Objeto de mision.",'wow',"quest interact",(0,0),None),
 ("campaign-quest","Mision de campana","Historia principal.",'wow',"campaignquest",(0,0),None),
 ("legendary-quest","Mision legendaria","Mision de legendaria.",'wow',"legendaryquest",(0,0),None),
 ("talk","Globo de dialogo","Hablar con un NPC.",'wow',"talk",(0,0),None),
 ("mail","Carta","Buzon de correo.",'wow',"mail",(0,0),None),
 ("pickup","Levantar objeto","Loot / recoger.",'wow',"pickup",(0,0),None),
 ("lootall","Lootear todo","Boton de lootear todo.",'wow',"lootall",(0,0),None),
 ("skin","Desollar","Skinning.",'wow',"skin",(0,0),None),
 ("mine","Minar","Mineria.",'wow',"mine",(0,0),None),
 ("herb","Herboristeria","Recolectar hierbas.",'wow',"herb",(0,0),None),
 ("fishing","Pescar","Anzuelo.",'wow',"fishinghook",(0,0),None),
 ("sawblade","Sierra","Sierra de profesion.",'wow',"sawblade",(0,0),None),
 ("inspect","Inspeccionar","Lupa: mirar el equipo de otro jugador.",'wow',"inspect",(0,0),None),
 ("gear","Engranaje","Interactuar / opciones.",'wow',"gear",(0,0),None),
 ("repair","Reparar","Reparar equipo.",'wow',"repair",(0,0),None),
 ("flight","Ruta de vuelo","Maestro de vuelo (gryphon).",'wow',"flight",(0,0),None),
 ("hearth","Piedra de hogar","Volver a la taberna.",'wow',"hearth",(0,0),None),
 ("buy","Comprar","Tienda. Mismo arte que Bolsa.",'wow',"buy",(0,0),None),
 ("sell","Vender","Vender items.",'wow',"sell",(0,0),None),
 ("bag","Bolsa","Inventario.",'wow',"bag",(0,0),None),
 ("lock","Candado","Cerrado / abrir.",'wow',"lock",(0,0),None),
 ("unknown2","Disco dorado","Cursor generico de WoW.",'wow',"unknown2",(0,0),None),
 ("map-pin","Pin de mapa","Marcar un lugar en el mapa (SL).",'wow',"Map pin",(0,0),None),
]

entries = []
for eid, label, desc, group, src, hs, anim in W:
    if anim == "pulse": frames, delay = pulse(src)
    elif anim == "pulse2": frames, delay = pulse2(src)
    else: frames, delay = [art(src,"on")], 120
    entries.append(dict(id=eid, label=label, desc=desc, group=group, hotspot=list(hs),
                        frames=frames, delay=delay, animated=len(frames)>1))

# custom
entries.append(dict(id="custom-ibeam", label="I-beam dorado", desc="Dibujado a mano en la paleta de WoW (WoW no tiene cursor de texto).",
                    group="custom", hotspot=[16,16], frames=[make_ibeam()], delay=120, animated=False))
no_im = art("unknown2","on")
from PIL import ImageDraw as _ID
d = _ID.Draw(no_im)
d.line([(6,6),(26,26)], fill=(14,10,4,255), width=6)
d.line([(8.5,8.5),(23.5,23.5)], fill=(255,209,0,255), width=3)
entries.append(dict(id="custom-no", label="Prohibido", desc="Anillo de WoW + barra diagonal (WoW no tiene cursor de prohibido).",
                    group="custom", hotspot=[0,0], frames=[no_im], delay=120, animated=False))

# 4u animated arrows
ARROWS = [("world-of-warcraft-pointer","Flecha animada 1 (pulso)"),
          ("world-of-warcraft-wow-pointer-2","Flecha animada 2 (sutil)"),
          ("world-of-warcraft-wow-pointer-3","Flecha animada 3 (orbe cicla color)"),
          ("world-of-warcraft-wow-pointer-4","Flecha animada 4 (orbe pulsa)"),
          ("world-of-warcraft-wow-pointer-5","Flecha animada 5 (glow)"),
          ("world-of-warcraft-wow-pointer-6","Ojo (Inspect)"),
          ("world-of-warcraft-wow-pointer-7","Flecha con chispas")]
for slug, label in ARROWS:
    fr, hs = parse_css(os.path.join(CSS, slug + ".css"))
    ims = [im for _, im in fr]
    if not ims: continue
    entries.append(dict(id="4u-"+slug.replace("world-of-warcraft-",""), label=label,
                        desc="Arte de cursors-4u (animado, 32x32).", group="4u",
                        hotspot=list(hs) if hs else [7,2], frames=ims, delay=90, animated=len(ims)>1))

# write frames
lib = []
for e in entries:
    paths = []
    for i, im in enumerate(e["frames"]):
        fn = f'{e["id"]}-{i}.png'
        im.save(os.path.join(FR, fn))
        paths.append("frames/"+fn)
    lib.append({k:v for k,v in e.items() if k!="frames"} | {"frames":paths, "nframes":len(paths)})

man = json.load(open(os.path.join(BASE,"pack","manifest.json"), encoding="utf-8"))
REC = {"Arrow":"gauntlet","Help":"quest-done","AppStarting":"gauntlet","Wait":"gauntlet-cast",
       "Crosshair":"crosshairs","IBeam":"custom-ibeam","NWPen":"custom-ibeam","No":"custom-no",
       "SizeAll":"cursormove","SizeNS":"cursormove","SizeWE":"cursormove","SizeNWSE":"size-right",
       "SizeNESW":"size-left","UpArrow":"openhand-small","Hand":"openhand-pulse","Person":"talk",
       "Pin":"map-pin"}
roles = [{"id":r["role"], "label":r["label"], "why":r["why"], "default":REC[r["role"]],
          "group":r["group"]} for r in man["roles"]]

out = {"version":1, "name":"WoW Cursors", "roles":roles, "entries":lib}
json.dump(out, open(os.path.join(APP,"assets","library.json"),"w",encoding="utf-8"), indent=1, ensure_ascii=False)
print("entries:", len(lib), "roles:", len(roles))
print("frames:", len(os.listdir(FR)))
print("size:", sum(os.path.getsize(os.path.join(FR,f)) for f in os.listdir(FR)), "bytes")
for e in lib: print(f'  {e["id"]:26} {e["nframes"]:2}f hs={e["hotspot"]} {e["group"]}')