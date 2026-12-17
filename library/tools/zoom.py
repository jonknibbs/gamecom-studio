"""Draw chosen sprites large, for checking: python zoom.py OUT.png NAME..."""
import os
import sys

from PIL import Image

sys.path.insert(0, os.path.dirname(__file__))
import sprites_art  # noqa: E402
from build import lcd, sprite_rows  # noqa: E402

out, names = sys.argv[1], sys.argv[2:]
tiles = []
for a in sprites_art.ASSETS:
    if a['name'] in names:
        scale = 160 // max(a['size'])
        for _, _, frames in sprite_rows(a):
            tiles.append([lcd(f, scale) for f in frames])
W = max(sum(t.width + 8 for t in row) for row in tiles)
H = sum(row[0].height + 8 for row in tiles)
im = Image.new('RGB', (W, H), (40, 40, 40))
y = 0
for row in tiles:
    x = 0
    for t in row:
        im.paste(t, (x, y))
        x += t.width + 8
    y += row[0].height + 8
im.save(out)
