"""Draws the repository's social picture (GitHub, Settings, Social preview): social.png,
1280x640, beside this script. The editor's icon, the name and four screens from the example
games, taken from the trailer's frame sheets (out/trailer/page/*.png, 200x160 frames, ten to
a row).

    python .github/make_social.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SHEETS = ROOT / "out" / "trailer" / "page"
FONTS = ROOT / "crates" / "gc-editor" / "fonts"

W, H = 1280, 640
BG_TOP, BG_BOTTOM = (12, 30, 19), (4, 14, 8)
LIGHT = (223, 255, 143)  # the LCD's lightest shade
SOFT = (166, 212, 92)
DIM = (111, 143, 79)
BEZEL, BEZEL_EDGE = (24, 84, 50), (8, 38, 22)

# (sheet, frame): a platformer, the demo's talking scene, a shooter, Starfall.
SCREENS = [("platformer", 0), ("demo", 60), ("shmup", 80), ("starfall", 120)]
SCALE = 3 / 2  # each screen 300x240


def frame(sheet: str, i: int) -> Image.Image:
    im = Image.open(SHEETS / f"{sheet}.png").convert("RGB")
    x, y = (i % 10) * 200, (i // 10) * 160
    fr = im.crop((x, y, x + 200, y + 160))
    return fr.resize((int(200 * SCALE), int(160 * SCALE)), Image.NEAREST)


def draw() -> Image.Image:
    im = Image.new("RGB", (W, H))
    d = ImageDraw.Draw(im)
    for y in range(H):
        t = y / (H - 1)
        d.line([(0, y), (W, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(BG_TOP, BG_BOTTOM)))

    # The screens, a 2x2 grid on the right, each in a bezel.
    sw, sh = int(200 * SCALE), int(160 * SCALE)
    gap, pad = 22, 8
    gx = W - 64 - (2 * sw + gap)
    gy = (H - (2 * sh + gap)) // 2
    for k, (sheet, i) in enumerate(SCREENS):
        x = gx + (k % 2) * (sw + gap)
        y = gy + (k // 2) * (sh + gap)
        d.rounded_rectangle([x - pad - 2, y - pad - 2, x + sw + pad + 1, y + sh + pad + 1], 12, fill=BEZEL_EDGE)
        d.rounded_rectangle([x - pad, y - pad, x + sw + pad - 1, y + sh + pad - 1], 10, fill=BEZEL)
        im.paste(frame(sheet, i), (x, y))

    # The icon, the name and what it is, on the left.
    left = 72
    icon = Image.open(ROOT / "crates" / "gc-editor" / "assets" / "icon.png").convert("RGBA")
    icon = icon.resize((160, 160), Image.NEAREST)
    im.paste(icon, (left - 8, 118), icon)

    semi = lambda s: ImageFont.truetype(str(FONTS / "Inter-SemiBold.ttf"), s)
    reg = lambda s: ImageFont.truetype(str(FONTS / "Inter-Regular.ttf"), s)
    d.text((left, 300), "GC COMplete", font=semi(72), fill=LIGHT)
    d.text((left, 380), "Studio", font=semi(72), fill=LIGHT)
    d.text((left, 478), "Make games for the Tiger Game.com", font=reg(26), fill=SOFT)
    d.text((left, 516), "Editor · assembler · engine · open BIOS", font=reg(22), fill=DIM)
    return im


if __name__ == "__main__":
    draw().save(Path(__file__).with_name("social.png"), optimize=True)
