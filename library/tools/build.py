"""Build the library from the text art: python library/tools/build.py

Each asset is a folder holding its studio files, as they go into a project, and its
asset.json (library/README.md):

    library/sprites/<category>/<slug>/   <slug>.png, <slug>.json (gcs-sprite), asset.json
    library/backgrounds/<slug>/          <slug>.png, <slug>.json (gcs-background), asset.json
    library/stamps/<set>/                a PNG a stamp, asset.json
    library/scenes/<slug>/               <slug>.json (gcs-scene: a background's walls), asset.json

A sprite's picture is the editor's own layout ("layout": "frames"): a row per animation
and facing, a frame per cell, in the studio's greys with pen 0 transparent. Animations
with the same frames (an enemy's idle and walk) share a row. The sheets in
library/sheet/ show it all in the LCD's colours, for looking over the set.
"""

import json
import os
import shutil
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


SETS = ['all', 'down', 'up', 'side', 'left']  # the editor's order (assets::SETS)
CATEGORY_DIR = {'character': 'characters', 'enemy': 'enemies', 'object': 'objects', 'collectable': 'collectables', 'effect': 'effects'}
CREDIT = 'Drawn for GC COMplete Studio'
LICENCE = 'CC0-1.0'
# An asset's revision, raised whenever it changes (by its id); 1 unless listed. The
# backgrounds' 2: drawn in layers.
REVISIONS = {**{f'backgrounds/{b}': 2 for b in ('grass_field', 'forest_path', 'village', 'house_inside', 'dungeon_room', 'cave', 'castle_hall', 'starfield')}, 'stamps/outdoors': 7, 'stamps/indoors': 3, 'stamps/dungeon': 3, 'stamps/cave': 5, 'stamps/castle': 3}  # 2: their walls; 3: variants; 4: terrains; 5: their walls; 6 (outdoors): trees, a bush, a boulder, pebbles; 7 (outdoors), 3 (indoors, dungeon, castle): more terrains


def sprite_rows(a):
    """(animation names, facing, frames) a row each; animations sharing frames share a row."""
    rows = []
    for anim, facings in a['anims'].items():
        for facing in SETS:
            if facing not in facings:
                continue
            frames = facings[facing]
            same = next((r for r in rows if r[2] is frames), None)
            if same:
                same[0].append(anim)
            else:
                rows.append([[anim], facing, frames])
    return [(' = '.join(names), facing, frames) for names, facing, frames in rows]


def write_json(path, v):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(v, f, indent=2, ensure_ascii=False)
        f.write('\n')


def asset_json(id_, name, kind, files, tags, category=None):
    v = {'format': 'gcs-asset', 'version': 1, 'id': id_, 'name': name, 'kind': kind}
    if category:
        v['category'] = category
    v.update({'tags': tags, 'credit': CREDIT, 'licence': LICENCE, 'revision': REVISIONS.get(id_, 1), 'files': files})
    return v


def write_sprites():
    for a in sprites_art.ASSETS:
        w, h = a['size']
        sl = slug(a['name'])
        cat = CATEGORY_DIR[a['kind']]
        folder = os.path.join(ROOT, 'sprites', cat, sl)
        # The picture: a row per animation and facing, shared rows once.
        rows = []
        rect_of = {}
        for anim, facings in a['anims'].items():
            for facing in SETS:
                if facing in facings and id(facings[facing]) not in rect_of:
                    r = len(rows)
                    rows.append(facings[facing])
                    rect_of[id(facings[facing])] = [{'x': c * w, 'y': r * h, 'w': w, 'h': h} for c in range(len(facings[facing]))]
        cols = max(len(f) for f in rows)
        sheet = [[T] * (w * cols) for _ in range(h * len(rows))]
        for r, frames in enumerate(rows):
            for c, f in enumerate(frames):
                for y in range(h):
                    sheet[r * h + y][c * w:(c + 1) * w] = f[y]
        grey_png(sheet, os.path.join(folder, sl + '.png'))
        ox, oy = a['origin']
        hx, hy, hw, hh = a['hitbox']
        animations = {}
        for anim, facings in a['anims'].items():
            sets = {}
            for facing in SETS:
                if facing in facings:
                    sets[facing] = [
                        {'rect': rect, 'origin': {'x': ox, 'y': oy}, 'duration': d}
                        for rect, d in zip(rect_of[id(facings[facing])], a['durations'][anim])
                    ]
            animations[anim] = {'facings': sets}
        write_json(os.path.join(folder, sl + '.json'), {
            'format': 'gcs-sprite', 'version': 1, 'id': 'sp_' + sl, 'name': a['name'],
            'source': f'sprites/{sl}.png', 'layout': 'frames',
            'hitbox': {'x': hx, 'y': hy, 'w': hw, 'h': hh}, 'animations': animations,
        })
        write_json(os.path.join(folder, 'asset.json'), asset_json(
            f'sprites/{cat}/{sl}', a['name'], 'sprite',
            {sl + '.png': f'sprites/{sl}.png', sl + '.json': f'sprites/{sl}.json'},
            a['tags'], a['kind']))


def sprite_sheet(path, scale=4):
    title, label, small = font(28), font(15), font(12)
    kinds = [('character', 'Characters'), ('enemy', 'Enemies'),
             ('object', 'Objects'), ('collectable', 'Collectables'), ('effect', 'Effects')]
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
                        ('Chest', None, 176, 80)]:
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


def walls_sheet(path, scale=2):
    """Each scene template's walls over its background: solid cells crossed, one-way cells
    underlined, ladders marked."""
    bgs = [b for b in bg_art.BACKGROUNDS if len(b['pixels']) == 160]
    per, gap, pad = 3, 24, 16
    cw, ch = 200 * scale, 160 * scale
    rows = (len(bgs) + per - 1) // per
    im = Image.new('RGB', (pad * 2 + per * cw + (per - 1) * gap, 70 + rows * (ch + 50)), PAPER)
    d = ImageDraw.Draw(im)
    d.text((pad, 18), 'Scene templates: the walls (crossed: solid; underlined: one-way; H: ladder)', font=font(24), fill=INK)
    red = (230, 60, 50)
    for i, b in enumerate(bgs):
        x0, y0 = pad + (i % per) * (cw + gap), 70 + (i // per) * (ch + 50)
        d.text((x0, y0), b['name'], font=font(16), fill=INK)
        y0 += 26
        im.paste(lcd(b['pixels'], scale), (x0, y0))
        for cy, row in enumerate(b['collision']):
            for cx, c in enumerate(row):
                x, y = x0 + cx * 8 * scale, y0 + cy * 8 * scale
                s = 8 * scale - 1
                if c == '#':
                    d.line([(x + 2, y + 2), (x + s - 2, y + s - 2)], fill=red, width=2)
                    d.line([(x + s - 2, y + 2), (x + 2, y + s - 2)], fill=red, width=2)
                elif c == '-':
                    d.line([(x, y + 3), (x + s, y + 3)], fill=red, width=3)
                elif c == 'H':
                    d.text((x + 4, y + 1), 'H', font=font(12), fill=red)
    im.save(path)


def write_backgrounds():
    for b in bg_art.BACKGROUNDS:
        sl = slug(b['name'])
        folder = os.path.join(ROOT, 'backgrounds', sl)
        v = {'format': 'gcs-background', 'version': 1, 'id': 'bg_' + sl, 'name': b['name']}
        if b['layers']:
            # Drawn in layers (docs/studio.md, Background layers): each a picture with
            # see-through pixels, and the picture they flatten to as its source.
            grey_png(b['pixels'], os.path.join(folder, sl + '.flat.png'), transparent=False)
            files = {sl + '.flat.png': f'backgrounds/{sl}.flat.png'}
            layers = []
            for name, g in b['layers']:
                lid = 'ly_' + slug(name)
                # Beside the others in the asset's folder; in a project, in the layers' folder.
                to = f'backgrounds/{sl}.layers/{lid}.png'
                grey_png(g, os.path.join(folder, f'{sl}.{lid}.png'), transparent=False)
                files[f'{sl}.{lid}.png'] = to
                layers.append({'id': lid, 'name': name, 'picture': to})
            v['source'] = f'backgrounds/{sl}.flat.png'
            v['layers'] = layers
        else:
            grey_png(b['pixels'], os.path.join(folder, sl + '.png'), transparent=False)
            files = {sl + '.png': f'backgrounds/{sl}.png'}
            v['source'] = f'backgrounds/{sl}.png'
        files[sl + '.json'] = f'backgrounds/{sl}.json'
        write_json(os.path.join(folder, sl + '.json'), v)
        write_json(os.path.join(folder, 'asset.json'), asset_json(f'backgrounds/{sl}', b['name'], 'background', files, b['tags']))
        # Its scene template: the background with its walls painted, nothing else.
        folder = os.path.join(ROOT, 'scenes', sl)
        write_json(os.path.join(folder, sl + '.json'), {
            'format': 'gcs-scene', 'version': 1, 'id': 'sc_' + sl, 'name': b['name'],
            'type': b['scene'], 'world': {'x': 0, 'y': 0}, 'background': 'bg_' + sl,
            'collision': b['collision'],
        })
        a = asset_json(f'scenes/{sl}', b['name'], 'scene', {sl + '.json': f'scenes/{sl}.json'}, b['tags'])
        a['needs'] = [f'backgrounds/{sl}']
        write_json(os.path.join(folder, 'asset.json'), a)
    for set_name, (names, tags) in bg_art.STAMP_SETS.items():
        sl = slug(set_name)
        folder = os.path.join(ROOT, 'stamps', sl)
        files = {}
        said = {}
        for n in names:
            # Its variants side by side after it.
            pics = [bg_art.STAMPS[n]] + bg_art.STAMP_VARIANTS.get(n, [])
            strip = [sum((pic[y] for pic in pics), []) for y in range(len(pics[0]))]
            grey_png(strip, os.path.join(folder, slug(n) + '.png'), transparent=False)
            files[slug(n) + '.png'] = f'stamps/{slug(n)}.png'
            if n in bg_art.STAMP_WALLS:
                said.setdefault(slug(n) + '.png', {})['walls'] = bg_art.STAMP_WALLS[n]
            if len(pics) > 1:
                said.setdefault(slug(n) + '.png', {})['variants'] = len(pics)
        # Its pictures: see-through round their edges.
        for n, (pic, in_set, walls) in bg_art.PICTURES.items():
            if in_set != set_name:
                continue
            grey_png(pic, os.path.join(folder, slug(n) + '.png'), transparent=False)
            files[slug(n) + '.png'] = f'stamps/{slug(n)}.png'
            if walls:
                said[slug(n) + '.png'] = {'walls': walls}
        # Its terrains: see-through where the ground shows.
        for n, (pic, ground, in_set) in bg_art.TERRAINS.items():
            if in_set != set_name:
                continue
            grey_png(pic, os.path.join(folder, slug(n) + '.png'), transparent=False)
            files[slug(n) + '.png'] = f'stamps/{slug(n)}.png'
            said[slug(n) + '.png'] = {'terrain': True, 'ground': slug(ground) + '.png'}
            if n in bg_art.TERRAIN_WALLS:
                said[slug(n) + '.png']['walls'] = bg_art.TERRAIN_WALLS[n]
        a = asset_json(f'stamps/{sl}', set_name, 'stamps', files, tags)
        if said:
            a['stamps'] = said
        write_json(os.path.join(folder, 'asset.json'), a)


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
    for d in ('sprites', 'backgrounds', 'stamps', 'scenes'):
        shutil.rmtree(os.path.join(ROOT, d), ignore_errors=True)
    write_sprites()
    write_backgrounds()
    os.makedirs(os.path.join(ROOT, 'sheet'), exist_ok=True)
    sprite_sheet(os.path.join(ROOT, 'sheet', 'sprites.png'))
    background_sheet(os.path.join(ROOT, 'sheet', 'backgrounds.png'))
    animation_gif(os.path.join(ROOT, 'sheet', 'animations.gif'))
    mock_scenes(os.path.join(ROOT, 'sheet', 'scenes.png'))
    walls_sheet(os.path.join(ROOT, 'sheet', 'walls.png'))
    print(len(sprites_art.ASSETS), 'sprites,', len(bg_art.BACKGROUNDS), 'backgrounds,', len(bg_art.STAMPS), 'stamps')


if __name__ == '__main__':
    main()
