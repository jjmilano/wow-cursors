
import sys, os
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
from PIL import ImageFont
names = ["size","sizeleft","sizeright","small-openhand","cursormove","questdone","lock","Map pin",
         "talk","gauntlet cast","openhand","mail","crosshairs","inspect","arrow","unknown2"]
states = ["on","on","on","on","on","on","on","on","on","on","off","on","on","on","on","on"]
Z = 8
tiles = [(n, art(n, s)) for n, s in zip(names, states)]
font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 11)
W = sum(t.width*Z+10 for _, t in tiles)+10
H = 32*Z+44
c = Image.new("RGB",(W,H),(105,105,112)); d = ImageDraw.Draw(c)
x = 5
for label, im in tiles:
    big = im.resize((im.width*Z, im.height*Z), Image.NEAREST)
    c.paste(big,(x,6),big)
    d.rectangle([x,6,x+im.width*Z-1,6+im.height*Z-1], outline=(255,60,60))
    d.line([x+16*Z,6,x+16*Z,6+32*Z], fill=(0,255,120)); d.line([x,6+16*Z,x+32*Z,6+16*Z], fill=(0,255,120))
    d.text((x, 6+32*Z+4), label[:16], fill=(255,255,255), font=font)
    d.text((x, 6+32*Z+18), f"bb={bbox(im)}", fill=(255,240,120), font=font)
    x += im.width*Z+10
p = os.path.join(PV,"dirs.png"); c.save(p); print(p, c.size)
