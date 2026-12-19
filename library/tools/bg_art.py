"""The library's backgrounds and stamps.

A background is a map of 8x8 tiles (25 across and 20 down for one screen), tiles
layered where a legend gives several, edges worked out from the neighbours, then
scenery and sprites from sprites_art drawn over it. In tiles '.' is transparent
while layering and the lightest shade at the end.
"""

import random

from px import grid, sym, blank, paste, T
import sprites_art

BACKGROUNDS = []
STAMPS = {}


def tile(name, rows):
    g = grid(rows, name, 8, 8)
    STAMPS[name] = [[0 if v == T else v for v in r] for r in g]
    return g


# ------------------------------------------------------------------ tiles

GRASS = tile('grass', ["........", "........", "..1.....", "........", "......1.", "........", "...1....", "........"])
TUFT = tile('tall grass', ["........", ".1..1...", "..11....", "........", "....1..1", ".....11.", "........", "........"])
FLOWERS = tile('flowers', ["........", "..2.....", ".2#2....", "..2.....", ".....2..", "....2#2.", ".....2..", "........"])
PATH = tile('path', ["11111111", "11121111", "11111111", "11111121", "12111111", "11111111", "11112111", "11111111"])
WATER = tile('water', ["22222222", "22222222", "21112222", "22222222", "22222222", "22222111", "22222222", "22222222"])
FENCE = tile('fence', [".##.....", "#11#....", "#11#####", "#11#1111", "#11#####", "#11#....", "#21#....", ".##....."])
WOOD = tile('wood floor', ["........", "..1111..", "........", "22222222", "........", "111....1", "........", "22222222"])
PAPER = tile('wallpaper', [".1...1..", ".1...1..", ".1...1..", ".1...1..", ".1...1..", ".1...1..", ".1...1..", ".1...1.."])
SKIRT = tile('skirting', [".1...1..", ".1...1..", ".1...1..", ".1...1..", "########", "22222222", "22222222", "########"])
DARK = tile('wall top', ["22222222", "22222222", "22222222", "22222222", "22222222", "22222222", "22222222", "22222222"])
STONE = tile('stone floor', ["11111111", "1.......", "1....2..", "1.......", "1.......", "1..2....", "1.......", "1......."])
BRICK = tile('brick', ["########", "#1111111", "#2222222", "#2222222", "########", "1111#111", "2222#222", "2222#222"])
TOPSTONE = tile('wall top (stone)', ["########", "#2######", "########", "#####2##", "########", "##2#####", "########", "######2#"])
CAVE = tile('cave back', ["........", "...1....", "........", ".......1", "........", ".1......", "........", ".....1.."])
ROCK = tile('rock', ["22222222", "22#22222", "222222#2", "2#222222", "22222222", "22222#22", "22222222", "22#22222"])
ROCKTOP = tile('rock top', ["########", "11211121", "22222222", "22#22222", "22222222", "222222#2", "2#222222", "22222222"])
PLANK = tile('plank', ["########", "11111111", "21122112", "########", "..#..#..", "........", "........", "........"])
LADDER = tile('ladder', [".#....#.", ".#....#.", ".######.", ".#1111#.", ".######.", ".#....#.", ".#....#.", ".#....#."])
SPIKES = tile('spikes', ["........", "........", "..#...#.", ".#1#.#1#", ".#2#.#2#", "#122#122", "#222#222", "########"])
DRIP = tile('stalactites', ["#22#.#2#", ".#2#.#2#", ".#2#..#.", "..#.....", "........", "........", "........", "........"])
CHECK = tile('checked floor', ["....1.1.", ".....1.1", "....1.1.", ".....1.1", "1.1.....", ".1.1....", "1.1.....", ".1.1...."])
CARPET = tile('carpet', ["22222222", "22222222", "22212222", "22121222", "22212222", "22222222", "22222222", "22222222"])
BLOCK = tile('castle wall', ["....1...", "....1...", "....1...", "11111111", "1.......", "1.......", "1.......", "11111111"])
# A house from the outside, as the backgrounds' houses: shingles, the eaves' shadow, planks.
ROOF = tile('roof', ["11111111", "22#22222", "22#22222", "########", "11111111", "222222#2", "222222#2", "########"])
EAVES = tile('eaves', ["11111111", "22#22222", "22#22222", "########", "22222222", "22222222", "11112111", "11112111"])
PLANKS = tile('house wall', ["11112111", "11112111", "11112111", "12112111", "11112111", "11112111", "11112121", "11112111"])
DIRT = tile('dirt', ["22222222", "2#222222", "22222222", "222222#2", "22222222", "2222#222", "22222222", "#2222222"])
DIRT_LEFT = tile('dirt left', ["#2222222", "#2#22222", "#2222222", "#22222#2", "#2222222", "#2222#22", "#2222222", "#2222222"])
DIRT_RIGHT = tile('dirt right', [r[::-1] for r in ["#2222222", "#2#22222", "#2222222", "#22222#2", "#2222222", "#2222#22", "#2222222", "#2222222"]])


def worked_edges(cells, kinds):
    """Edges between kinds of ground: a ragged dirt edge, a shore, a rock face."""
    h, w = len(cells), len(cells[0])

    def kind(x, y):
        if 0 <= x < w and 0 <= y < h:
            return kinds[y][x]
        return None

    out = []
    for y in range(h):
        row = []
        for x in range(w):
            t = [r[:] for r in cells[y][x]]
            k = kinds[y][x]
            nb = {'top': kind(x, y - 1), 'bottom': kind(x, y + 1), 'left': kind(x - 1, y), 'right': kind(x + 1, y)}
            if k == 'path':
                for side, n in nb.items():
                    if n not in ('path', None):
                        for i in range(8):
                            if i % 2 == 0 or i % 3 == 0:
                                px, py = {'top': (i, 0), 'bottom': (i, 7), 'left': (0, i), 'right': (7, i)}[side]
                                t[py][px] = T
            if k == 'water':
                for side, n in nb.items():
                    if n not in ('water', None):
                        for i in range(8):
                            a = {'top': [(i, 0), (i, 1)], 'bottom': [(i, 7), (i, 6)],
                                 'left': [(0, i), (1, i)], 'right': [(7, i), (6, i)]}[side]
                            t[a[0][1]][a[0][0]] = 3
                            t[a[1][1]][a[1][0]] = 1 if i % 3 else 2
            if k == 'rock':
                if nb['top'] not in ('rock', None):
                    t = [r[:] for r in ROCKTOP]
                if nb['left'] not in ('rock', None):
                    for i in range(8):
                        t[i][0] = 3
                if nb['right'] not in ('rock', None):
                    for i in range(8):
                        t[i][7] = 3
                if nb['bottom'] not in ('rock', None):
                    t[7] = [3] * 8
            if k == 'carpet':
                for side in ('left', 'right'):
                    if nb[side] != 'carpet':
                        c0, c1 = (0, 1) if side == 'left' else (7, 6)
                        for i in range(8):
                            t[i][c0] = 3
                            t[i][c1] = 1
            row.append(t)
        out.append(row)
    return out


# The layers of the background being drawn (phase 29): the ground alone, the tile map
# (what it adds over the ground is the middle layer) and what is placed over the map.
GROUND = None
BASE = None
SCENERY = None


def tilemap(rows, legend, name, ground=None):
    """legend: char -> (kind, [tiles bottom first]). With `ground` (a legend char), the map
    of the ground alone is kept too, each cell of another kind made that one, and what is
    drawn after it is kept apart: the background's layers."""
    global GROUND, BASE, SCENERY
    img, kinds = _tilemap(rows, legend, name)
    if ground:
        gk = legend[ground][0]
        alone = [''.join(c if legend[c][0] == gk else ground for c in r) for r in rows]
        GROUND = [[0 if v == T else v for v in r] for r in _tilemap(alone, legend, name)[0]]
        BASE = [[0 if v == T else v for v in r] for r in img]
        SCENERY = blank(len(img[0]), len(img))
    return img, kinds


def begin_layers(img):
    """What is drawn so far is the ground; what is drawn after it, the scenery."""
    global GROUND, BASE, SCENERY
    GROUND = [r[:] for r in img]
    BASE = [r[:] for r in img]
    SCENERY = blank(len(img[0]), len(img))


def under(img, x, y, v, ground=False):
    """A pixel of the map (or, with `ground`, of the ground) set after it was drawn."""
    img[y][x] = v
    if BASE is not None:
        BASE[y][x] = v
    if ground and GROUND is not None:
        GROUND[y][x] = v


def place(img, g, x, y):
    """Scenery drawn at x, y: on the picture and its scenery layer."""
    paste(img, g, x, y)
    if SCENERY is not None:
        paste(SCENERY, g, x, y)


def _tilemap(rows, legend, name):
    h = len(rows)
    w = len(rows[0])
    for i, r in enumerate(rows):
        if len(r) != w:
            raise ValueError(f'{name}: map row {i} is {len(r)} wide, not {w}')
    cells, kinds = [], []
    for r in rows:
        crow, krow = [], []
        for c in r:
            kind, layers = legend[c]
            t = blank(8, 8)
            for l in layers:
                paste(t, l, 0, 0)
            crow.append(t)
            krow.append(kind)
        cells.append(crow)
        kinds.append(krow)
    cells = worked_edges(cells, kinds)
    img = blank(w * 8, h * 8)
    for y in range(h):
        for x in range(w):
            paste(img, cells[y][x], x * 8, y * 8)
    return img, kinds


def sprite(name, anim=None, frame=0):
    for a in sprites_art.ASSETS:
        if a['name'] == name:
            an = a['anims'][anim] if anim else next(iter(a['anims'].values()))
            return next(iter(an.values()))[frame]
    raise KeyError(name)


# What blocks, for the scene templates: kinds of ground, and the footprints of what is
# placed on the picture (a sprite's hitbox, or a rectangle given for scenery).
CELL = {'wall': '#', 'water': '#', 'rock': '#', 'fence': '#', 'plank': '-', 'ladder': 'H'}
SOLID = []


def solid(x, y, w, h):
    SOLID.append((x, y, w, h))


def put(img, name, x, y, blocks=True):
    """A library sprite drawn at x, y (its top left); its hitbox blocks unless told not to."""
    a = next(a for a in sprites_art.ASSETS if a['name'] == name)
    place(img, sprite(name), x, y)
    if blocks:
        (ox, oy), (hx, hy, hw, hh) = a['origin'], a['hitbox']
        solid(x + ox + hx, y + oy + hy, hw, hh)


def layers_of(img, names):
    """The background's layers (name, pixels with T see-through), bottom first, flattening
    to `img`; None when it was drawn as one picture."""
    global GROUND, BASE, SCENERY
    if GROUND is None:
        return None
    h, w = len(img), len(img[0])
    middle = [[BASE[y][x] if BASE[y][x] != GROUND[y][x] else T for x in range(w)] for y in range(h)]
    top = [r[:] for r in SCENERY]
    # Whatever else was drawn over the map goes on top, so the stack is the picture.
    for y in range(h):
        for x in range(w):
            seen = top[y][x] if top[y][x] != T else BASE[y][x]
            if seen != img[y][x]:
                top[y][x] = img[y][x]
    out = [(names[0], GROUND)]
    if any(v != T for r in middle for v in r):
        out.append((names[1], middle))
    if any(v != T for r in top for v in r):
        out.append((names[2], top))
    GROUND = BASE = SCENERY = None
    return out


def finish(name, img, tags, kinds=None, scene='topdown', layers=('Ground', 'Paths', 'Scenery')):
    img = [[0 if v == T else v for v in r] for r in img]
    stack = layers_of(img, layers)
    rows, cols = len(img) // 8, len(img[0]) // 8
    grid = [[CELL.get(kinds[y][x], '.') if kinds else '.' for x in range(cols)] for y in range(rows)]
    for (x, y, w, h) in SOLID:
        for cy in range(rows):
            for cx in range(cols):
                ox = min(x + w, cx * 8 + 8) - max(x, cx * 8)
                oy = min(y + h, cy * 8 + 8) - max(y, cy * 8)
                if ox >= 3 and oy >= 3:
                    grid[cy][cx] = '#'
    SOLID.clear()
    BACKGROUNDS.append({'name': name, 'pixels': img, 'tags': tags, 'scene': scene,
                        'collision': [''.join(r) for r in grid], 'layers': stack})


# ---------------------------------------------------------------- scenery


class Canvas:
    def __init__(self, w, h):
        self.g = blank(w, h)
        self.w, self.h = w, h

    def rect(self, x, y, w, h, pen):
        for j in range(y, y + h):
            for i in range(x, x + w):
                if 0 <= i < self.w and 0 <= j < self.h:
                    self.g[j][i] = pen

    def box(self, x, y, w, h, fill, line=3):
        self.rect(x, y, w, h, line)
        self.rect(x + 1, y + 1, w - 2, h - 2, fill)

    def set(self, x, y, pen):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.g[y][x] = pen


def house(w=56, roof=30, wall=22):
    c = Canvas(w, roof + wall)
    # Roof: courses of shingles, staggered.
    c.box(0, 0, w, roof + 1, 2)
    for j in range(1, roof):
        course = (j - 1) // 4
        r = (j - 1) % 4
        for i in range(1, w - 1):
            if r == 0:
                c.set(i, j, 1)
            elif r == 3:
                c.set(i, j, 3 if (i + course * 3) % 6 else 2)
            elif (i + course * 3) % 6 == 0:
                c.set(i, j, 3)
    c.rect(0, roof, w, 1, 3)
    # Wall: planks, a door and two windows.
    c.box(2, roof, w - 4, wall, 1)
    for i in range(4, w - 4, 4):
        c.rect(i, roof + 1, 1, wall - 2, 2 if i % 8 else 1)
    c.rect(3, roof + 1, w - 6, 2, 2)
    dx = w // 2 - 6
    c.box(dx, roof + wall - 17, 12, 17, 2)
    c.rect(dx + 2, roof + wall - 15, 8, 15, 2)
    c.rect(dx + 6, roof + wall - 15, 1, 15, 3)
    c.set(dx + 8, roof + wall - 8, 1)
    for wx in (6, w - 18):
        c.box(wx, roof + 6, 12, 10, 2)
        c.rect(wx + 1, roof + 1 + 6, 10, 3, 1)
        c.rect(wx + 6, roof + 7, 1, 8, 3)
        c.rect(wx + 1, roof + 11, 10, 1, 3)
    return c.g


def well():
    c = Canvas(24, 24)
    for y in range(24):
        for x in range(24):
            d = ((x - 11.5) ** 2 + (y - 11.5) ** 2) ** 0.5
            if d <= 11.5:
                pen = 3 if d > 10.5 else 1 if d > 7 else 3 if d > 6 else 2
                if 7 < d <= 10.5 and (int((x - 11.5) * 0.9 + 40) // 3 + int(y // 3)) % 3 == 0:
                    pen = 2
                if d <= 6 and (x + y) % 5 == 0:
                    pen = 3
                c.set(x, y, pen)
    for x, y in [(9, 9), (10, 9), (13, 14)]:
        c.set(x, y, 1)
    return c.g


def bed():
    return grid([
        "################", "#11111111111111#", "#1############1#", "#1#2222222222#1#",
        "#1#2222222222#1#", "#1############1#", "#11111111111111#", "################",
        "#22222222222222#", "#21212121212121#", "#22222222222222#", "#21212121212121#",
        "#22222222222222#", "#21212121212121#", "#22222222222222#", "#21212121212121#",
        "#22222222222222#", "#21212121212121#", "#22222222222222#", "################",
        "#2############2#", "#2#..........#2#", "###..........###", "................",
    ], 'bed')


def shelf():
    c = Canvas(16, 24)
    c.box(0, 0, 16, 24, 2)
    for y in (1, 8, 15):
        c.rect(1, y + 6, 14, 1, 3)
        x = 2
        for i, (bw, bh, pen) in enumerate([(2, 6, 1), (1, 5, 3), (2, 6, 1), (2, 4, 2), (1, 6, 3), (2, 5, 1), (2, 6, 1)]):
            if x + bw > 14:
                break
            bh = bh - (y % 3)
            c.rect(x, y + 6 - bh, bw, bh, pen if (i + y) % 2 else (1 if pen != 1 else 2))
            x += bw
    c.rect(1, 22, 14, 1, 3)
    return c.g


def window16():
    return grid([
        "################", "#22222222222222#", "#2############2#", "#2#....#.....#2#",
        "#2#.1..#.....#2#", "#2#..1.#.....#2#", "#2#....#..1..#2#", "#2######...1.#2#",
        "#2#....######.#2#"[:16], "#2#..1.#.....#2#", "#2#....#.....#2#", "#2#....#.....#2#",
        "#2############2#", "#22222222222222#", "################", "................",
    ], 'window')


def fireplace():
    c = Canvas(32, 24)
    c.box(0, 0, 32, 24, 1)
    for j in range(1, 23, 4):
        for i in range(1, 31):
            if (i + (j // 4) * 4) % 8 == 0:
                c.rect(i, j, 1, 3, 2)
        c.rect(1, j + 3, 30, 1, 2)
    c.box(0, 0, 32, 4, 2)
    c.box(8, 8, 16, 16, 3)
    for i, h in enumerate([3, 6, 8, 5, 7, 4, 2]):
        c.rect(10 + i * 2, 22 - h, 2, h, 2 if i % 2 else 1)
    c.rect(9, 22, 14, 1, 2)
    return c.g


def pillar(h):
    shade = [3, 1, 0, 0, 1, 1, 1, 2, 2, 2, 1, 2, 2, 2, 2, 3]
    c = Canvas(16, h)
    for y in range(h):
        for x in range(16):
            c.set(x, y, shade[x] if x not in (0, 15) else 3)
    c.box(0, 0, 16, 5, 2)
    c.rect(1, 1, 14, 1, 1)
    c.box(0, h - 5, 16, 5, 2)
    c.rect(1, h - 4, 14, 1, 1)
    return c.g


def banner():
    rows = [
        "################", "#22222222222222#", "################", ".#222222222222#.",
        ".#222222222222#.", ".#222211112222#.", ".#222111111222#.", ".#221112211122#.",
        ".#221122221122#.", ".#221112211122#.", ".#222111111222#.", ".#222211112222#.",
        ".#222222222222#.", ".#222222222222#.", ".#222222222222#.", ".#222222222222#.",
        ".#222222222222#.", ".#22222##22222#.", ".#2222#..#2222#.", ".#222#....#222#.",
        ".#22#......#22#.", ".#2#........#2#.", ".##..........##.", "................",
    ]
    return grid(rows, 'banner')


def arch_window():
    rows = [
        ".....######.....", "...##222222##...", "..#22######22#..", ".#22#......#22#.",
        ".#2#...#....#2#.", "#22#...#....#22#", "#2#....#.....#2#", "#2#....#.....#2#",
        "#2#.1..#.....#2#", "#2#..1.#.....#2#", "#2#....#.....#2#", "#2############2#",
        "#2#....#.....#2#", "#2#....#..1..#2#", "#2#....#...1.#2#", "#2#....#.....#2#",
        "#2#....#.....#2#", "#2#....#.....#2#", "#2############2#", "#22222222222222#",
        "################", "................", "................", "................",
    ]
    return grid([r[:16] for r in rows], 'arch window')


def throne():
    c = Canvas(32, 36)
    c.box(7, 2, 18, 24, 2)
    c.box(10, 5, 12, 16, 1)
    c.box(13, 0, 6, 4, 1)
    c.set(15, 1, 2)
    c.set(16, 1, 2)
    for x in (13, 15, 17):
        c.rect(x + 1, 9, 1, 8, 2)
    c.box(3, 14, 6, 14, 2)
    c.box(23, 14, 6, 14, 2)
    c.rect(4, 15, 4, 1, 1)
    c.rect(24, 15, 4, 1, 1)
    c.box(6, 20, 20, 6, 1)
    c.box(5, 25, 22, 6, 2)
    c.rect(6, 26, 20, 1, 1)
    c.rect(6, 31, 3, 4, 3)
    c.rect(23, 31, 3, 4, 3)
    return c.g


def rug(w, h):
    c = Canvas(w, h)
    c.box(0, 0, w, h, 2)
    c.box(2, 2, w - 4, h - 4, 1)
    c.box(4, 4, w - 8, h - 8, 2)
    for y in range(5, h - 5):
        for x in range(5, w - 5):
            if (x + y) % 4 == 0:
                c.set(x, y, 1)
    return c.g


# ------------------------------------------------------------ backgrounds

OUT = {
    '.': ('grass', [GRASS]), ',': ('grass', [TUFT]), '*': ('grass', [FLOWERS]),
    '=': ('path', [PATH]), '~': ('water', [WATER]), '|': ('fence', [GRASS, FENCE]),
}

# 1. A grass field: open ground, a pond, a road.
img, kinds = tilemap([
    ",,....,....,......,..,...",
    ".........*.........,.....",
    "..,..................*...",
    "......,.....~~~~.....,...",
    ".*.........~~~~~~~.......",
    "...........~~~~~~~~......",
    "....,.......~~~~~~...,...",
    ".............~~~~........",
    "..,......................",
    "=========================",
    "=========================",
    "....,...........,........",
    "..*............*.........",
    "........,..........,.....",
    ".,.................*.....",
    ".....*.......,...........",
    "..........,..............",
    "...,..............,......",
    "........*..........,.....",
    ".,..........,............",
], OUT, 'field', ground='.')
for name, x, y in [('Tree', 4, 8), ('Tree', 160, 2), ('Rock', 64, 40), ('Bush', 172, 50),
                   ('Bush', 20, 100), ('Rock', 120, 120), ('Tree', 150, 112), ('Bush', 60, 132),
                   ('Sign', 40, 56)]:
    put(img, name, x, y)
finish('Grass field', img, ['top-down', 'outdoors'], kinds, layers=('Grass', 'Path and pond', 'Trees and rocks'))

# 2. A forest path: trees all round, a path winding through.
img, kinds = tilemap([
    ".........,.==............",
    "..,........==.....,......",
    "...........==............",
    "......,....===...........",
    "............===....,.....",
    "..*..........===.........",
    "..............==.........",
    "........,.....==....*....",
    ".............===.........",
    "............===..........",
    "...........===.....,.....",
    "..,.......===............",
    "..........==.............",
    "......*...==.......,.....",
    "..........===............",
    "...........===...........",
    "....,.......===....*.....",
    ".............==..........",
    ".............==.....,....",
    "..,..........==..........",
], OUT, 'forest', ground='.')
trees = [(-12, -10), (14, 8), (-8, 40), (30, 70), (-12, 96), (16, 128), (-6, 150),
         (52, -14), (60, 100), (150, -12), (176, 14), (130, 30), (180, 58), (150, 84),
         (186, 104), (140, 128), (176, 148), (40, 150)]
for x, y in sorted(trees, key=lambda t: t[1]):
    put(img, 'Tree', x, y)
for name, x, y in [('Bush', 66, 60), ('Rock', 132, 70), ('Bush', 120, 112), ('Rock', 52, 132), ('Bush', 104, 4)]:
    put(img, name, x, y)
finish('Forest path', img, ['top-down', 'outdoors', 'forest'], kinds, layers=('Grass', 'Path', 'Trees'))

# 3. A village: two houses, a well, fences and a square.
img, kinds = tilemap([
    ".........,...............",
    "...,.....................",
    ".........................",
    "..........,..............",
    ".........................",
    "........................,",
    ".,.......................",
    ".........................",
    ".....==.............==...",
    ".....==.............==...",
    "=========================",
    "=========================",
    "..*......=======.........",
    "........=========....*...",
    "........=========........",
    "..,.....=========........",
    "...........===...........",
    "|||||||||..===...||||||||",
    "...........===...........",
    "...,.......===........,..",
], OUT, 'village', ground='.')
place(img, house(), 16, 8)
place(img, house(), 136, 8)
place(img, well(), 88, 102)
solid(16, 8, 56, 52)
solid(136, 8, 56, 52)
solid(90, 104, 20, 20)
for name, x, y in [('Tree', 84, -8), ('Bush', 0, 44), ('Barrel', 76, 44), ('Crate', 118, 44),
                   ('Barrel', 184, 62), ('Sign', 120, 128), ('Tree', -10, 112), ('Tree', 178, 112),
                   ('Bush', 40, 104), ('Bush', 150, 100)]:
    put(img, name, x, y)
finish('Village', img, ['top-down', 'town'], kinds, layers=('Grass', 'Paths and fences', 'Houses and trees'))

# 4. A house inside.
IN = {
    '#': ('wall', [DARK]), 'w': ('wall', [PAPER]), 's': ('wall', [SKIRT]), '.': ('floor', [WOOD]),
}
img, kinds = tilemap([
    "#########################",
    "#wwwwwwwwwwwwwwwwwwwwwww#",
    "#wwwwwwwwwwwwwwwwwwwwwww#",
    "#wwwwwwwwwwwwwwwwwwwwwww#",
    "#sssssssssssssssssssssss#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "#.......................#",
    "##########....###########",
], IN, 'house', ground='.')
# The boards' ends, staggered as a floor is laid.
_r = random.Random(5)
for top in range(40, 152, 4):
    x = _r.randrange(0, 40)
    while x < 200:
        if 8 <= x < 192:
            for y in range(top, top + 3):
                under(img, x, y, 2, ground=True)
        x += _r.randrange(36, 64)
place(img, window16(), 40, 14)
place(img, window16(), 144, 14)
place(img, fireplace(), 84, 16)
place(img, shelf(), 14, 18)
place(img, shelf(), 172, 18)
place(img, bed(), 14, 52)
solid(14, 32, 16, 10)
solid(172, 32, 16, 10)
solid(14, 52, 16, 22)
place(img, rug(64, 40), 68, 88)
put(img, 'Table', 84, 54)
put(img, 'Barrel', 172, 132)
put(img, 'Crate', 154, 132)
put(img, 'Chest', 14, 132)
for y in range(152, 160):
    for x in range(80, 112):
        if y > 156:
            under(img, x, y, 3)
finish('House inside', img, ['top-down', 'indoors', 'town'], kinds, layers=('Floor', 'Walls', 'Furniture'))

# 5. A dungeon room.
DG = {
    '#': ('wall', [TOPSTONE]), 'b': ('wall', [BRICK]), '.': ('floor', [STONE]),
}
img, kinds = tilemap([
    "#########################",
    "#########################",
    "##bbbbbbbbb...bbbbbbbbb##",
    "##bbbbbbbbb...bbbbbbbbb##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "........................."[:25],
    ".........................",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "##.....................##",
    "#########################",
    "#########################",
], DG, 'dungeon', ground='.')
for x in (96, 104, 112):
    for y in range(16, 32):
        for i in range(8):
            under(img, x + i, y, 3)
put(img, 'Torch', 72, 14)
put(img, 'Torch', 124, 14)
put(img, 'Torch', 40, 14)
put(img, 'Torch', 156, 14)
for x, y in [(40, 52), (144, 52), (40, 112), (144, 112)]:
    place(img, pillar(28), x, y - 12)
    solid(x + 1, y + 2, 14, 14)
put(img, 'Chest', 92, 120)
put(img, 'Switch', 92, 64, blocks=False)
put(img, 'Rock', 160, 132)
finish('Dungeon room', img, ['top-down', 'dungeon'], kinds, layers=('Floor', 'Walls', 'Torches and pillars'))

# 6. A cave for platformers.
CV = {
    '.': ('air', [CAVE]), 'R': ('rock', [ROCK]), '-': ('plank', [CAVE, PLANK]),
    'H': ('ladder', [CAVE, LADDER]), '^': ('air', [CAVE, SPIKES]), 'v': ('air', [CAVE, DRIP]),
}
img, kinds = tilemap([
    "RRRRRRRRRRRRRRRRRRRRRRRRR",
    "RRRRRRRRRRRRRRRRRRRRRRRRR",
    "RRRRvvRRRRRRRvRRRRRvvRRRR",
    "RR.......RRRv.....v...RRR",
    "RR.........v...........RR",
    "R......................RR",
    "R.....................H..",
    "R....-----......RRRRRRRRR",
    "R...............RRRRRRRRR",
    "R.....................RRR",
    "R.........----.........RR",
    "RRRRR..................RR",
    "RRRRRR.................RR",
    "RRRRRRR....H......------.",
    "...........H.............",
    "...........H.............",
    "RRRRRR.....H.....RRRRRRRR",
    "RRRRRRR^^^^RRRRRRRRRRRRRR",
    "RRRRRRRRRRRRRRRRRRRRRRRRR",
    "RRRRRRRRRRRRRRRRRRRRRRRRR",
], CV, 'cave', ground='.')
for y in range(48, 56):
    for x in range(176, 184):
        pass
put(img, 'Crate', 144, 112)
put(img, 'Rock', 30, 72)
finish('Cave', img, ['platformer', 'cave'], kinds, scene='platformer', layers=('Cave', 'Rock and ledges', 'Crates and rocks'))

# 7. A castle hall: a carpet to a throne between pillars.
CS = {
    '#': ('wall', [TOPSTONE]), 'b': ('wall', [BLOCK]), '.': ('floor', [CHECK]), 'c': ('carpet', [CARPET]),
}
img, kinds = tilemap([
    "#########################",
    "bbbbbbbbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbbbbbbbbbbbbbbb",
    "bbbbbbbbbbbbbbbbbbbbbbbbb",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
    "..........ccccc..........",
], CS, 'castle', ground='.')
place(img, throne(), 84, 4)
solid(86, 20, 28, 20)
for x in (36, 148):
    place(img, banner(), x, 10)
for x in (4, 180):
    place(img, arch_window(), x, 10)
for x, y in [(52, 50), (132, 50), (52, 110), (132, 110)]:
    place(img, pillar(44), x, y - 20)
    solid(x + 1, y + 8, 14, 16)
put(img, 'Torch', 70, 14)
put(img, 'Torch', 122, 14)
finish('Castle hall', img, ['top-down', 'castle'], kinds, layers=('Floor', 'Walls and carpet', 'Throne and pillars'))

# 8. A starfield for shmups, two screens tall, to scroll.
rnd = random.Random(23)
c = Canvas(200, 320)
c.rect(0, 0, 200, 320, 3)
for _ in range(260):
    x, y = rnd.randrange(200), rnd.randrange(320)
    c.set(x, y, rnd.choice([2, 2, 2, 1, 1, 0]))
for _ in range(14):
    x, y = rnd.randrange(4, 196), rnd.randrange(4, 316)
    c.set(x, y, 0)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        c.set(x + dx, y + dy, 1)
begin_layers(c.g)
# A ringed planet and a small moon.
cx, cy, r = 140, 90, 26
for y in range(cy - r, cy + r + 1):
    for x in range(cx - r, cx + r + 1):
        d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
        if d <= r:
            lit = (x - cx) * -0.6 + (y - cy) * -0.8
            band = (y - cy + 40) // 7 % 2
            pen = 1 if lit > 8 else 2
            if lit > 8 and band:
                pen = 0 if lit > 18 else 1
            if lit < -12:
                pen = 3 if (x + y) % 2 else 2
            if d > r - 1:
                pen = 2
            c.set(x, y, pen)
import math
for i in range(720):
    a = i * math.pi / 360
    for rr, pen in ((44, 1), (40, 2)):
        x = cx + rr * math.cos(a)
        y = cy + rr * 0.22 * math.sin(a) + (x - cx) * 0.3
        xi, yi = int(round(x)), int(round(y))
        inside = (xi - cx) ** 2 + (yi - cy) ** 2 <= r * r
        if math.sin(a) > 0 or not inside:
            c.set(xi, yi, pen)
mx, my, mr = 40, 230, 9
for y in range(my - mr, my + mr + 1):
    for x in range(mx - mr, mx + mr + 1):
        if (x - mx) ** 2 + (y - my) ** 2 <= mr * mr:
            c.set(x, y, 1 if (x - mx) + (y - my) < 2 else 2)
for x, y in [(37, 226), (43, 233), (36, 235)]:
    c.set(x, y, 2)
finish('Starfield', c.g, ['shmup', 'space'], scene='shmup', layers=('Stars', '', 'Planet and moon'))

# Picture stamps: bigger than a tile or see-through round their edges ('.'), each with its
# set and its walls (a row of cells per 8 pixels; None: none).
PICTURES = {}


def picture(name, rows, in_set, walls=None):
    g = grid(rows, name)
    assert len(g) % 8 == 0 and len(g[0]) % 8 == 0, f'{name}: a multiple of 8 pixels'
    if walls:
        assert len(walls) == len(g) // 8 and all(len(r) == len(g[0]) // 8 for r in walls), f'{name}: a wall a cell'
    PICTURES[name] = (g, in_set, walls)


picture('small tree', sym([
    "....####", "..##1111", ".#111111", ".#112111", "#1111111", "#1211111", "#1111121", "#1111111",
    "#2111211", ".#211111", ".#222112", "..##2222", "....##22", "......#2", "......#2", "......##",
]), 'Outdoors', ["..", "##"])
picture('big tree', sym([
    "........####", "......##1111", ".....#111111", "....#1111211", "...#11112111", "..#111111111",
    "..#112111111", ".#1111111121", ".#1111211111", ".#1211111111", ".#1111111211", ".#2111111111",
    ".#2211121111", "..#211111112", "..#222111122", "...#22222222", "....##222222", "......####22",
    "..........#2", "..........#2", "..........#2", "........###2", "........#22#", "........####",
]), 'Outdoors', ["...", "...", ".#."])
picture('small bush', ["........", "..####..", ".#1111#.", "#112111#", "#111121#", "#211111#", ".#2222#.", "..####.."], 'Outdoors', ["#"])
picture('boulder', [
    "....########....", "..##11111111##..", ".#111111111112#.", ".#112111111122#.",
    "#11111111111122#", "#11111121111222#", "#11111111112222#", "#21111111112222#",
    "#22111111122222#", "#22211111222222#", "#22222222222222#", ".#222222222222#.",
    "..############..", "................", "................", "................",
], 'Outdoors', ["##", "##"])
picture('pebbles', ["........", ".##.....", "#12#....", ".##..##.", "....#12#", "..#..##.", ".#2#....", "..#....."], 'Outdoors')
picture('door', ["11############11"] + ["11#2222#22222#11"] * 7 + ["11#2222#22122#11"] + ["11#2222#22222#11"] * 6 + ["11############11"], 'Houses')
picture('window', [
    "1111211111112111", "1111211111112111", "1111211111112111", "11############11",
    "11#1111#11111#11", "11#1222#12222#11", "11#2222#22222#11", "11############11",
    "11#1222#12222#11", "11#2222#22222#11", "11#2222#22222#11", "11############11",
    "1##############1", "1111211111112111", "1111211111112111", "1111211111112111",
], 'Houses', ["##", "##"])
# A platformer's ground: grass on dirt, with ends; a floating grass ledge and a rope bridge
# to stand on from above.
picture('grass top', ["........", "..#...#.", ".#1#.#1#", "#111#111", "11111111", "21212121", "22222222", "22#22222"], 'Platformer', ["#"])
picture('grass top left', ["........", "......#.", "..##.#1#", ".#11#111", "#1111111", "#1212121", "#2222222", "#2#22222"], 'Platformer', ["#"])
picture('grass top right', [r[::-1] for r in ["........", "......#.", "..##.#1#", ".#11#111", "#1111111", "#1212121", "#2222222", "#2#22222"]], 'Platformer', ["#"])
picture('ledge', ["........", "..#...#.", ".#1#.#1#", "#111#111", "11111111", "21212121", "########", "........"], 'Platformer', ["-"])
picture('ledge left', ["........", "......#.", "..##.#1#", ".#11#111", "#1111111", "#1212121", ".#######", "........"], 'Platformer', ["-"])
picture('ledge right', [r[::-1] for r in ["........", "......#.", "..##.#1#", ".#11#111", "#1111111", "#1212121", ".#######", "........"]], 'Platformer', ["-"])
picture('bridge', ["........", "........", "........", "########", "1#21#21#", "########", "..#...#.", "........"], 'Platformer', ["-"])

# The stamps in sets, as the library offers them: each set one asset.
STAMP_SETS = {
    'Outdoors': (['grass', 'tall grass', 'flowers', 'path', 'water', 'fence'], ['top-down', 'outdoors']),
    'Houses': (['roof', 'eaves', 'house wall'], ['top-down', 'town']),
    'Platformer': (['dirt', 'dirt left', 'dirt right'], ['platformer', 'outdoors']),
    'Indoors': (['wood floor', 'wallpaper', 'skirting', 'wall top'], ['top-down', 'indoors', 'town']),
    'Dungeon': (['stone floor', 'brick', 'wall top (stone)'], ['top-down', 'dungeon']),
    'Cave': (['cave back', 'rock', 'rock top', 'plank', 'ladder', 'spikes', 'stalactites'], ['platformer', 'cave']),
    'Castle': (['checked floor', 'carpet', 'castle wall'], ['top-down', 'castle']),
}
assert sorted(n for ns, _ in STAMP_SETS.values() for n in ns) == sorted(STAMPS), 'every stamp in one set'

# The walls a stamp brings when it's stamped in a scene's background: a row of cells per 8
# pixels, as a scene's collision writes them (# solid, - one-way, H ladder). Floors, grass
# and decoration bring none.
STAMP_WALLS = {
    'water': ['#'], 'fence': ['#'],
    'wallpaper': ['#'], 'skirting': ['#'], 'wall top': ['#'],
    'brick': ['#'], 'wall top (stone)': ['#'],
    'rock': ['#'], 'rock top': ['#'], 'plank': ['-'], 'ladder': ['H'],
    'castle wall': ['#'],
    'roof': ['#'], 'eaves': ['#'], 'house wall': ['#'], 'dirt': ['#'], 'dirt left': ['#'], 'dirt right': ['#'],
}
assert all(s in STAMP_SETS for _, s, _ in PICTURES.values()), "a picture's set is one of the sets"
assert set(STAMP_WALLS) <= set(STAMPS)

# Variants: more pictures of a stamp, side by side after its own in its PNG, so a field
# painted with it doesn't look tiled (each stamp painted is one of them, by place).
STAMP_VARIANTS = {
    'grass': [
        ["........", ".....1..", "........", ".1......", "........", "......1.", "........", "..1....."],
        ["........", "........", "....1...", "........", ".1....1.", "........", "........", "....1..."],
    ],
    'tall grass': [
        ["........", "....1..1", ".....11.", "........", ".1..1...", "..11....", "........", "........"],
        ["........", "........", "..1..1..", "...11...", "........", "......1.", "1....11.", "........"],
    ],
    'flowers': [
        ["........", "......2.", ".....2#2", "......2.", "..2.....", ".2#2....", "..2.....", "........"],
        ["........", "...2....", "..2#2...", "...2....", "........", "........", "......2.", "........"],
    ],
    'path': [
        ["11111111", "11111111", "11211111", "11111111", "11111211", "11111111", "12111111", "11111111"],
        ["11111111", "11111211", "11111111", "12111111", "11111111", "11112111", "11111111", "11111111"],
    ],
    'cave back': [
        ["........", "........", ".....1..", "........", "1.......", "........", "...1....", "........"],
    ],
}
STAMP_VARIANTS = {n: [[[0 if v == T else v for v in r] for r in grid(rows, n, 8, 8)] for rows in vs] for n, vs in STAMP_VARIANTS.items()}
assert set(STAMP_VARIANTS) <= set(STAMPS)

# Terrains: paths, water and rock painted with the editor's terrain brush. Each is a sheet
# of 5 by 3 cells of 8 pixels: on the left a 3x3 patch of it (the outer corners, the edges,
# the middle), on the right, in the top two rows, 2x2 cells of it round a hole (the inner
# corners). The editor draws every cell painted as four quarters taken from the sheet by
# the cells beside it, so a patch's edge must sit the same distance in from a cell's side
# everywhere: TERRAIN_REACH pixels of the ground show inside a terrain's edge cells, and
# the patch is that far in from the 3x3 block's sides, the hole that far round its middle.
# They're made from a shape, not drawn pixel by pixel, so the pieces always line up: the
# inside is a stamp's pattern, the rim drawn by `edge` (ring 0 the outermost pixel; `up`
# where the ground is above), '.' see-through for the ground (the terrain's ground stamp).
TERRAIN_REACH = 1


def terrain_sheet(fill, edge, n=8, reach=TERRAIN_REACH, round_by=2):
    w, h = 5 * n, 3 * n
    inside = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            if x < 3 * n:
                lo, hi = reach, 3 * n - reach - 1
                cx = lo + round_by if x < lo + round_by else hi - round_by if x > hi - round_by else x
                cy = lo + round_by if y < lo + round_by else hi - round_by if y > hi - round_by else y
                inside[y][x] = lo <= x <= hi and lo <= y <= hi and (x - cx) ** 2 + (y - cy) ** 2 <= round_by ** 2 + 1
            elif y < 2 * n:
                hx = x - 3 * n
                inside[y][x] = not (n - reach <= hx < n + reach and n - reach <= y < n + reach)

    def ground_at(x, y, patch):
        if patch:
            return not (0 <= x < 3 * n and 0 <= y < 3 * n) or not inside[y][x]
        # Round the hole the terrain goes on past the block's sides.
        return 3 * n <= x < 5 * n and 0 <= y < 2 * n and not inside[y][x]

    out = [[T] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            patch = x < 3 * n
            if not inside[y][x]:
                continue
            ring = next((k for k in range(3) if any(ground_at(x + dx, y + dy, patch) for dx in range(-k - 1, k + 2) for dy in range(-k - 1, k + 2) if max(abs(dx), abs(dy)) == k + 1)), None)
            up = any(ground_at(x, y - k, patch) for k in range(1, 4))
            v = edge(x % n, y % n, ring, up) if ring is not None else None
            out[y][x] = fill[y % n][x % n] if v is None else v
    return out


def _path_edge(x, y, ring, up):
    # Ragged, as the backgrounds' paths are.
    return (T if (x + y) % 3 == 0 else 1) if ring == 0 else None


def _pond_edge(x, y, ring, up):
    # A dark shore, then a light bank.
    return 3 if ring == 0 else (1 if (x + 2 * y) % 3 else 2) if ring == 1 else None


def _rock_edge(x, y, ring, up):
    # Outlined, lit along its top.
    return 3 if ring == 0 else (2 if (x + y) % 4 == 1 else 1) if ring == 1 and up else None


def _cobble_edge(x, y, ring, up):
    # Kerb stones, dark where they meet the grass.
    return 2 if ring == 0 else None


def _hedge_edge(x, y, ring, up):
    # Leaves outlined, the top lit.
    if ring == 0:
        return T if (x * 3 + y) % 5 == 0 else 3
    return (1 if (x + y) % 2 else 2) if ring == 1 and up else None


def _field_edge(x, y, ring, up):
    # A grassy border round the ploughed rows.
    return 2 if ring == 0 else None


def _pit_edge(x, y, ring, up):
    # A dark rim; below the top edge, the far wall's stones going down into the dark.
    if ring == 0:
        return 3
    if up and ring == 1:
        return 3 if x % 4 == 0 else 1
    if up and ring == 2:
        return 3 if x % 4 == 2 else 2
    return None


def _rug_edge(x, y, ring, up):
    # A fringe, then a dark border.
    return (2 if (x + y) % 2 else T) if ring == 0 else 3 if ring == 1 else None


def _runner_edge(x, y, ring, up):
    # A black border with a light trim inside it.
    return 3 if ring == 0 else 1 if ring == 1 else None


COBBLES = grid(["10000210", "10000210", "12222110", "11111111", "00021000", "00021000", "22211222", "11111111"], 'cobbles', 8, 8)
LEAVES = grid(["2#2212#2", "21#2222#", "222#2122", "#2222#22", "2212#222", "2#22221#", "22#2#222", "1222222#"], 'leaves', 8, 8)
FURROWS = grid(["22222222", "11111111", "11211112", "00000000", "22222222", "11111111", "12111211", "00000000"], 'furrows', 8, 8)
DARK_PIT = grid(["########", "########", "###2####", "########", "########", "#######2", "########", "########"], 'pit', 8, 8)
RUG = grid(["11111111", "11121111", "11202111", "12000211", "11202111", "11121111", "11111111", "11111111"], 'rug', 8, 8)

# Each terrain: its sheet, its ground (a stamp of the same set), its set.
TERRAINS = {
    'dirt path': (terrain_sheet(STAMPS['path'], _path_edge), 'grass', 'Outdoors'),
    'pond': (terrain_sheet(STAMPS['water'], _pond_edge), 'grass', 'Outdoors'),
    'cobbled path': (terrain_sheet(COBBLES, _cobble_edge), 'grass', 'Outdoors'),
    'hedge': (terrain_sheet(LEAVES, _hedge_edge), 'grass', 'Outdoors'),
    'ploughed field': (terrain_sheet(FURROWS, _field_edge), 'grass', 'Outdoors'),
    'rock face': (terrain_sheet(STAMPS['rock'], _rock_edge), 'cave back', 'Cave'),
    'pit': (terrain_sheet(DARK_PIT, _pit_edge), 'stone floor', 'Dungeon'),
    'rug': (terrain_sheet(RUG, _rug_edge), 'wood floor', 'Indoors'),
    'runner': (terrain_sheet(STAMPS['carpet'], _runner_edge), 'checked floor', 'Castle'),
}
assert all(g in STAMP_SETS[s][0] for _, g, s in TERRAINS.values()), "a terrain's ground is in its set"
# The wall each cell of a terrain gives a scene (as STAMP_WALLS, one cell).
TERRAIN_WALLS = {'pond': ['#'], 'rock face': ['#'], 'hedge': ['#'], 'pit': ['#']}
assert set(TERRAIN_WALLS) <= set(TERRAINS)
