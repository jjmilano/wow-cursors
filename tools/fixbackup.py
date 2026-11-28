
import re, json, os
BASE = r"C:\Users\jjmil\Documents\Trainers\wow-cursors"
raw = open(os.path.join(BASE,"pack","backup-pre-woow.reg"), "rb").read()
try:
    reg = raw.decode("utf-16")
except UnicodeDecodeError:
    reg = raw.decode("utf-8", "ignore")
data = {}
m0 = re.search('^@="(.*)"', reg, re.M)
if m0:
    data["__default__"] = m0.group(1)
for m in re.finditer('^"([^"]*)"=(.+)$', reg, re.M):
    name, val = m.group(1), m.group(2).strip()
    if val.startswith('"'):
        data[name] = val[1:-1].replace('\\\\', '\\')
    elif val.startswith('dword:'):
        data[name] = int(val[6:], 16)
json.dump(data, open(os.path.join(BASE,"pack","backup-cursors.json"),"w",encoding="utf-8"), indent=1, ensure_ascii=False)
print("default:", data.get("__default__"))
print("Arrow:", data.get("Arrow"))
print("n values:", len(data))
