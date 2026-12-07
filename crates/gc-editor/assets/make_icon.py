"""Draws the editor's icon: a 32x32 pixel-art picture in the console's LCD greens (a screen
with a little figure on it, a D-pad and two buttons), an original design. Writes icon.png
(256x256, the window's icon) and icon.ico (16-256, the program's icon) beside this script.

    python make_icon.py
"""
from pathlib import Path

from PIL import Image

OUTLINE = (8, 38, 22, 255)
BODY = (24, 84, 50, 255)
SHINE = (40, 110, 66, 255)
FRAME = (6, 26, 15, 255)
LCD = [(223, 255, 143, 255), (111, 143, 79, 255), (15, 79, 47, 255), (0, 0, 0, 255)]
KEY = (166, 212, 92, 255)

FIGURE = [  # 8 wide: 1 mid, 2 dark, 3 darkest (LCD shades)
    "..3333..",
    ".322223.",
    ".321123.",
    ".322223.",
    "..3333..",
    ".311113.",
    "31111113",
    "3.1111.3",
    "..1..1..",
    "..1..1..",
    ".33..33.",
]


def draw() -> Image.Image:
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    px = im.load()
    r = 5  # corner radius
    for y in range(32):
        for x in range(32):
            dx = max(r - x, x - (31 - r), 0)
            dy = max(r - y, y - (31 - r), 0)
            d = (dx * dx + dy * dy) ** 0.5
            if d <= r + 0.3:
                edge = d > r - 0.8 or x in (0, 31) or y in (0, 31)
                px[x, y] = OUTLINE if edge else BODY
    for x in range(3, 29):  # a highlight along the top
        if px[x, 1] == BODY:
            px[x, 1] = SHINE
    for y in range(4, 22):  # the screen and its frame
        for x in range(5, 27):
            frame = y in (4, 21) or x in (5, 26)
            px[x, y] = FRAME if frame else LCD[0]
    for x in range(6, 26):  # the ground the figure stands on
        px[x, 19] = LCD[1]
        px[x, 20] = LCD[1] if x % 2 else LCD[0]
    for j, row in enumerate(FIGURE):
        for i, c in enumerate(row):
            if c != ".":
                px[12 + i, 8 + j] = LCD[int(c)]
    for x, y in [(8, 24), (8, 25), (8, 26), (7, 25), (9, 25), (8, 27), (8, 23), (6, 25), (10, 25)]:
        px[x, y] = FRAME  # the D-pad
    for cx, cy in [(21, 26), (25, 24)]:  # two buttons
        for x, y in [(cx, cy), (cx + 1, cy), (cx, cy + 1), (cx + 1, cy + 1)]:
            px[x, y] = KEY
    return im


def main() -> None:
    here = Path(__file__).parent
    small = draw()
    big = small.resize((256, 256), Image.NEAREST)
    big.save(here / "icon.png")
    sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    big.save(here / "icon.ico", sizes=sizes)


if __name__ == "__main__":
    main()
