
import sys, os
sys.path.insert(0, r"C:\Users\jjmil\Documents\Trainers\wow-cursors\tools")
from curlib import *
for n in ["size","sizeleft","sizeright"]:
    im = art(n); a = im.split()[3].load()
    xs=[];ys=[]
    for y in range(32):
        for x in range(32):
            if a[x,y] > 128: xs.append(x); ys.append(y)
    mx = sum(xs)/len(xs); my = sum(ys)/len(ys)
    cxy = sum((x-mx)*(y-my) for x,y in zip(xs,ys))/len(xs)
    cxx = sum((x-mx)**2 for x in xs)/len(xs)
    cyy = sum((y-my)**2 for y in ys)/len(ys)
    ang = 0.5*math.atan2(2*cxy, cxx-cyy)*180/math.pi
    # corner mass
    corners = {}
    for name,(cx,cy) in {"TL":(6,6),"TR":(25,6),"BL":(6,25),"BR":(25,25)}.items():
        corners[name] = sum(1 for x,y in zip(xs,ys) if abs(x-cx)<=5 and abs(y-cy)<=5)
    print(f"{n:10} ang={ang:7.1f} cxy={cxy:6.2f} corners={corners}")
