#!/usr/bin/env python3
"""
gen_ui_textures.py - Generador de texturas 9-slice ORIGINALES inspiradas en Warcraft III
para la UI de WoW Cursors (egui 0.37 / wgpu 30).

Todo el arte es procedural: no se usa, copia ni deriva ningun archivo de Blizzard.
La referencia es solo estilistica (piedra oscura + marco dorado + bisel luz arriba-izquierda).

Salida:
  app/assets/ui/png/<nombre>.png   una textura por archivo, RGBA, 2x (2 px de textura por pt)
  app/assets/ui/png/manifest.json  tamano logico (pt), tamano PNG (px), margenes 9-slice (pt y px)
  preview/ui/design/assets/ui-assets/  atlas, contact sheet, mocks, tint strip y metrics (gitignored)
  atlas.png            atlas empaquetado con 2 px de gutter + dilatacion de borde
  atlas.json           rects del atlas + margenes
  contact_sheet.png    hoja de contacto legible con grillas de 9-slice
  tint_states.png      demostracion de tintado por vertice (estados + focus + disabled)
  mock_1280x800_125pct.png  composicion de prueba a 1280x800 pt @125% (1600x1000 px)
  mock_860x540_125pct.png   composicion en el minimo soportado 860x540 pt @125% (1075x675 px)
  metrics.json         pesos, VRAM y tiempos medidos

Grilla: todo en puntos de UI (pt), multiplos de 2 pt; margenes 9-slice multiplos de 4 pt
(4 pt = 5 px a 125% y 6 px a 150%, siempre entero en px fisicos).
Escala de textura: 2x (S=2). Supersampling interno: 3x sobre el 2x (dibujo a 6x y bajo con LANCZOS).

Uso:  python tools/gen_ui_textures.py
"""
from __future__ import annotations

import json
import math
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

# ---------------------------------------------------------------------------
# Configuracion
# ---------------------------------------------------------------------------
HERE = Path(__file__).resolve().parent
PNG_DIR = HERE / "png"
MANIFEST = HERE / "manifest.json"
ATLAS_PNG = HERE / "atlas.png"
ATLAS_JSON = HERE / "atlas.json"
CONTACT = HERE / "contact_sheet.png"
MOCK = HERE / "mock_1280x800_125pct.png"
METRICS = HERE / "metrics.json"

S = 2      # px de textura por pt de UI (escala de autoria 2x)
SS = 3     # supersampling interno (se dibuja a S*SS = 6 px por pt)
K = S * SS # 6 px de dibujo por pt

FONT_DIR = Path(r"C:\Users\jjmil\Documents\Trainers\wow-cursors\app\assets\fonts")
CINZEL = FONT_DIR / "cinzel-semibold.ttf"
LATO = FONT_DIR / "lato-regular.ttf"
LATO_B = FONT_DIR / "lato-bold.ttf"

# Paleta base (gamma / sRGB, que es como egui-wgpu interpreta las texturas: Rgba8Unorm)
INK        = (0.030, 0.026, 0.022)
STONE_HI   = (0.290, 0.255, 0.205)
STONE_MID  = (0.190, 0.165, 0.132)
STONE_LO   = (0.105, 0.092, 0.078)
STONE_DEEP = (0.060, 0.053, 0.046)
GOLD_HI    = (0.945, 0.815, 0.490)
GOLD_MID   = (0.710, 0.550, 0.250)
GOLD_LO    = (0.430, 0.315, 0.135)
GOLD_DARK  = (0.215, 0.150, 0.060)
BRONZE     = (0.330, 0.255, 0.130)
TEXT_WELL  = (0.185, 0.170, 0.140)


def font(path: Path, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(path), size)


# ---------------------------------------------------------------------------
# Utilidades numericas / de imagen
# ---------------------------------------------------------------------------
def to255(c):
    return tuple(max(0, min(255, int(round(v * 255.0)))) for v in c)


def gblur(mask: np.ndarray, radius_px: float) -> np.ndarray:
    if radius_px <= 0.05:
        return mask
    im = Image.fromarray((np.clip(mask, 0, 1) * 255).astype(np.uint8), "L")
    im = im.filter(ImageFilter.GaussianBlur(float(radius_px)))
    return np.asarray(im, np.float32) / 255.0


def _resize_f(a: np.ndarray, w: int, h: int) -> np.ndarray:
    im = Image.fromarray(a.astype(np.float32), "F").resize((w, h), Image.BICUBIC)
    return np.asarray(im, np.float32)


def fbm(h: int, w: int, seed: int, octaves: int = 6, base: int = 4, gain: float = 0.52) -> np.ndarray:
    """Fractal value noise 0..1 (no tileable)."""
    rng = np.random.default_rng(seed)
    total = np.zeros((h, w), np.float32)
    amp, norm = 1.0, 0.0
    for o in range(octaves):
        g = max(2, base * (2 ** o))
        gw = max(2, int(g * w / max(w, h)))
        gh = max(2, int(g * h / max(w, h)))
        total += amp * _resize_f(rng.random((gh, gw)).astype(np.float32), w, h)
        norm += amp
        amp *= gain
    t = total / norm
    lo, hi = np.percentile(t, 2), np.percentile(t, 98)
    return np.clip((t - lo) / (hi - lo + 1e-6), 0, 1)


def fbm_tileable(h: int, w: int, seed: int, alpha: float = 1.9) -> np.ndarray:
    """Ruido periodico (FFT) 0..1, tilea perfecto en ambos ejes."""
    rng = np.random.default_rng(seed + 991)
    white = rng.normal(0, 1, (h, w)).astype(np.float32)
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.fftfreq(w)[None, :]
    f = np.sqrt(fx * fx + fy * fy)
    f[0, 0] = 1.0
    spec = np.fft.fft2(white) / (f ** alpha)
    spec[0, 0] = 0
    out = np.real(np.fft.ifft2(spec)).astype(np.float32)
    lo, hi = np.percentile(out, 2), np.percentile(out, 98)
    return np.clip((out - lo) / (hi - lo + 1e-6), 0, 1)


def vgrad(h: int, w: int, top, bottom, gamma: float = 1.0) -> np.ndarray:
    t = (np.linspace(0.0, 1.0, h, dtype=np.float32) ** gamma)[:, None] * np.ones((1, w), np.float32)
    return np.asarray(top, np.float32)[None, None, :] * (1 - t[..., None]) +            np.asarray(bottom, np.float32)[None, None, :] * t[..., None]


def hgrad(h: int, w: int, left, right, gamma: float = 1.0) -> np.ndarray:
    t = (np.linspace(0.0, 1.0, w, dtype=np.float32) ** gamma)[None, :] * np.ones((h, 1), np.float32)
    return np.asarray(left, np.float32)[None, None, :] * (1 - t[..., None]) +            np.asarray(right, np.float32)[None, None, :] * t[..., None]


def ramp(t: np.ndarray, stops) -> np.ndarray:
    """Rampa de color: stops = [(pos, rgb), ...] con pos crecientes 0..1."""
    out = np.zeros(t.shape + (3,), np.float32)
    pos = [s[0] for s in stops]
    for ch in range(3):
        vals = [s[1][ch] for s in stops]
        out[..., ch] = np.interp(t, pos, vals).astype(np.float32)
    return out


def bevel(mask: np.ndarray, soft: float = 2.5, lx: float = -1.0, ly: float = -1.0,
          strength: float = 1.0) -> np.ndarray:
    """Iluminacion de relieve a partir de una mascara. Luz por defecto: arriba-izquierda."""
    m = gblur(mask, soft)
    gy, gx = np.gradient(m)
    v = -(gx * lx + gy * ly)
    v = v / (abs(lx) + abs(ly) + 1e-6) * 2.0
    return np.clip(v, -1, 1) * strength


def mirror_corners(a: np.ndarray, corner_px: int) -> np.ndarray:
    """Espeja la esquina superior-izquierda a las otras tres (simetria 9-slice exacta)."""
    out = a.copy()
    c = int(corner_px)
    tl = a[:c, :c]
    out[:c, -c:] = tl[:, ::-1]
    out[-c:, :c] = tl[::-1, :]
    out[-c:, -c:] = tl[::-1, ::-1]
    return out


# ---------------------------------------------------------------------------
# Lienzo
# ---------------------------------------------------------------------------
class Sprite:
    """Lienzo en px finales 2x, con dibujo supersampleado K px/pt y alpha recto."""

    def __init__(self, w_pt: float, h_pt: float):
        self.w = int(round(w_pt * S))
        self.h = int(round(h_pt * S))
        self.W = self.w * SS
        self.H = self.h * SS
        self.rgb = np.zeros((self.H, self.W, 3), np.float32)
        self.a = np.zeros((self.H, self.W), np.float32)

    # -- mascaras ---------------------------------------------------------
    def _canvas(self) -> Image.Image:
        return Image.new("L", (self.W, self.H), 0)

    def m_chamfer(self, box, c: float) -> np.ndarray:
        x0, y0, x1, y1 = [v * K for v in box]
        cc = c * K
        pts = [(x0 + cc, y0), (x1 - cc, y0), (x1, y0 + cc), (x1, y1 - cc),
               (x1 - cc, y1), (x0 + cc, y1), (x0, y1 - cc), (x0, y0 + cc)]
        im = self._canvas()
        ImageDraw.Draw(im).polygon(pts, fill=255)
        return np.asarray(im, np.float32) / 255.0

    def m_round(self, box, r: float) -> np.ndarray:
        x0, y0, x1, y1 = [v * K for v in box]
        im = self._canvas()
        ImageDraw.Draw(im).rounded_rectangle([x0, y0, x1 - 1, y1 - 1], radius=r * K, fill=255)
        return np.asarray(im, np.float32) / 255.0

    def m_poly(self, pts) -> np.ndarray:
        im = self._canvas()
        ImageDraw.Draw(im).polygon([(x * K, y * K) for x, y in pts], fill=255)
        return np.asarray(im, np.float32) / 255.0

    def m_line(self, pts, width_pt: float, close: bool = False) -> np.ndarray:
        im = self._canvas()
        d = ImageDraw.Draw(im)
        p = [(x * K, y * K) for x, y in pts]
        if close:
            p = p + [p[0]]
        d.line(p, fill=255, width=max(1, int(round(width_pt * K))), joint="curve")
        return np.asarray(im, np.float32) / 255.0

    def m_ellipse(self, cx, cy, rx, ry) -> np.ndarray:
        im = self._canvas()
        ImageDraw.Draw(im).ellipse([(cx - rx) * K, (cy - ry) * K, (cx + rx) * K, (cy + ry) * K], fill=255)
        return np.asarray(im, np.float32) / 255.0

    def m_ring(self, box, inset: float, r: float = 0.0) -> np.ndarray:
        outer = self.m_round(box, r) if r > 0 else self.m_chamfer(box, 0)
        x0, y0, x1, y1 = box
        inner_box = (x0 + inset, y0 + inset, x1 - inset, y1 - inset)
        inner = self.m_round(inner_box, max(0.0, r - inset)) if r > 0 else self.m_chamfer(inner_box, 0)
        return np.clip(outer - inner, 0, 1)

    # -- pintado ----------------------------------------------------------
    def paint(self, mask: np.ndarray, color, alpha: float = 1.0) -> None:
        m = np.clip(mask * alpha, 0, 1).astype(np.float32)
        c = np.asarray(color, np.float32)
        if c.ndim == 1:
            c = np.broadcast_to(c[None, None, :], (self.H, self.W, 3))
        elif c.shape != (self.H, self.W, 3):
            c = np.broadcast_to(c, (self.H, self.W, 3))
        out_a = m + self.a * (1.0 - m)
        safe = np.where(out_a > 1e-6, out_a, 1.0)[..., None]
        self.rgb = np.clip((c * m[..., None] + self.rgb * self.a[..., None] * (1.0 - m[..., None])) / safe, 0, 1)
        self.a = np.clip(out_a, 0, 1)

    def paint_masked(self, mask: np.ndarray, rgb: np.ndarray, alpha: float = 1.0) -> None:
        self.paint(mask, rgb, alpha)

    # -- salida -----------------------------------------------------------
    def pil(self) -> Image.Image:
        a8 = (np.clip(self.a, 0, 1) * 255.0 + 0.5).astype(np.uint8)
        rgb8 = (np.clip(self.rgb, 0, 1) * 255.0 + 0.5).astype(np.uint8)
        img = Image.fromarray(np.dstack([rgb8, a8]), "RGBA")
        if SS != 1:
            img = img.resize((self.w, self.h), Image.LANCZOS)
        return img


# ---------------------------------------------------------------------------
# Specs: (ancho_pt, alto_pt, slice (l, t, r, b) en pt)
# Los margenes son multiplos de 4 pt para caer en px fisicos enteros a 100/125/150%.
# ---------------------------------------------------------------------------
SPECS = {
    "panel_stone":      (48, 48, (16, 16, 16, 16)),
    "frame_gold":       (64, 64, (24, 24, 24, 24)),
    "button_normal":    (64, 32, (12, 12, 12, 12)),
    "button_hover":     (64, 32, (12, 12, 12, 12)),
    "button_pressed":   (64, 32, (12, 12, 12, 12)),
    "button_disabled":  (64, 32, (12, 12, 12, 12)),
    "field_inset":      (64, 32, (12, 12, 12, 12)),
    "tab_active":       (96, 32, (16, 8, 16, 8)),
    "tab_inactive":     (96, 32, (16, 8, 16, 8)),
    "row_selected":     (48, 32, (8, 8, 8, 8)),
    "row_hover":        (48, 32, (8, 8, 8, 8)),
    "title_plate":      (240, 40, (24, 12, 24, 12)),
    "divider_ornate":   (128, 12, (24, 4, 24, 4)),
    "scrollbar_track":  (10, 32, (0, 12, 0, 12)),
    "scrollbar_thumb":  (10, 40, (0, 8, 0, 8)),
    "stone_tile":       (64, 64, (0, 0, 0, 0)),
}


# # ---------------------------------------------------------------------------
# Helpers de material
# ---------------------------------------------------------------------------
def center_weight(sp: "Sprite", slice_pt, feather_pt: float = 4.0) -> np.ndarray:
    """1 en bordes/esquinas fijos del 9-slice, 0 en el centro que se estira.
    Todo el grano/craquelado se multiplica por esto: el centro queda liso y
    estirarlo no produce smear."""
    l, t, r, b = slice_pt
    m = np.ones((sp.H, sp.W), np.float32)
    x0, y0 = int(l * K), int(t * K)
    x1, y1 = sp.W - int(r * K), sp.H - int(b * K)
    if x1 > x0 and y1 > y0:
        m[y0:y1, x0:x1] = 0.0
    return np.clip(gblur(m, feather_pt * K), 0, 1)


def _shift(a: np.ndarray, dx_px: float, dy_px: float) -> np.ndarray:
    return np.roll(a, (int(round(dy_px)), int(round(dx_px))), axis=(0, 1))


def edge_lines(body: np.ndarray, w_px: float):
    """Devuelve (luz_topleft, sombra_bottomright): lineas de 1 px fisico en el
    filo del body, para el bisel duro de 1 px tipico de WC3."""
    tl = np.clip(body - _shift(body, w_px, w_px), 0, 1)
    br = np.clip(body - _shift(body, -w_px, -w_px), 0, 1)
    return tl, br


def pitting(sp: "Sprite", seed: int, density: float = 0.16, size_px: float = 0.9) -> np.ndarray:
    """Poros/picado de piedra: motas irregulares, no ruido uniforme."""
    n = fbm(sp.H, sp.W, seed, octaves=2, base=90)
    m = (n > (1.0 - density)).astype(np.float32)
    return gblur(m, size_px * K * 0.6)


def vignette(sp: "Sprite", inner: float = 0.55, power: float = 1.6) -> np.ndarray:
    y, x = np.mgrid[0:sp.H, 0:sp.W].astype(np.float32)
    cx, cy = (sp.W - 1) / 2.0, (sp.H - 1) / 2.0
    d = np.sqrt(((x - cx) / cx) ** 2 + ((y - cy) / cy) ** 2) / np.sqrt(2.0)
    return np.clip((d / inner) ** power, 0, 1)


def stone_tex(sp: "Sprite", seed: int, top, bottom, edge_w: np.ndarray,
              noise_amt: float = 0.30, fine_amt: float = 0.30, gamma: float = 0.95,
              pit: float = 0.0) -> np.ndarray:
    """Piedra: gradiente + manchas suaves + grano fino, todo enmascarado al borde."""
    base = vgrad(sp.H, sp.W, top, bottom, gamma=gamma)
    n1 = fbm(sp.H, sp.W, seed, octaves=3, base=4)          # manchas grandes
    n2 = fbm(sp.H, sp.W, seed + 7, octaves=3, base=13)     # manchas medias
    g = fbm(sp.H, sp.W, seed + 13, octaves=2, base=72)     # grano duro
    f = (1.0
         + noise_amt * (n1 - 0.5) * 2.0 * edge_w
         + 0.55 * noise_amt * (n2 - 0.5) * 2.0 * edge_w
         + fine_amt * (g - 0.5) * 2.0 * edge_w)
    tex = np.clip(base * f[..., None], 0, 1)
    if pit > 0:
        tex = np.clip(tex * (1.0 - pit * pitting(sp, seed + 29, 0.13) * edge_w)[..., None], 0, 1)
    return tex


def gold_tex(sp: "Sprite", mask: np.ndarray, seed: int, bright: float = 1.0,
             shade_amt: float = 1.30, hue: float = 0.0) -> np.ndarray:
    """Oro envejecido: bisel del propio mask + grano + rampa metalica."""
    shade = bevel(mask, soft=1.6, strength=1.0)
    n = fbm(sp.H, sp.W, seed, octaves=4, base=22)
    t = np.clip(0.54 + 0.60 * shade * shade_amt + 0.20 * (n - 0.5) * 2.0, 0, 1) * bright
    t = np.clip(t, 0, 1)
    top = (1.0, 0.95, 0.78) if hue >= 0 else (1.0, 0.90, 0.60)
    return ramp(t, [(0.00, GOLD_DARK), (0.30, GOLD_LO), (0.58, GOLD_MID),
                    (0.82, GOLD_HI), (1.00, top)])


def inner_ring(sp: "Sprite", box, inset_a: float, inset_b: float, r: float, chamfer: float = 0.0) -> np.ndarray:
    x0, y0, x1, y1 = box
    a = (x0 + inset_a, y0 + inset_a, x1 - inset_a, y1 - inset_a)
    b = (x0 + inset_b, y0 + inset_b, x1 - inset_b, y1 - inset_b)
    ma = sp.m_round(a, max(0.0, r - inset_a)) if r > 0 else sp.m_chamfer(a, chamfer)
    mb = sp.m_round(b, max(0.0, r - inset_b)) if r > 0 else sp.m_chamfer(b, chamfer)
    return np.clip(ma - mb, 0, 1)


# ---------------------------------------------------------------------------
# Panel de piedra
# ---------------------------------------------------------------------------
def make_panel_stone() -> Image.Image:
    w, h, sl = SPECS["panel_stone"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    edge = center_weight(sp, sl, 5.0)
    body = sp.m_chamfer(box, 3.0)

    # piedra calida, un pelo mas clara que SURFACE para poder tintar a la baja
    top = (0.170, 0.148, 0.119)
    bot = (0.086, 0.077, 0.066)
    tex = stone_tex(sp, 11, top, bot, edge, noise_amt=0.26, fine_amt=0.30, pit=0.30)

    # bisel ancho (gradiente) + bisel duro de 1 px
    sh = bevel(body, soft=5.0, strength=1.0)
    tex = np.clip(tex * (1.0 + 0.80 * sh)[..., None], 0, 1)
    vin = vignette(sp, 0.92, 1.5)
    tex = np.clip(tex * (1.0 - 0.30 * vin * edge)[..., None], 0, 1)
    sp.paint(body, tex)

    # sombra interior: el borde se hunde unos pt antes de la piedra
    ring = np.clip(gblur(inner_ring(sp, box, 0.0, 4.5, 0.0, 3.0), 2.2 * K), 0, 1)
    sp.paint(ring, INK, 0.34)

    # filo: linea oscura exterior + luz arriba-izquierda
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 0.0, 3.0), INK, 0.80)
    tl, br = edge_lines(body, 1.0 * K)
    sp.paint(tl, (0.72, 0.62, 0.46), 0.38)
    sp.paint(br, INK, 0.30)
    # segunda linea interior dorada apagada (canto biselado)
    seam = inner_ring(sp, box, 2.4, 3.1, 0.0, 2.9)
    sp.paint(seam, (0.55, 0.46, 0.30), 0.22)

    # desgaste de esquinas: picaduras y una raya corta, solo en la esquina fija
    for (cx, cy, sx, sy) in [(0, 0, 1, 1), (w, 0, -1, 1), (0, h, 1, -1), (w, h, -1, -1)]:
        pts = []
        for i in range(7):
            t = i / 6.0
            pts.append((cx + sx * (2.6 + 11.0 * t + 0.9 * math.sin(t * 6.1 + cx)),
                        cy + sy * (2.2 + 1.6 * t)))
        wm = sp.m_line(pts, 0.5) * center_weight(sp, sl, 2.0)
        sp.paint(wm, (0.52, 0.45, 0.33), 0.20)
        sp.paint(np.clip(_shift(wm, 0, 1.0 * K) - wm, 0, 1), INK, 0.28)
        # muesca triangular en la esquina
        notch = sp.m_poly([(cx + sx * 1.0, cy + sy * 1.0), (cx + sx * 4.0, cy + sy * 1.4),
                           (cx + sx * 1.4, cy + sy * 4.0)])
        sp.paint(notch, INK, 0.45)
        sp.paint(np.clip(_shift(notch, sx * -1.2 * K, sy * -1.2 * K) - notch, 0, 1), (0.66, 0.57, 0.42), 0.30)
    return sp.pil()


# ---------------------------------------------------------------------------
# Marco dorado ornamentado
# ---------------------------------------------------------------------------
def _ornament_corner_mask(sp: "Sprite") -> np.ndarray:
    """Ornamento de esquina (solo cuadrante superior-izquierdo, 24x24 pt)."""
    m = np.zeros((sp.H, sp.W), np.float32)

    def add(mask):
        nonlocal m
        m = np.clip(m + mask, 0, 1)

    # cartela diagonal gruesa en la esquina achaflanada
    add(sp.m_poly([(0.0, 6.6), (6.6, 0.0), (11.2, 0.0), (11.2, 2.8),
                   (2.8, 11.2), (0.0, 11.2)]))
    # rolets simetricos sobre la diagonal
    for (cx, cy, a0, a1) in [(12.4, 3.2, 95, 355), (3.2, 12.4, 5, 265)]:
        pts = []
        for i in range(28):
            a = math.radians(a0 + (a1 - a0) * i / 27.0)
            r = 3.3 - 1.6 * (i / 27.0)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
        add(sp.m_line(pts, 1.10))
    # filigrana hacia adentro, siguiendo la diagonal
    add(sp.m_line([(11.4, 2.6), (14.2, 4.4), (17.6, 5.2)], 1.20))
    add(sp.m_line([(14.2, 4.4), (15.4, 7.0), (14.6, 9.2)], 0.95))
    add(sp.m_line([(15.4, 7.0), (17.8, 7.8)], 0.80))
    # rombo central de la esquina
    add(sp.m_poly([(11.9, 10.4), (13.7, 12.2), (15.5, 10.4), (13.7, 8.6)]))
    # remache
    add(sp.m_ellipse(4.8, 4.8, 1.45, 1.45))
    add(sp.m_ellipse(13.7, 10.4, 0.6, 0.6))
    # puntas que mueren antes del borde estirable (x<22 / y<22)
    add(sp.m_line([(11.2, 0.0), (11.2, 2.4)], 2.2))
    add(sp.m_line([(0.0, 11.2), (2.4, 11.2)], 2.2))
    corner = int(24 * K)
    keep = np.zeros_like(m)
    keep[:corner, :corner] = 1.0
    return m * keep


def make_frame_gold() -> Image.Image:
    w, h, sl = SPECS["frame_gold"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)

    outer = sp.m_chamfer(box, 7.0)
    band = np.clip(outer - sp.m_chamfer((2.4, 2.4, w - 2.4, h - 2.4), 5.8), 0, 1)
    line2 = inner_ring(sp, box, 5.0, 6.0, 0.0, 5.2)
    orn = mirror_corners(_ornament_corner_mask(sp), int(24 * K))
    gold = np.clip(band + line2 + orn, 0, 1)
    gold = gblur(gold, 0.5)

    # sombra proyectada hacia adentro (abajo-derecha)
    shad = np.clip(_shift(gold, 1.0 * K, 1.0 * K) - gold, 0, 1)
    sp.paint(gblur(shad, 0.8), INK, 0.60)

    gold_rgb = gold_tex(sp, gold, 21, bright=1.04)
    sp.paint(gold, gold_rgb)

    # linea interior oscura (separa el dorado del panel)
    sp.paint(inner_ring(sp, box, 2.3, 3.2, 0.0, 5.9), INK, 0.55)
    # brillo seco sobre el filo exterior superior-izquierdo
    tl, _ = edge_lines(outer, 0.8 * K)
    sp.paint(tl * gold, (1.0, 0.96, 0.82), 0.60)
    # puntos de luz en los remaches
    for (cx, cy) in [(4.8, 4.8), (w - 4.8, 4.8), (4.8, h - 4.8), (w - 4.8, h - 4.8)]:
        sp.paint(sp.m_ellipse(cx - 0.35, cy - 0.35, 0.55, 0.55), (1.0, 0.97, 0.88), 0.75)
    return sp.pil()


# ---------------------------------------------------------------------------
# Botones
# ---------------------------------------------------------------------------
BUTTON_CFG = {
    "normal":   dict(fill=1.14, rim=1.00, hi=0.85, sh=0.90, desat=0.00, inv=False, glow=0.00),
    "hover":    dict(fill=1.34, rim=1.22, hi=1.15, sh=0.85, desat=0.00, inv=False, glow=0.32),
    "pressed":  dict(fill=0.82, rim=0.86, hi=-0.70, sh=1.20, desat=0.00, inv=True, glow=0.00),
    "disabled": dict(fill=0.70, rim=0.42, hi=0.10, sh=0.45, desat=0.90, inv=False, glow=0.00),
}


def make_button(state: str = "normal") -> Image.Image:
    w, h, sl = SPECS["button_normal"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    edge = center_weight(sp, sl, 3.0)
    body = sp.m_chamfer(box, 3.0)
    cfg = BUTTON_CFG[state]

    top = tuple(min(1.0, v * cfg["fill"] * 1.05) for v in STONE_MID)
    bot = tuple(v * cfg["fill"] * 0.95 for v in STONE_LO)
    tex = stone_tex(sp, 41 + list(BUTTON_CFG).index(state), top, bot, edge,
                    noise_amt=0.30, fine_amt=0.34, pit=0.18)

    sh = bevel(body, soft=2.8, strength=1.0)
    tex = np.clip(tex * (1.0 + cfg["sh"] * sh)[..., None], 0, 1)
    if cfg["glow"] > 0:
        glow = np.clip(gblur(inner_ring(sp, box, 1.0, 7.0, 3.0), 2.4 * K), 0, 1)
        glow = glow * np.clip(np.roll(sh, int(1.4 * K), 0) * 4.0, 0, 1)
        tex = np.clip(tex + glow[..., None] * np.array([0.30, 0.22, 0.09], np.float32), 0, 1)
    if cfg["desat"] > 0:
        g = tex.mean(axis=2, keepdims=True)
        tex = tex * (1 - cfg["desat"]) + np.repeat(g, 3, axis=2) * cfg["desat"]
    sp.paint(body, tex)

    # borde exterior oscuro
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 0.0, 3.0), INK, 0.82)
    # marco dorado de 1.4 pt
    rim = inner_ring(sp, box, 1.0, 2.4, 0.0, 2.9)
    sp.paint(rim, gold_tex(sp, rim, 51 + list(BUTTON_CFG).index(state), bright=cfg["rim"]))
    # linea interior oscura
    sp.paint(inner_ring(sp, box, 2.4, 3.2, 0.0, 2.8), INK, 0.50)
    # filo interior: luz arriba-izquierda (o sombra si esta hundido)
    tl, br = edge_lines(np.clip(body - inner_ring(sp, box, 0.0, 1.4, 0.0, 3.0), 0, 1), 1.0 * K)
    if not cfg["inv"]:
        sp.paint(tl, (0.80, 0.72, 0.55), 0.40)
        sp.paint(br, INK, 0.26)
    else:
        sp.paint(tl, INK, 0.55)
        sp.paint(br, (0.66, 0.58, 0.44), 0.22)
    return sp.pil()


def make_button_primary(hover: bool = False) -> Image.Image:
    """CTA dorado: placa de oro con bisel fuerte y texto oscuro encima."""
    w, h, sl = SPECS["button_normal"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    body = sp.m_chamfer(box, 3.0)
    bright = 1.10 if hover else 0.92

    shade = bevel(body, soft=2.6, strength=1.0)
    n = fbm(sp.H, sp.W, 141, octaves=3, base=18)
    t = np.clip(0.56 + 0.52 * shade * 1.25 + 0.16 * (n - 0.5) * 2.0, 0, 1) * bright
    t = np.clip(t, 0, 1)
    gold = ramp(t, [(0.00, GOLD_LO), (0.26, (0.60, 0.45, 0.19)), (0.55, GOLD_MID),
                    (0.80, GOLD_HI), (1.00, (1.0, 0.94, 0.74))])
    sp.paint(body, gold)
    # bisel interior: sombra arriba, luz abajo (placa pulida)
    tl, br = edge_lines(body, 1.0 * K)
    sp.paint(tl, (1.0, 0.94, 0.75), 0.55)
    sp.paint(br, (0.28, 0.20, 0.08), 0.55)
    # borde exterior oscuro + linea interior clara
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 0.0, 3.0), (0.32, 0.23, 0.09), 0.85)
    sp.paint(inner_ring(sp, box, 1.2, 2.0, 0.0, 2.9), (1.0, 0.92, 0.70), 0.55)
    sp.paint(inner_ring(sp, box, 2.0, 2.5, 0.0, 2.8), (0.36, 0.27, 0.10), 0.45)
    return sp.pil()


# ---------------------------------------------------------------------------
# Campo inset (search)
# ---------------------------------------------------------------------------
def make_field_inset() -> Image.Image:
    w, h, sl = SPECS["field_inset"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    edge = center_weight(sp, sl, 3.0)
    body = sp.m_round(box, 3.0)

    base = vgrad(sp.H, sp.W, (0.030, 0.027, 0.023), (0.062, 0.056, 0.047), gamma=1.05)
    n = fbm(sp.H, sp.W, 61, 3, 6)
    nf = fbm(sp.H, sp.W, 62, 2, 60)
    base = np.clip(base * (1 + 0.30 * (n - 0.5) * edge * 2 + 0.18 * (nf - 0.5) * edge * 2)[..., None], 0, 1)
    sh = bevel(body, soft=3.4, strength=1.0)
    base = np.clip(base * (1.0 - 0.95 * sh)[..., None], 0, 1)
    sp.paint(body, base)

    # pozo: sombra interior marcada arriba-izquierda, reflejo abajo-derecha
    ring = np.clip(gblur(inner_ring(sp, box, 1.0, 7.0, 3.0), 2.2 * K), 0, 1)
    sp.paint(ring * np.clip(np.roll(sh, int(1.8 * K), 0) * -3.0, 0, 1), INK, 0.60)
    sp.paint(ring * np.clip(np.roll(sh, int(-1.8 * K), 0) * 3.0, 0, 1), (0.50, 0.42, 0.30), 0.16)

    # rin de bronce (1.4 pt) + lineas exteriores
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 3.0), INK, 0.90)
    rim = inner_ring(sp, box, 1.0, 2.2, 3.0)
    sp.paint(rim, gold_tex(sp, rim, 63, bright=0.60, shade_amt=0.9))
    sp.paint(inner_ring(sp, box, 2.2, 2.9, 2.9), INK, 0.55)
    tl, br = edge_lines(body, 1.0 * K)
    sp.paint(tl, INK, 0.35)
    sp.paint(br, (0.42, 0.35, 0.24), 0.22)
    return sp.pil()


# ---------------------------------------------------------------------------
# Tabs
# ---------------------------------------------------------------------------
def _tab_poly(sp: "Sprite", w: float, h: float, cut: float) -> np.ndarray:
    return sp.m_poly([(cut, 0), (w - cut, 0), (w, cut), (w, h), (0, h), (0, cut)])


def make_tab(state: str = "active") -> Image.Image:
    w, h, sl = SPECS["tab_active"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    edge = center_weight(sp, sl, 3.0)
    body = _tab_poly(sp, w, h, 4.0)
    on = state == "active"

    top = tuple(v * (1.22 if on else 0.70) for v in STONE_MID)
    bot = tuple(v * (1.02 if on else 0.58) for v in STONE_LO)
    tex = stone_tex(sp, 71 if on else 74, top, bot, edge, noise_amt=0.28, fine_amt=0.32, pit=0.16)
    sh = bevel(body, soft=2.6, strength=1.0)
    tex = np.clip(tex * (1.0 + (0.95 if on else 0.80) * sh)[..., None], 0, 1)
    sp.paint(body, tex)

    # contorno exterior oscuro
    sp.paint(np.clip(body - _tab_poly(sp, w - 1.0, h - 1.0, 3.6) * 0 , 0, 1), INK, 0.0)
    outer_line = np.clip(body - sp.m_poly([(3.6, 1.0), (w - 3.6, 1.0), (w - 1.0, 3.6), (w - 1.0, h), (1.0, h), (1.0, 3.6)]), 0, 1)
    sp.paint(gblur(outer_line, 0.4), INK, 0.80)
    # marco dorado en los tres lados visibles (el inferior se funde con el panel)
    rim = np.clip(sp.m_poly([(3.0, 0.9), (w - 3.0, 0.9), (w - 0.9, 3.0), (w - 0.9, h - 1.0), (0.9, h - 1.0), (0.9, 3.0)])
                - sp.m_poly([(4.3, 2.3), (w - 4.3, 2.3), (w - 2.3, 4.3), (w - 2.3, h), (2.3, h), (2.3, 4.3)]), 0, 1)
    sp.paint(rim, gold_tex(sp, rim, 72 if on else 75, bright=1.15 if on else 0.48))
    if on:
        # filo inferior dorado: la tab se apoya sobre el panel de abajo
        sp.paint(sp.m_poly([(1.0, h - 1.4), (w - 1.0, h - 1.4), (w - 1.0, h - 0.3), (1.0, h - 0.3)]), GOLD_MID, 0.60)
        # studs verticales cerca de las puntas (dentro de las esquinas fijas)
        for x in (6.2, w - 7.4):
            stud = sp.m_round((x, 4.4, x + 1.2, 11.6), 0.55)
            sp.paint(stud, gold_tex(sp, stud, 73, bright=0.95))
    else:
        sp.paint(np.clip(sp.m_poly([(0, h - 1.2), (w, h - 1.2), (w, h), (0, h)]) - sp.m_poly([(0, h - 0.3), (w, h - 0.3), (w, h), (0, h)]), 0, 1), INK, 0.55)
    return sp.pil()


# ---------------------------------------------------------------------------
# Filas (seleccionada / hover)
# ---------------------------------------------------------------------------
def make_row(state: str = "selected") -> Image.Image:
    w, h, sl = SPECS["row_selected"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    body = sp.m_round(box, 3.0)

    if state == "selected":
        col = hgrad(sp.H, sp.W, (0.300, 0.240, 0.128), (0.160, 0.126, 0.068), gamma=1.5)
        sp.paint(body, col, alpha=0.94)
        # barra dorada a la izquierda (2.6 pt) con glow
        bar = sp.m_round((0.6, 1.0, 3.2, h - 1.0), 1.0)
        glow = np.clip(gblur(bar, 1.6 * K) * 3.0, 0, 1)
        sp.paint(glow * body, GOLD_MID, 0.34)
        sp.paint(bar, ramp(np.clip(bevel(bar, soft=0.9, strength=1.0) * 2.0 + 0.5, 0, 1),
                           [(0.0, GOLD_DARK), (0.45, GOLD_MID), (0.75, GOLD_HI), (1.0, (1.0, 0.94, 0.72))]))
        sp.paint(np.clip(_shift(bar, 1.2 * K, 0) - bar, 0, 1), INK, 0.35)
        sp.paint(inner_ring(sp, box, 0.0, 1.0, 3.0), (0.78, 0.62, 0.32), 0.40)
    else:
        col = hgrad(sp.H, sp.W, (0.210, 0.190, 0.158), (0.140, 0.126, 0.106), gamma=1.2)
        sp.paint(body, col, alpha=0.90)
        sp.paint(inner_ring(sp, box, 0.0, 1.0, 3.0), (0.58, 0.53, 0.45), 0.26)
    # filo superior claro
    sp.paint(inner_ring(sp, box, 0.0, 0.9, 3.0) * 0.6, (0.80, 0.72, 0.58), 0.18)
    return sp.pil()


# ---------------------------------------------------------------------------
# Placa de titulo
# ---------------------------------------------------------------------------
def make_title_plate() -> Image.Image:
    w, h, sl = SPECS["title_plate"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    edge = center_weight(sp, sl, 4.0)
    body = sp.m_chamfer(box, 4.0)

    tex = stone_tex(sp, 81, (0.130, 0.113, 0.092), (0.048, 0.042, 0.035), edge,
                    noise_amt=0.30, fine_amt=0.34, pit=0.22)
    sh = bevel(body, soft=3.0, strength=1.0)
    tex = np.clip(tex * (1.0 + 0.90 * sh)[..., None], 0, 1)
    sp.paint(body, tex)
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 0.0, 4.0), INK, 0.85)

    # doble linea dorada horizontal continua (stretch-safe)
    for y0, y1 in ((2.1, 2.9), (4.3, 5.0)):
        line = sp.m_poly([(0, y0), (w, y0), (w, y1), (0, y1)])
        line2 = sp.m_poly([(0, h - y1), (w, h - y1), (w, h - y0), (0, h - y0)])
        m = np.clip(line + line2, 0, 1)
        sp.paint(m, gold_tex(sp, m, 82, bright=0.98))
    # remates de punta (dentro de las esquinas fijas de 24 pt)
    def cap(x0: float) -> np.ndarray:
        m = np.zeros_like(edge)
        m += sp.m_poly([(x0, 6.5), (x0 + 4.0, 6.5), (x0 + 8.6, h / 2), (x0 + 4.0, h - 6.5), (x0, h - 6.5)])
        m += sp.m_ellipse(x0 + 5.6, h / 2, 1.6, 1.6)
        m += sp.m_line([(x0 + 1.4, 8.2), (x0 + 11.0, 8.2)], 0.9)
        m += sp.m_line([(x0 + 1.4, h - 8.2), (x0 + 11.0, h - 8.2)], 0.9)
        return m

    caps = np.clip(cap(3.4) + cap(w - 15.4), 0, 1)
    sp.paint(gblur(caps, 0.45), gold_tex(sp, gblur(caps, 0.45), 83, bright=1.02))
    sp.paint(np.clip(_shift(caps, 0, 1.0 * K) - caps, 0, 1), INK, 0.50)
    return sp.pil()


# ---------------------------------------------------------------------------
# Divisor ornamentado
# ---------------------------------------------------------------------------
def make_divider() -> Image.Image:
    w, h, sl = SPECS["divider_ornate"]
    sp = Sprite(w, h)
    y = h / 2.0
    line = sp.m_poly([(0, y - 0.5), (w, y - 0.5), (w, y + 0.5), (0, y + 0.5)])
    sp.paint(line, gold_tex(sp, line, 91, bright=0.92))
    sp.paint(np.clip(_shift(line, 0, 0.9 * K) - line, 0, 1), INK, 0.60)

    def cap(x: float, s: float) -> np.ndarray:
        m = np.zeros((sp.H, sp.W), np.float32)
        m += sp.m_poly([(x, y), (x + s * 3.6, y - 2.5), (x + s * 6.6, y), (x + s * 3.6, y + 2.5)])
        m += sp.m_ellipse(x + s * 9.4, y, 0.9, 0.9)
        m += sp.m_line([(x + s * 10.8, y - 1.7), (x + s * 13.8, y - 1.7)], 0.75)
        m += sp.m_line([(x + s * 10.8, y + 1.7), (x + s * 13.8, y + 1.7)], 0.75)
        return m

    ends = np.clip(cap(2.4, 1.0) + cap(w - 2.4, -1.0), 0, 1)
    sp.paint(ends, gold_tex(sp, ends, 92, bright=1.0))
    sp.paint(np.clip(_shift(ends, 0, 0.9 * K) - ends, 0, 1), INK, 0.40)
    return sp.pil()


# ---------------------------------------------------------------------------
# Scrollbar
# ---------------------------------------------------------------------------
def make_scrollbar_track() -> Image.Image:
    w, h, sl = SPECS["scrollbar_track"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    body = sp.m_round(box, 3.0)
    base = hgrad(sp.H, sp.W, (0.040, 0.036, 0.031), (0.078, 0.070, 0.059))
    sp.paint(body, base)
    sh = bevel(body, soft=2.6, strength=1.0)
    sp.paint(body, np.clip(base * (1.0 - 0.95 * sh)[..., None], 0, 1))
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 3.0), INK, 0.90)
    rim = inner_ring(sp, box, 1.0, 1.9, 2.8)
    sp.paint(rim, gold_tex(sp, rim, 101, bright=0.38), 0.95)
    return sp.pil()


def make_scrollbar_thumb() -> Image.Image:
    w, h, sl = SPECS["scrollbar_thumb"]
    sp = Sprite(w, h)
    box = (0, 0, w, h)
    body = sp.m_round(box, 3.0)
    tex = vgrad(sp.H, sp.W, (0.290, 0.232, 0.148), (0.150, 0.120, 0.078))
    sh = bevel(body, soft=2.2, strength=1.0)
    tex = np.clip(tex * (1.0 + 1.05 * sh)[..., None], 0, 1)
    n = fbm(sp.H, sp.W, 111, 3, 18)
    tex = np.clip(tex * (1 + 0.12 * (n - 0.5) * 2)[..., None], 0, 1)
    sp.paint(body, tex)
    sp.paint(inner_ring(sp, box, 0.0, 1.0, 3.0), INK, 0.85)
    rim = inner_ring(sp, box, 1.0, 2.0, 2.8)
    sp.paint(rim, gold_tex(sp, rim, 112, bright=1.0))
    # muescas de agarre solo en las tapas (no se estiran)
    grooves = np.zeros((sp.H, sp.W), np.float32)
    for yy in (4.0, 6.2, 8.4):
        grooves += sp.m_round((2.8, yy, w - 2.8, yy + 0.65), 0.3)
        grooves += sp.m_round((2.8, h - yy - 0.65, w - 2.8, h - yy), 0.3)
    sp.paint(grooves, INK, 0.45)
    sp.paint(np.clip(_shift(grooves, 0, -0.8 * K) - grooves, 0, 1), (0.66, 0.54, 0.35), 0.35)
    return sp.pil()


# ---------------------------------------------------------------------------
# Baldosa de piedra tileable
# ---------------------------------------------------------------------------
def make_stone_tile() -> Image.Image:
    w, h, _ = SPECS["stone_tile"]
    sp = Sprite(w, h)
    n1 = fbm_tileable(sp.H, sp.W, 121, alpha=2.6)
    n2 = fbm_tileable(sp.H, sp.W, 122, alpha=1.4)
    n3 = fbm_tileable(sp.H, sp.W, 123, alpha=0.5)
    t = np.clip(0.42 + 0.38 * n1 + 0.20 * n2 + 0.16 * n3, 0, 1)
    col = ramp(t, [(0.0, (0.072, 0.064, 0.054)), (0.35, (0.120, 0.106, 0.088)),
                   (0.65, (0.170, 0.150, 0.124)), (0.85, (0.212, 0.188, 0.156)),
                   (1.0, (0.250, 0.222, 0.184))])
    n4 = fbm_tileable(sp.H, sp.W, 124, alpha=0.18)
    col = np.clip(col * (1 + 0.16 * (n4 - 0.5) * 2)[..., None], 0, 1)
    sp.paint(np.ones((sp.H, sp.W), np.float32), col)
    return sp.pil()


# ---------------------------------------------------------------------------
# Registro de generadores
# ---------------------------------------------------------------------------
SPECS.update({
    "button_primary": (64, 32, (12, 12, 12, 12)),
    "button_primary_hover": (64, 32, (12, 12, 12, 12)),
})

GENERATORS = {
    "panel_stone": make_panel_stone,
    "frame_gold": make_frame_gold,
    "button_normal": lambda: make_button("normal"),
    "button_hover": lambda: make_button("hover"),
    "button_pressed": lambda: make_button("pressed"),
    "button_disabled": lambda: make_button("disabled"),
    "button_primary": lambda: make_button_primary(False),
    "button_primary_hover": lambda: make_button_primary(True),
    "field_inset": make_field_inset,
    "tab_active": lambda: make_tab("active"),
    "tab_inactive": lambda: make_tab("inactive"),
    "row_selected": lambda: make_row("selected"),
    "row_hover": lambda: make_row("hover"),
    "title_plate": make_title_plate,
    "divider_ornate": make_divider,
    "scrollbar_track": make_scrollbar_track,
    "scrollbar_thumb": make_scrollbar_thumb,
    "stone_tile": make_stone_tile,
}

# ===========================================================================
# 3. Empaquetado: PNGs, atlas con gutter dilatado, manifiesto, contact sheet,
#    mock de la UI y metricas.
# ===========================================================================
# ROOT = checkout de wow-cursors; las texturas van a app/assets (trackeado) y
# los artefactos de preview quedan en preview/ (gitignored).
ROOT = next(p for p in Path(__file__).resolve().parent.parents if (p / "app" / "assets").is_dir())
OUT = ROOT / "preview" / "ui" / "design" / "assets" / "ui-assets"
PNGDIR = ROOT / "app" / "assets" / "ui" / "png"
FONTS = ROOT / "app" / "assets" / "fonts"
ATLAS_W = 1024     # px finales
GUTTER = 4         # px finales de separacion entre sprites (2 pt)


def _font(name: str, size: int):
    try:
        return ImageFont.truetype(str(FONTS / name), size)
    except Exception:
        return ImageFont.truetype("C:/Windows/Fonts/arial.ttf", size)


def save_pngs(imgs: dict) -> None:
    PNGDIR.mkdir(parents=True, exist_ok=True)
    for name, img in imgs.items():
        img.save(PNGDIR / f"{name}.png", optimize=True)


# --------------------------- atlas ----------------------------------------
def pack_atlas(imgs: dict):
    """Shelf packing con gutter + dilatacion de borde (evita bleed con LINEAR)."""
    items = sorted(imgs.items(), key=lambda kv: (-kv[1].size[1], -kv[1].size[0]))
    x = y = GUTTER
    row_h = 0
    pos = {}
    for name, img in items:
        w, h = img.size
        if x + w + GUTTER > ATLAS_W:
            x, y, row_h = GUTTER, y + row_h + GUTTER, 0
        pos[name] = (x, y)
        x += w + GUTTER
        row_h = max(row_h, h)
    H = y + row_h + GUTTER
    atlas = Image.new("RGBA", (ATLAS_W, H), (0, 0, 0, 0))
    for name, (px, py) in pos.items():
        atlas.paste(imgs[name], (px, py))
    # dilatacion: cada pixel vacio toma el valor del vecino no vacio mas cercano
    arr = np.asarray(atlas).astype(np.float32) / 255.0
    mask = arr[..., 3] > 0.0
    for _ in range(GUTTER):
        grow = np.zeros_like(arr)
        gm = np.zeros_like(mask)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)):
            shifted = np.roll(np.roll(arr, dy, 0), dx, 1)
            sm = np.roll(np.roll(mask, dy, 0), dx, 1)
            take = sm & ~gm & ~mask
            grow[take] = shifted[take]
            gm |= take
        arr[gm] = grow[gm]
        mask = mask | gm
    atlas = Image.fromarray((np.clip(arr, 0, 1) * 255).round().astype(np.uint8), "RGBA")
    meta = {}
    for name, img in imgs.items():
        px, py = pos[name]
        w, h = img.size
        l, t, r, b = [int(round(v * S)) for v in SPECS[name][2]]
        meta[name] = {
            "atlas": [px, py, w, h],
            "size_pt": [SPECS[name][0], SPECS[name][1]],
            "size_px": [w, h],
            "slice_pt": list(SPECS[name][2]),
            "slice_px": [l, t, r, b],
            "uv": [round(px / ATLAS_W, 6), round(py / H, 6),
                   round((px + w) / ATLAS_W, 6), round((py + h) / H, 6)],
        }
    return atlas, meta


# --------------------------- 9-slice blit (PIL) ----------------------------
def blit9(dst: Image.Image, tex: Image.Image, rect, slice_px, gain: float = 1.0) -> None:
    """Pinta tex con nine-slice en dst segun rect (px de dst). gain = px_dst/px_src."""
    x, y, w, h = [int(round(v)) for v in rect]
    l, t, r, b = slice_px
    W, H = tex.size
    lw, rw = int(round(l * gain)), int(round(r * gain))
    th, bh = int(round(t * gain)), int(round(b * gain))
    if lw + rw > w:
        k = w / float(lw + rw)
        lw, rw = int(lw * k), w - int(lw * k)
    if th + bh > h:
        k = h / float(th + bh)
        th, bh = int(th * k), h - int(th * k)
    cw, ch = w - lw - rw, h - th - bh
    src_cw, src_ch = W - l - r, H - t - b
    parts = []
    # esquinas
    parts.append((tex.crop((0, 0, l, t)), (x, y), (lw, th)))
    parts.append((tex.crop((W - r, 0, W, t)), (x + w - rw, y), (rw, th)))
    parts.append((tex.crop((0, H - b, l, H)), (x, y + h - bh), (lw, bh)))
    parts.append((tex.crop((W - r, H - b, W, H)), (x + w - rw, y + h - bh), (rw, bh)))
    # bordes
    parts.append((tex.crop((l, 0, W - r, t)), (x + lw, y), (cw, th)))
    parts.append((tex.crop((l, H - b, W - r, H)), (x + lw, y + h - bh), (cw, bh)))
    parts.append((tex.crop((0, t, l, H - b)), (x, y + th), (lw, ch)))
    parts.append((tex.crop((W - r, t, W, H - b)), (x + w - rw, y + th), (rw, ch)))
    # centro
    parts.append((tex.crop((l, t, W - r, H - b)), (x + lw, y + th), (cw, ch)))
    for src, (dx, dy), (dw, dh) in parts:
        if dw <= 0 or dh <= 0:
            continue
        if src.size != (dw, dh):
            src = src.resize((dw, dh), Image.LANCZOS)
        dst.alpha_composite(src, (dx, dy))


def tint(img: Image.Image, rgb) -> Image.Image:
    arr = np.asarray(img).astype(np.float32) / 255.0
    arr[..., :3] = arr[..., :3] * np.array(rgb, np.float32)
    return Image.fromarray((np.clip(arr, 0, 1) * 255).round().astype(np.uint8), "RGBA")


def tint_premulable(img: Image.Image, rgb) -> Image.Image:
    """Tinte como lo haria egui: multiplica RGB por el color del vertice."""
    return tint(img, rgb)


# --------------------------- contact sheet --------------------------------
def _slice_guides(img: Image.Image, slice_px, zoom: int) -> Image.Image:
    out = img.resize((img.width * zoom, img.height * zoom), Image.NEAREST)
    d = ImageDraw.Draw(out)
    l, t, r, b = [v * zoom for v in slice_px]
    W, H = out.size
    for (x0, y0, x1, y1) in [(l, 0, l, H), (W - r, 0, W - r, H), (0, t, W, t), (0, H - b, W, H - b)]:
        d.line([(x0, y0), (x1, y1)], fill=(255, 0, 200, 255), width=1)
    # trama de centro estirable
    for yy in range(int(t), int(H - b), 8):
        d.line([(int(l), yy), (int(W - r), yy)], fill=(255, 0, 200, 40), width=1)
    return out


def make_contact_sheet(imgs: dict) -> Image.Image:
    W = 1760
    pad = 28
    f_title = _font("cinzel-semibold.ttf", 34)
    f_name = _font("lato-bold.ttf", 19)
    f_meta = _font("lato-regular.ttf", 16)
    rows = []
    order = list(SPECS.keys())
    for name in order:
        img = imgs[name]
        sl = [int(round(v * S)) for v in SPECS[name][2]]
        native = _slice_guides(img, sl, 3 if max(img.size) <= 100 else 2)
        gain_w = (img.width * 3.2) / max(1, img.width)
        wide = Image.new("RGBA", (int(img.width * 3.2 / 1.0) * 1, img.height * 2), (0, 0, 0, 0))
        # demo de estirado: 3.2x ancho, 1.0x alto
        dw, dh = int(img.width * 3.2), img.height * 2
        wide = Image.new("RGBA", (dw, dh), (0, 0, 0, 0))
        blit9(wide, img, (0, 0, dw, dh), sl, gain=S)
        tall = Image.new("RGBA", (img.width * 2, int(img.height * 3.0)), (0, 0, 0, 0))
        blit9(tall, img, (0, 0, tall.width, tall.height), sl, gain=S)
        meta = f"{SPECS[name][0]}x{SPECS[name][1]} pt  |  {img.width}x{img.height} px  |  slice {SPECS[name][2]}"
        rows.append((name, meta, native, wide, tall))

    H = pad + 64 + sum(max(r[2].height, 140) + 52 for r in rows) + 200
    sheet = Image.new("RGBA", (W, H), (13, 12, 10, 255))
    d = ImageDraw.Draw(sheet)
    d.text((pad, pad), "WoW Cursors - texturas 9-slice originales (2x)", font=f_title, fill=(224, 184, 87, 255))
    d.text((pad, pad + 44), "Guias magenta = limites de slice. Centro tramado = zona que se estira (queda lisa a proposito).",
           font=f_meta, fill=(163, 155, 142, 255))
    y = pad + 84
    for name, meta, native, wide, tall in rows:
        d.text((pad, y), name, font=f_name, fill=(237, 232, 223, 255))
        d.text((pad + 300, y + 2), meta, font=f_meta, fill=(163, 155, 142, 255))
        yy = y + 28
        sheet.alpha_composite(native, (pad, yy))
        d.text((pad, yy + native.height + 4), "nativo x3 + slices", font=f_meta, fill=(140, 115, 56, 255))
        wide2 = wide
        if wide2.width > 700:
            wide2 = wide2.resize((700, int(wide2.height * 700 / wide2.width)), Image.LANCZOS)
        sheet.alpha_composite(wide2, (pad + native.width + 40, yy))
        d.text((pad + native.width + 40, yy + wide2.height + 4), "estirado 3.2x horizontal", font=f_meta, fill=(140, 115, 56, 255))
        tall2 = tall
        if tall2.height > 200:
            tall2 = tall2.resize((int(tall2.width * 200 / tall2.height), 200), Image.LANCZOS)
        tx = pad + native.width + 40 + wide2.width + 40
        sheet.alpha_composite(tall2, (tx, yy))
        d.text((tx, yy + tall2.height + 4), "estirado 3x vertical", font=f_meta, fill=(140, 115, 56, 255))
        y = yy + max(native.height, wide2.height, tall2.height) + 52
    # pie
    d.text((pad, H - 150), "Todas las texturas son generadas proceduralmente (PIL + numpy), sin arte de Blizzard.",
           font=f_meta, fill=(163, 155, 142, 255))
    d.text((pad, H - 124), "Alpha recto; egui premultiplica al subir (ColorImage::from_rgba_unmultiplied).",
           font=f_meta, fill=(163, 155, 142, 255))
    return sheet


# --------------------------- mock de la UI --------------------------------
def _fit(d, txt: str, font, max_w: int) -> str:
    if d.textlength(txt, font=font) <= max_w:
        return txt
    while txt and d.textlength(txt + "...", font=font) > max_w:
        txt = txt[:-1]
    return txt + "..."


def _glyph_cursor(d, cx: float, cy: float, kind: str, col) -> None:
    """Iconos de cursor simplificados para el mock (no son las texturas reales)."""
    w = 3
    if kind == "arrow":
        d.polygon([(cx - 14, cy - 22), (cx - 14, cy + 14), (cx - 2, cy + 4), (cx + 6, cy + 22),
                   (cx + 14, cy + 18), (cx + 6, cy + 1), (cx + 20, cy - 1)], outline=col, width=2)
    elif kind == "help":
        d.ellipse([cx - 18, cy - 20, cx + 18, cy + 20], outline=col, width=w)
        d.text((cx - 6, cy - 12), "?", font=_font("lato-bold.ttf", 26), fill=col)
    elif kind == "hand":
        d.ellipse([cx - 16, cy - 10, cx + 16, cy + 22], outline=col, width=w)
        for i in range(4):
            x = cx - 12 + i * 8
            d.line([(x, cy - 10), (x, cy - 22)], fill=col, width=w)
    elif kind == "wait":
        d.ellipse([cx - 18, cy - 18, cx + 18, cy + 18], outline=col, width=w)
        d.polygon([(cx - 8, cy - 8), (cx + 8, cy - 8), (cx, cy + 2)], outline=col, width=2)
        d.polygon([(cx - 8, cy + 8), (cx + 8, cy + 8), (cx, cy - 2)], outline=col, width=2)
    elif kind == "no":
        d.ellipse([cx - 18, cy - 18, cx + 18, cy + 18], outline=col, width=w)
        d.line([(cx - 12, cy - 12), (cx + 12, cy + 12)], fill=col, width=w)
    elif kind == "cross":
        d.ellipse([cx - 18, cy - 18, cx + 18, cy + 18], outline=col, width=w)
        d.line([(cx - 18, cy), (cx + 18, cy)], fill=col, width=w)
        d.line([(cx, cy - 18), (cx, cy + 18)], fill=col, width=w)
    elif kind == "text":
        d.line([(cx, cy - 22), (cx, cy + 22)], fill=col, width=w)
        d.line([(cx - 8, cy - 22), (cx + 8, cy - 22)], fill=col, width=w)
        d.line([(cx - 8, cy + 22), (cx + 8, cy + 22)], fill=col, width=w)
    else:
        d.ellipse([cx - 16, cy - 16, cx + 16, cy + 16], outline=col, width=w)


def make_mock(imgs: dict, W_pt: int = 1280, H_pt: int = 800, compact: bool = False) -> Image.Image:
    PX = 1.25
    W = int(round(W_pt * PX))
    H = int(round(H_pt * PX)) + (34 if compact else 0)
    gain = PX / S
    c = (lambda v: int(round(v * PX)))

    def R(x, y, w, h):
        return (x * PX, y * PX, w * PX, h * PX)

    def sl(name):
        return [int(round(v * S)) for v in SPECS[name][2]]

    def put(dst, name, rect_pt):
        blit9(dst, imgs[name], R(*rect_pt), sl(name), gain)

    def put_t(dst, name, rect_pt, color):
        blit9(dst, tint(imgs[name], color), R(*rect_pt), sl(name), gain)

    BG_DEEP = (0.051, 0.047, 0.039)
    TEXT = (0.929, 0.910, 0.875)
    TEXT2 = (0.788, 0.760, 0.702)
    MUTED = (0.639, 0.608, 0.557)
    GOLD = (0.878, 0.722, 0.341)
    GOLD_T = (0.851, 0.706, 0.373)
    ON_GOLD = (0.102, 0.075, 0.020)
    OKC = (0.490, 0.733, 0.557)

    def C(t):
        return tuple(int(v * 255) for v in t) + (255,)

    img = Image.new("RGBA", (W, H), C(BG_DEEP))
    d = ImageDraw.Draw(img)

    f_cinzel24 = _font("cinzel-semibold.ttf", c(24))
    f_cinzel22 = _font("cinzel-semibold.ttf", c(22))
    f_cinzel17 = _font("cinzel-semibold.ttf", c(17))
    f_b13 = _font("lato-bold.ttf", c(13))
    f_b12 = _font("lato-bold.ttf", c(12))
    f_b11 = _font("lato-bold.ttf", c(11))
    f_r13 = _font("lato-regular.ttf", c(13))
    f_r11 = _font("lato-regular.ttf", c(11))

    header_h = 64
    footer_h = 90 if compact else 58
    rail_w = 300 if compact else 360
    detail_w = 312 if compact else 352
    rail_x, detail_x = 10, 10 + rail_w + 12
    picker_x = detail_x + detail_w + 12
    picker_w = W_pt - picker_x - 10
    panel_y = header_h + 8
    panel_h = H_pt - panel_y - footer_h - 8

    # ---------------- header ----------------
    put(img, "panel_stone", (0, 0, W_pt, header_h))
    put(img, "frame_gold", (0, 0, W_pt, header_h))
    d.text((c(24), c(15)), "WoW Cursors", font=f_cinzel24, fill=C(GOLD))
    d.text((c(24), c(47)), "cursores clasicos, un rol a la vez", font=f_r11, fill=C(MUTED))
    # chips de preset (a la derecha)
    chip_labels = [("WoW completo", True, 132), ("Suave", False, 74), ("Ayuda", False, 70)]
    cx = W_pt - 24 - sum(w for _, _, w in chip_labels) - 2 * 10
    for label, sel, w in chip_labels:
        if sel:
            put(img, "button_primary", (cx, 16, w, 32))
        else:
            put(img, "button_normal", (cx, 16, w, 32))
        col = ON_GOLD if sel else TEXT
        d.text((c(cx) + (c(w) - int(d.textlength(label, font=f_r11))) // 2, c(24)), label, font=f_r11, fill=C(col))
        cx += w + 10

    # ---------------- rail ----------------
    put(img, "panel_stone", (rail_x, panel_y, rail_w, panel_h))
    put(img, "frame_gold", (rail_x, panel_y, rail_w, panel_h))
    hx = rail_x + 16
    d.text((c(hx), c(panel_y + 14)), "ROLES DE WINDOWS", font=f_b11, fill=C(MUTED))
    d.text((c(rail_x + rail_w - 24), c(panel_y + 14)), "17", font=f_r11, fill=C(GOLD_T))
    roles = [("Normal", "9 formas", "aplicado", True), ("Texto", "16 formas", "sin cambios", False),
             ("Enlace", "15 formas", "sin cambios", False), ("Ocupado", "9 formas", "sin cambios", False),
             ("Trabajando en 2do plano", "8 formas", "sin cambios", False),
             ("Precision", "16 formas", "sin cambios", False), ("Mano", "9 formas", "sin cambios", False),
             ("Redimensionar", "10 formas", "sin cambios", False)]
    row_h = 34
    ry = panel_y + 40
    for i, (nm, meta, st, sel) in enumerate(roles):
        if ry + row_h > panel_y + panel_h - 8:
            break
        if sel:
            put(img, "row_selected", (rail_x + 8, ry, rail_w - 16, row_h))
        elif i == 2:
            put(img, "row_hover", (rail_x + 8, ry, rail_w - 16, row_h))
        maxw = c(rail_w - 60)
        d.text((c(hx + 8), c(ry + 5)), _fit(d, nm, f_b13, maxw), font=f_b13, fill=C(TEXT if sel else TEXT2))
        d.text((c(hx + 8), c(ry + 20)), _fit(d, f"{meta}  -  {st}", f_r11, maxw), font=f_r11, fill=C(MUTED))
        if sel:
            d.ellipse([c(rail_x + rail_w - 30), c(ry + 13), c(rail_x + rail_w - 24), c(ry + 19)], fill=C(OKC))
        else:
            d.ellipse([c(rail_x + rail_w - 30), c(ry + 13), c(rail_x + rail_w - 24), c(ry + 19)],
                      outline=C((0.45, 0.42, 0.37)), width=1)
        ry += row_h

    # ---------------- detalle ----------------
    put(img, "panel_stone", (detail_x, panel_y, detail_w, panel_h))
    put(img, "frame_gold", (detail_x, panel_y, detail_w, panel_h))
    dx = detail_x + 16
    dy = panel_y + 16
    d.text((c(dx), c(dy)), "ROL 1 DE 17", font=f_b11, fill=C(MUTED))
    # badge "activo"
    badge = "activo"
    bw = int(d.textlength(badge, font=f_r11)) + c(26)
    put(img, "button_normal", (detail_x + detail_w - 16 - bw / PX, dy - 2, bw / PX, 22))
    d.ellipse([c(detail_x + detail_w - 16 - bw / PX + 7), c(dy + 7), c(detail_x + detail_w - 16 - bw / PX + 12), c(dy + 12)], fill=C(OKC))
    d.text((c(detail_x + detail_w - 16 - bw / PX + 15), c(dy + 3)), badge, font=f_r11, fill=C(C(OKC)[:3]) if False else C((0.62, 0.78, 0.66)))
    dy += 24
    d.text((c(dx), c(dy)), "Normal", font=f_cinzel22, fill=C(TEXT))
    dy += 34
    lines = ["El puntero por defecto de Windows. Si", "no estas arrastrando, redimensionando", "o eligiendo algo, este es el cursor."]
    for ln in lines:
        d.text((c(dx), c(dy)), ln, font=f_r13, fill=C(TEXT2))
        dy += 19
    dy += 14
    put(img, "divider_ornate", (detail_x + 10, dy, detail_w - 20, 12))
    dy += 24
    d.text((c(dx), c(dy)), "ASIGNADO A ESTE ROL", font=f_b11, fill=C(MUTED))
    lbl = "Normal / Arrow"
    d.text((c(detail_x + detail_w - 16) - int(d.textlength(lbl, font=f_r11)), c(dy)), lbl, font=f_r11, fill=C(GOLD_T))
    dy += 22
    thumb_h = 190 if not compact else 140
    field_w = detail_w - 32
    put(img, "field_inset", (dx, dy, field_w, thumb_h))
    d.text((c(dx + field_w / 2) - int(d.textlength("Sistema", font=f_b13)) // 2, c(dy + thumb_h / 2 - 8)),
           "Sistema", font=f_b13, fill=C((0.45, 0.42, 0.37)))
    dy += thumb_h + 14
    # zoom + checkbox hotspot
    d.text((c(dx), c(dy + 8)), "Zoom", font=f_b11, fill=C(MUTED))
    put(img, "button_normal", (dx + 40, dy, 88, 28))
    d.text((c(dx + 62), c(dy + 6)), "-   6x   +", font=f_b12, fill=C(TEXT))
    cb_x = detail_x + detail_w - 16 - 96
    d.rectangle([c(cb_x), c(dy + 8), c(cb_x + 14), c(dy + 22)], outline=C((0.45, 0.42, 0.37)), width=2)
    d.text((c(cb_x + 20), c(dy + 7)), "Hotspot", font=f_r11, fill=C(TEXT2))

    # ---------------- picker ----------------
    put(img, "panel_stone", (picker_x, panel_y, picker_w, panel_h))
    put(img, "frame_gold", (picker_x, panel_y, picker_w, panel_h))
    px0 = picker_x + 16
    pw = picker_w - 32
    py = panel_y + 16
    d.text((c(px0), c(py - 2)), "Cursores", font=f_cinzel17, fill=C(TEXT))
    cnt = "48"
    d.text((c(picker_x + picker_w - 16) - int(d.textlength(cnt, font=f_b12)), c(py + 2)), cnt, font=f_b12, fill=C(MUTED))
    py += 24
    put(img, "field_inset", (px0, py, pw, 34))
    d.text((c(px0 + 10), c(py + 8)), "Buscar cursores...", font=f_r13, fill=C((0.47, 0.44, 0.38)))
    kbd = "Ctrl+F"
    kbd_w = int(d.textlength(kbd, font=f_r11)) + 14
    d.rectangle([c(px0 + pw - 6) - kbd_w, c(py + 8), c(px0 + pw - 6), c(py + 26)],
                fill=C((0.13, 0.12, 0.10)), outline=C((0.30, 0.28, 0.24)))
    d.text((c(px0 + pw - 6) - kbd_w + 7, c(py + 10)), kbd, font=f_r11, fill=C(MUTED))
    py += 46
    # tabs
    tabs = [("Todos", True), ("Sistema", False), ("Juegos", False), ("Favoritos", False)]
    tx = px0
    for nm, act in tabs:
        tw = int(d.textlength(nm, font=f_r11)) / PX + 32
        if tx + tw > picker_x + picker_w - 16:
            break
        put(img, "tab_active" if act else "tab_inactive", (tx, py, tw, 32))
        d.text((c(tx + 16), c(py + 10)), nm, font=f_r11, fill=C(TEXT if act else MUTED))
        tx += tw + 8
    py += 44
    # tiles
    cols = 3 if pw >= 430 else (2 if pw >= 280 else 1)
    gap = 12
    tile_w = (pw - gap * (cols - 1)) / cols
    tile_h = tile_w + 12
    tiles = [("Arrow", "arrow", True), ("Help", "help", False), ("Hand", "hand", False),
             ("AppStarting", "wait", False), ("Wait", "wait", False), ("No", "no", False),
             ("SizeAll", "cross", False), ("Cross", "cross", False), ("Pen", "text", False)]
    while py + tile_h <= panel_y + panel_h - 12 and tiles:
        row = tiles[:cols]
        for i, (nm, kind, sel) in enumerate(row):
            cx0 = px0 + i * (tile_w + gap)
            put(img, "panel_stone", (cx0, py, tile_w, tile_h))
            art_w, art_h = tile_w - 20, tile_h - 50
            put(img, "field_inset", (cx0 + 10, py + 8, art_w, art_h))
            if sel:
                put(img, "frame_gold", (cx0, py, tile_w, tile_h))
            gx, gy = c(cx0 + tile_w / 2), c(py + 8 + art_h / 2)
            _glyph_cursor(d, gx, gy, kind, C(TEXT) if sel else C((0.72, 0.69, 0.63)))
            d.text((c(cx0 + 10), c(py + tile_h - 34)), _fit(d, nm, f_b12, c(tile_w - 20)), font=f_b12, fill=C(TEXT if sel else TEXT2))
            d.text((c(cx0 + 10), c(py + tile_h - 20)), "9 frames", font=f_r11, fill=C(MUTED))
            if sel:
                cxr = c(cx0 + tile_w - 14)
                cyr = c(py + 10)
                d.ellipse([cxr - 7, cyr - 7, cxr + 7, cyr + 7], fill=C(GOLD))
                d.line([(cxr - 3, cyr), (cxr - 1, cyr + 3), (cxr + 4, cyr - 3)], fill=C(ON_GOLD), width=2)
        py += tile_h + gap
        tiles = tiles[cols:]
    # scrollbar dentro del picker
    sb_x = picker_x + picker_w - 20
    put(img, "scrollbar_track", (sb_x, panel_y + 46, 8, panel_h - 62))
    put(img, "scrollbar_thumb", (sb_x, panel_y + 60, 8, 110))

    # ---------------- footer ----------------
    fy = H_pt - footer_h
    put(img, "panel_stone", (0, fy, W_pt, footer_h))
    put(img, "frame_gold", (0, fy, W_pt, footer_h))
    d.ellipse([c(24), c(fy + 20), c(30), c(fy + 26)], fill=C(OKC))
    d.text((c(38), c(fy + 13)), "Todo aplicado", font=f_b12, fill=C(TEXT))
    d.text((c(38), c(fy + 27)), "Estas al dia (v1.3.0)", font=f_r11, fill=C(MUTED))
    # botonera a la derecha
    bx = W_pt - 16
    cta_lbl = "Reaplicar" if not compact else "Reaplicar"
    cta_w = int(d.textlength(cta_lbl, font=f_b13)) / PX + 40
    bx -= cta_w
    put(img, "button_primary_hover", (bx, fy + 10, cta_w, 38))
    d.text((c(bx) + (c(cta_w) - int(d.textlength(cta_lbl, font=f_b13))) // 2, c(fy + 18)), cta_lbl, font=f_b13, fill=C(ON_GOLD))
    bx -= 10
    sec_lbl = "Restaurar"
    sec_w = int(d.textlength(sec_lbl, font=f_r13)) / PX + 34
    bx -= sec_w
    put(img, "button_normal", (bx, fy + 13, sec_w, 32))
    d.text((c(bx) + (c(sec_w) - int(d.textlength(sec_lbl, font=f_r13))) // 2, c(fy + 19)), sec_lbl, font=f_r13, fill=C(TEXT2))
    bx -= 10
    put(img, "button_normal", (bx - 36, fy + 13, 34, 32))
    d.text((c(bx - 26), c(fy + 18)), "...", font=f_b13, fill=C(TEXT2))
    bx -= 36 + 20
    # checkbox autostart
    d.rectangle([c(bx - 110), c(fy + 20), c(bx - 96), c(fy + 34)], outline=C((0.45, 0.42, 0.37)), width=2)
    d.text((c(bx - 90), c(fy + 19)), "Autoarranque", font=f_r11, fill=C(TEXT2))

    if compact:
        note = (f"{W_pt}x{H_pt} pt @125%: rail {rail_w} + detalle {detail_w} + picker {picker_w} pt"
                f" -> {cols} columna(s) de tiles; tabs y buscador ya no entran completos")
        d.rectangle([0, H - 34, W, H], fill=C((0.10, 0.09, 0.07)))
        d.text((c(12), H - 28), note, font=f_r11, fill=C(GOLD_T))
    return img


# --------------------------- demostracion de tintado ---------------------
def make_tint_strip(imgs: dict) -> Image.Image:
    names = ["button_normal", "button_hover", "button_pressed", "button_disabled",
             "button_primary", "button_primary_hover", "tab_active", "tab_inactive",
             "row_selected", "field_inset"]
    tints = [("sin tinte", (1, 1, 1)), ("focus (1.0,1.0,0.85)", (1.0, 1.0, 0.85)),
             ("peligro (1.0,0.72,0.66)", (1.0, 0.72, 0.66)), ("atenuado (0.60)", (0.60, 0.60, 0.60))]
    zoom = 2
    pad = 24
    cell_w = 140 * zoom
    cell_h = 76 * zoom
    W = pad + 190 + len(tints) * (cell_w + 16) + pad
    H = pad + 60 + len(names) * (cell_h + 34) + pad
    img = Image.new("RGBA", (W, H), (13, 12, 10, 255))
    d = ImageDraw.Draw(img)
    f_t = _font("cinzel-semibold.ttf", 28)
    f_n = _font("lato-bold.ttf", 16)
    f_m = _font("lato-regular.ttf", 14)
    d.text((pad, pad), "Tintado por vertice (multiplicacion gamma del shader de egui)", font=f_t, fill=(224, 184, 87, 255))
    y = pad + 48
    for ti, (label, col) in enumerate(tints):
        x = pad + 190 + ti * (cell_w + 16)
        d.text((x, y - 20), label, font=f_m, fill=(163, 155, 142, 255))
    y += 8
    for name in names:
        d.text((pad, y + cell_h // 2 - 8), name, font=f_n, fill=(237, 232, 223, 255))
        tex = imgs[name]
        sl = [int(round(v * S)) for v in SPECS[name][2]]
        for ti, (label, col) in enumerate(tints):
            x = pad + 190 + ti * (cell_w + 16)
            cell = Image.new("RGBA", (cell_w, cell_h), (0, 0, 0, 0))
            blit9(cell, tint(tex, col), (0, 0, cell_w, cell_h), sl, gain=S)
            img.alpha_composite(cell, (x, y))
        y += cell_h + 34
    return img


# --------------------------- metricas -------------------------------------
def write_metrics(imgs: dict, atlas: Image.Image, meta: dict) -> dict:
    rows = []
    for name, img in imgs.items():
        p = PNGDIR / f"{name}.png"
        w, h = img.size
        rows.append({
            "name": name,
            "size_pt": list(SPECS[name][:2]),
            "size_px": [w, h],
            "slice_pt": list(SPECS[name][2]),
            "slice_px": meta[name]["slice_px"],
            "png_bytes": p.stat().st_size,
            "rgba_bytes": w * h * 4,
            "vram_padded_bytes": h * ((w * 4 + 255) // 256) * 256,
        })
    total_png = sum(r["png_bytes"] for r in rows)
    total_rgba = sum(r["rgba_bytes"] for r in rows)
    total_padded = sum(r["vram_padded_bytes"] for r in rows)
    aw, ah = atlas.size
    atlas_png = (OUT / "atlas.png").stat().st_size
    atlas_rgba = aw * ah * 4
    atlas_padded = ah * ((aw * 4 + 255) // 256) * 256
    metrics = {
        "escala_autoria": {"S_px_por_pt": S, "supersampling": SS, "mipmaps_wgpu": False},
        "texturas": rows,
        "total": {
            "count": len(rows),
            "png_bytes": total_png,
            "rgba_bytes": total_rgba,
            "vram_padded_bytes_separadas": total_padded,
            "atlas_size_px": [aw, ah],
            "atlas_png_bytes": atlas_png,
            "atlas_rgba_bytes": atlas_rgba,
            "atlas_vram_padded_bytes": atlas_padded,
            "ahorro_vram_atlas_vs_separadas": round(1 - atlas_padded / total_padded, 4),
            "exe_actual_bytes": 8715264,
            "texturas_sobre_exe_pct": round(total_png / 8715264 * 100, 2),
        },
    }
    (OUT / "metrics.json").write_text(json.dumps(metrics, indent=2, ensure_ascii=False), encoding="utf-8")
    (PNGDIR / "manifest.json").write_text(json.dumps({
        "generated_by": "gen_ui_textures.py",
        "license": "MIT (arte original generado proceduralmente)",
        "authoring_scale": S,
        "textures": meta,
        "recommended_filter": {
            "default": "LINEAR, LINEAR, ClampToEdge (bordes nitidos, sin shimmer al escalar)",
            "stone_tile": "LINEAR_REPEAT con UV mayores a 1",
            "crisp_1x": "NEAREST solo si el texto de la textura cae en la grilla de 1 px fisico",
        },
    }, indent=2, ensure_ascii=False), encoding="utf-8")
    (OUT / "atlas.json").write_text(json.dumps({"image": "atlas.png", "size_px": [aw, ah], "sprites": meta},
                                               indent=2, ensure_ascii=False), encoding="utf-8")
    return metrics


# --------------------------- main -----------------------------------------
def main() -> None:
    t0 = time.time()
    OUT.mkdir(parents=True, exist_ok=True)
    imgs = {}
    for name, fn in GENERATORS.items():
        imgs[name] = fn()
        print(f"  generado {name:16s} {imgs[name].size[0]:4d}x{imgs[name].size[1]:<4d} px")
    save_pngs(imgs)
    atlas, meta = pack_atlas(imgs)
    atlas.save(OUT / "atlas.png", optimize=True)
    metrics = write_metrics(imgs, atlas, meta)
    sheet = make_contact_sheet(imgs)
    sheet.save(OUT / "contact_sheet.png", optimize=True)
    make_mock(imgs, 1280, 800, False).save(OUT / "mock_1280x800_125pct.png", optimize=True)
    make_mock(imgs, 860, 540, True).save(OUT / "mock_860x540_125pct.png", optimize=True)
    make_tint_strip(imgs).save(OUT / "tint_states.png", optimize=True)
    dt = time.time() - t0
    metrics["tiempo_generacion_s"] = round(dt, 2)
    metrics["artefactos_bytes"] = {
        n: (OUT / n).stat().st_size for n in
        ("atlas.png", "contact_sheet.png", "tint_states.png",
         "mock_1280x800_125pct.png", "mock_860x540_125pct.png", "manifest.json", "atlas.json")
    }
    (OUT / "metrics.json").write_text(json.dumps(metrics, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"\nOK en {dt:.2f}s")
    print(f"  PNGs        {metrics['total']['png_bytes']:>9,d} B")
    print(f"  atlas       {metrics['total']['atlas_png_bytes']:>9,d} B  ({atlas.size[0]}x{atlas.size[1]})")
    print(f"  VRAM (atlas){metrics['total']['atlas_vram_padded_bytes']:>9,d} B")
    print(f"  sobe exe    {metrics['total']['texturas_sobre_exe_pct']:>8.2f} %")


if __name__ == "__main__":
    main()
