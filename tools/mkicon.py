from pathlib import Path

from PIL import Image

here = Path(__file__).resolve().parent.parent
src = here / "app" / "assets" / "frames" / "gauntlet-0.png"
img = Image.open(src).convert("RGBA")
img = img.resize((256, 256), Image.NEAREST)
img.save(here / "app" / "app-icon.png")
img.save(here / "app" / "app-icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("icono ok", img.size, src)
