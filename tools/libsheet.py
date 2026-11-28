
import sys, os, json
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
from PIL import ImageFont, ImageDraw
APP = os.path.join(BASE,"app")
lib = json.load(open(os.path.join(APP,"assets","library.json"), encoding="utf-8"))
E = lib["entries"]; S=3; CELL=32*S; cols=8
rows=(len(E)+cols-1)//cols
W=cols*(CELL+10)+10; H=rows*(CELL+30)+10
sheet=Image.new("RGB",(W,H),(30,30,34)); d=ImageDraw.Draw(sheet)
fnt=ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf",11)
for i,e in enumerate(E):
    col,row=i%cols,i//cols
    x0=10+col*(CELL+10); y0=10+row*(CELL+30)
    d.rectangle([x0,y0,x0+CELL-1,y0+CELL-1], fill=(235,235,238))
    im = Image.open(os.path.join(APP,"assets",e["frames"][0])).convert("RGBA")
    b = im.resize((CELL,CELL), Image.NEAREST); sheet.paste(b,(x0,y0),b)
    hx,hy=e["hotspot"]
    px_,py_=x0+hx*S+S//2, y0+hy*S+S//2
    d.line([px_-4,py_,px_+4,py_],fill=(255,0,0)); d.line([px_,py_-4,px_,py_+4],fill=(255,0,0))
    d.text((x0,y0+CELL+2), e["id"][:22], fill=(235,235,235), font=fnt)
    if e["nframes"]>1: d.text((x0+CELL-16,y0+CELL+2), str(e["nframes"]), fill=(255,200,80), font=fnt)
sheet.save(os.path.join(BASE,"preview","library.png"))
print(sheet.size)
