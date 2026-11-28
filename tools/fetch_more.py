
import json, os, urllib.request, subprocess
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
PNG = os.path.join(BASE, "png")
info = json.load(open(os.path.join(PNG, "imageinfo.json"), encoding="utf-8"))
UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
ok = fail = skip = 0
for title, d in sorted(info.items()):
    out = os.path.join(PNG, title)
    if os.path.exists(out) and os.path.getsize(out) > 100:
        skip += 1; continue
    req = urllib.request.Request(d["url"], headers={"User-Agent": UA, "Referer": "https://wowpedia.fandom.com/"})
    try:
        with urllib.request.urlopen(req, timeout=25) as r: data = r.read()
        open(out, "wb").write(data); ok += 1
    except Exception:
        subprocess.run(["curl.exe","-s","-o",out,"-A",UA,"-H","Referer: https://wowpedia.fandom.com/",d["url"]], capture_output=True)
        ok += 1 if os.path.getsize(out) > 100 else 0
        fail += 0 if os.path.getsize(out) > 100 else 1
print("downloaded", ok, "skip", skip, "fail", fail)
