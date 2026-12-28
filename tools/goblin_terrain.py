"""Cuts Mark's painted wasteland (assets/map_stuff/goblin_terrain.jpeg: plain ash above, the same with a lava
river below) into the two images the game loads:
  goblin_ground.png  the ash panel, at the field's height
  lava_river.png     the river straightened and turned to run top to bottom, fading out past its banks
Run from the repo root: python tools/goblin_terrain.py (needs Pillow and numpy)"""
import numpy as np
from PIL import Image, ImageFilter

DIR = "assets/map_stuff/"
src = Image.open(DIR + "goblin_terrain.jpeg").convert("RGB")
w, h = src.size
split = h // 2  # a thin dark bar separates the panels

ground = src.crop((0, 0, w, split - 12))
ground = ground.resize((round(ground.width * 600 / ground.height), 600), Image.LANCZOS)
ground.quantize(256, method=Image.MAXCOVERAGE, dither=Image.FLOYDSTEINBERG).save(DIR + "goblin_ground.png", optimize=True)

river = src.crop((0, split + 12, w, h))
px = np.asarray(river).astype(float)
hot = ((px[..., 0] > 165) & (px[..., 0] - px[..., 2] > 110)).astype(np.uint8) * 255
hot = Image.fromarray(hot).filter(ImageFilter.MedianFilter(9))
m = np.asarray(hot) > 127
rows = np.arange(m.shape[0])
# the river's middle in every column, smoothed so the banks keep their shape
mid = np.array([np.median(rows[c]) if c.any() else np.nan for c in m.T])
mid = np.interp(np.arange(w), np.flatnonzero(~np.isnan(mid)), mid[~np.isnan(mid)])
k = 121
mid = np.convolve(np.pad(mid, k // 2, mode="edge"), np.ones(k) / k, mode="valid")

HALF = 260
# solid over the lava and its rocky rim, then a soft fade into whatever ground is below
soft = hot.filter(ImageFilter.MaxFilter(61)).filter(ImageFilter.GaussianBlur(22))
a = np.asarray(soft).astype(float)
out = np.zeros((w, HALF * 2, 4), np.uint8)
for x in range(w):
    ys = np.round(mid[x]).astype(int) + np.arange(-HALF, HALF)
    ok = (ys >= 0) & (ys < m.shape[0])
    out[x, ok, :3] = px[ys[ok], x]
    fade = np.clip((HALF - np.abs(np.arange(-HALF, HALF))) / 50, 0, 1)
    out[x, ok, 3] = (a[ys[ok], x] * fade[ok]).astype(np.uint8)
Image.fromarray(out).resize((184, 940), Image.LANCZOS).save(DIR + "lava_river.png", optimize=True)
