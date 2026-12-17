"""Build the library's pictures and the contact sheets from the text art.

    python library/tools/build.py

Writes library/sprites/<kind>/<name>.png (one row an animation and facing, frames
left to right, in the studio's greys with pen 0 transparent),
library/backgrounds/<name>.png, library/stamps/<name>.png, and the sheets in
library/sheet/ in the LCD's colours, for looking over the set.
"""

import os
import sys

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(__file__))
from px import T  # noqa: E402
import sprites_art  # noqa: E402
import bg_art  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), '..'))
GREYS = [255, 170, 85, 0]
LCD = [(0xdf, 0xff, 0x8f), (0x6f, 0x8f, 0x4f), (0x0f, 0x4f, 0x2f), (0, 0, 0)]
PAPER = (0x26, 0x2b, 0x22)
INK = (0xe8, 0xee, 0xd8)
DIM = (0x9a, 0xa5, 0x8c)


def font(size):
    for f in ('segoeui.ttf', 'arial.ttf', 'DejaVuSans.ttf'):
        try:
            return ImageFont.truetype(f, size)
        except OSError:
            pass
    return ImageFont.load_default()


def slug(name):
    return ''.join(c if c.isalnum() else '_' for c in name.lower()).strip('_')


def grey_png(g, path, transparent=True):
    h, w = len(g), len(g[0])
    im = Image.new('LA', (w, h))
    im.putdata([
        (255, 0) if v == T else (GREYS[v], 0 if (transparent and v == 0) else 255)
        for row in g for v in row
    ])
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path)


def lcd(g, scale, under=0):
    h, w = len(g), len(g[0])
    im = Image.new('RGB', (w, h))
    im.putdata([LCD[under if v == T else v] for row in g for v in row])
    return im.resize((w * scale, h * scale), Image.NEAREST)


def sprite_rows(a):
    for anim, facings in a['anims'].items():
        for facing, frames in facings.items():
            yield anim, facing, frames


def write_sprites():
    for a in sprites_art.ASSETS:
        w, h = a['size']
        rows = list(sprite_rows(a))
        cols = max(len(f) for _, _, f in rows)
        sheet = [[T] * (w * cols) for _ in range(h * len(rows))]
        for r, (_, _, frames) in enumerate(rows):
            for c, f in enumerate(frames):
                for y in range(h):
                    sheet[r * h + y][c * w:(c + 1) * w] = f[y]
        grey_png(sheet, os.path.join(ROOT, 'sprites', {'enemy': 'enemies'}.get(a['kind'], a['kind'] + 's'), slug(a['name']) + '.png'))


def sprite_sheet(path, scale=4):
    title, label, small = font(28), font(15), font(12)
    kinds = [('character', 'Characters'), ('enemy', 'Enemies'),
             ('object', 'Objects'), ('collectable', 'Collectables')]
    width = 1500
    pad = 16
    # Lay out first to know the height.
    blocks = []
    for kind, heading in kinds:
        items = [a for a in sprites_art.ASSETS if a['kind'] == kind]
        blocks.append((heading, items))

    def sc(a):
        return scale * 2 if max(a['size']) <= 8 else scale

    def item_box(a):
        w, h = a['size']
        rows = list(sprite_rows(a))
        cols = max(len(f) for _, _, f in rows)
        cell = w * sc(a)
        bw = max(110 + cols * (cell + 6), 200)
        bh = 24 + len(rows) * (h * sc(a) + 8) + 4
        return bw, bh

    y = 70
    layout = []
    for heading, items in blocks:
        layout.append(('h', heading, pad, y))
        y += 40
        x, row_h = pad, 0
        for a in items:
            bw, bh = item_box(a)
            if x + bw > width - pad:
                x, y = pad, y + row_h + 14
                row_h = 0
            layout.append(('a', a, x, y))
            x += bw + 18
            row_h = max(row_h, bh)
        y += row_h + 30
    im = Image.new('RGB', (width, y + 20), PAPER)
    d = ImageDraw.Draw(im)
    d.text((pad, 18), 'GC COMplete Studio library: sprites (draft for approval, shown 4x, 8x8s 8x, on the LCD\'s lightest shade)', font=title, fill=INK)
    for entry in layout:
        if entry[0] == 'h':
            _, heading, x, yy = entry
            d.text((x, yy), heading, font=title, fill=INK)
            continue
        _, a, x, yy = entry
        w, h = a['size']
        d.text((x, yy), f"{a['name']}  {w}x{h}", font=label, fill=INK)
        ry = yy + 24
        for anim, facing, frames in sprite_rows(a):
            tag = anim if facing == 'all' else f'{anim} {facing}'
            d.text((x, ry + 2), tag, font=small, fill=DIM)
            fx = x + 104
            for f in frames:
                im.paste(lcd(f, sc(a)), (fx, ry))
                fx += w * sc(a) + 6
            ry += h * sc(a) + 8
    im.save(path)


def animation_gif(path, scale=4):
    """Every sprite's animations playing, 8 ticks a frame as the engine plays a walk."""
    cells = []
    for a in sprites_art.ASSETS:
        for anim, facing, frames in sprite_rows(a):
            if len(frames) > 1:
                cells.append((a, f"{a['name']}: {anim}" + ('' if facing == 'all' else f' {facing}'), frames))
    cw, ch = 150, 32 * scale + 34
    per = 8
    W = per * cw + 16
    H = ((len(cells) + per - 1) // per) * ch + 50
    small = font(12)
    out = []
    for t in range(12):
        im = Image.new('RGB', (W, H), PAPER)
        d = ImageDraw.Draw(im)
        d.text((8, 10), 'GC COMplete Studio library: animations (draft)', font=font(20), fill=INK)
        for i, (a, label, frames) in enumerate(cells):
            x, y = 8 + (i % per) * cw, 44 + (i // per) * ch
            s = scale * 2 if max(a['size']) <= 8 else scale
            f = lcd(frames[t % len(frames)], s)
            im.paste(f, (x + (cw - 10 - f.width) // 2, y + (32 * scale - f.height)))
            d.text((x, y + 32 * scale + 6), label, font=small, fill=DIM)
        out.append(im)
    out[0].save(path, save_all=True, append_images=out[1:], duration=133, loop=0)


def mock_scenes(path, scale=3):
    """The sprites placed on backgrounds, as a game would show them."""
    from px import paste
    from bg_art import sprite

    def bg(name):
        return [r[:] for r in next(b for b in bg_art.BACKGROUNDS if b['name'] == name)['pixels'][:160]]

    a = bg('Grass field')
    for n, an, x, y in [('Hero', None, 92, 112), ('Old man', None, 60, 60), ('Slime', None, 150, 130),
                        ('Coin', None, 120, 100), ('Coin', None, 132, 100), ('Heart', None, 30, 140),
                        ('Chest', 'closed', 176, 80)]:
        paste(a, sprite(n, an), x, y)
    b = bg('Cave')
    for n, an, x, y in [('Hero (platformer)', None, 60, 72), ('Beetle', None, 112, 112),
                        ('Bat', None, 90, 40), ('Coin', None, 46, 48), ('Coin', None, 58, 48),
                        ('Coin', None, 70, 48), ('Gem', None, 172, 92), ('Key', None, 188, 40)]:
        paste(b, sprite(n, an), x, y)
    c = bg('Dungeon room')
    for n, an, x, y in [('Hero', 'walk', 92, 100), ('Ghost', None, 60, 60), ('Spider', None, 130, 76),
                        ('Key', None, 160, 100), ('Potion', None, 64, 120)]:
        paste(c, sprite(n, an), x, y)
    shots = [lcd(g, scale) for g in (a, b, c)]
    im = Image.new('RGB', (sum(s.width + 16 for s in shots) + 16, shots[0].height + 70), PAPER)
    d = ImageDraw.Draw(im)
    d.text((16, 14), 'In a scene (a mock-up, 3x)', font=font(24), fill=INK)
    x = 16
    for sh in shots:
        im.paste(sh, (x, 54))
        x += sh.width + 16
    im.save(path)


def write_backgrounds():
    for b in bg_art.BACKGROUNDS:
        grey_png(b['pixels'], os.path.join(ROOT, 'backgrounds', slug(b['name']) + '.png'), transparent=False)
    for name, t in bg_art.STAMPS.items():
        grey_png(t, os.path.join(ROOT, 'stamps', slug(name) + '.png'), transparent=False)


def background_sheet(path, scale=2):
    title, label = font(28), font(16)
    pad, gap = 16, 24
    per_row = 3
    cell_w = 200 * scale
    bgs = bg_art.BACKGROUNDS
    heights = [len(b['pixels']) * scale for b in bgs]
    rows = [bgs[i:i + per_row] for i in range(0, len(bgs), per_row)]
    y = 70
    places = []
    for r in rows:
        x = pad
        rh = 0
        for b in r:
            places.append((b, x, y))
            x += cell_w + gap
            rh = max(rh, len(b['pixels']) * scale)
        y += rh + 50
    stamps = list(bg_art.STAMPS.items())
    sy = y + 40
    srows = (len(stamps) + 11) // 12
    im = Image.new('RGB', (pad * 2 + per_row * cell_w + (per_row - 1) * gap, sy + srows * 90 + 30), PAPER)
    d = ImageDraw.Draw(im)
    d.text((pad, 18), 'GC COMplete Studio library: backgrounds (draft, shown 2x)', font=title, fill=INK)
    for b, x, yy in places:
        im.paste(lcd(b['pixels'], scale), (x, yy + 26))
        d.text((x, yy), f"{b['name']}  {len(b['pixels'][0])}x{len(b['pixels'])}", font=label, fill=INK)
    d.text((pad, y), 'Stamps (8x8, shown 4x)', font=title, fill=INK)
    for i, (name, t) in enumerate(stamps):
        x = pad + (i % 12) * 106
        yy = sy + (i // 12) * 90
        im.paste(lcd(t, 4), (x, yy))
        d.text((x, yy + 36), name, font=font(12), fill=DIM)
    im.save(path)


def main():
    write_sprites()
    write_backgrounds()
    os.makedirs(os.path.join(ROOT, 'sheet'), exist_ok=True)
    sprite_sheet(os.path.join(ROOT, 'sheet', 'sprites.png'))
    background_sheet(os.path.join(ROOT, 'sheet', 'backgrounds.png'))
    animation_gif(os.path.join(ROOT, 'sheet', 'animations.gif'))
    mock_scenes(os.path.join(ROOT, 'sheet', 'scenes.png'))
    print(len(sprites_art.ASSETS), 'sprites,', len(bg_art.BACKGROUNDS), 'backgrounds,', len(bg_art.STAMPS), 'stamps')


if __name__ == '__main__':
    main()
