
import os
from PIL import Image, ImageDraw, ImageFont
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
PNG  = os.path.join(BASE, "png"); OUT = os.path.join(BASE, "preview")
Z = 8
names = ["Pointer gauntlet off 32x32.png","Pointer gauntlet on 32x32.png",
         "Pointer mail off 32x32.png","Pointer mail on 32x32.png",
         "Pointer openhand off 32x32.png","Pointer openhand on 32x32.png",
         "Pointer arrow off 32x32.png","Pointer arrow on 32x32.png"]
font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 14)
imgs = []
for n in names:
    p = os.path.join(PNG, n)
    im = Image.open(p).convert("RGBA")
    imgs.append((n, im))
W = sum(i.width*Z+16 for _,i in imgs)+16
H = max(i.height for _,i in imgs)*Z+60
c = Image.new("RGB",(W,H),(120,120,124)); d = ImageDraw.Draw(c)
x = 8
for n, im in imgs:
    big = im.resize((im.width*Z, im.height*Z), Image.NEAREST)
    c.paste(big,(x,10),big)
    d.rectangle([x,10,x+im.width*Z-1,10+im.height*Z-1], outline=(255,0,0))
    d.text((x, 10+im.height*Z+4), n.replace("Pointer ","").replace(" 32x32","").replace(".png",""), fill=(255,255,255), font=font)
    d.text((x, 10+im.height*Z+22), f"{im.width}x{im.height}", fill=(230,230,120), font=font)
    x += im.width*Z+16
p = os.path.join(OUT,"probe.png"); c.save(p); print(p, c.size)
for n, im in imgs[:2]:
    a = im.split()[3]
    print("==", n)
    for y in range(im.height):
        print("".join("@" if a.getpixel((x,y))>200 else ("+" if a.getpixel((x,y))>60 else ("." if a.getpixel((x,y))>8 else " ")) for x in range(im.width)))
