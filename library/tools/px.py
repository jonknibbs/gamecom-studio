"""Text pixel art: helpers shared by the library's art scripts.

A picture is a list of strings, one a row, one character a pixel:
'.' transparent (pen 0 in sprites, or the lightest shade in backgrounds),
'0' the lightest shade, opaque; '1' light; '2' dark; '3' or '#' black.
"""

T = -1  # transparent
PEN = {'.': T, '0': 0, '1': 1, '2': 2, '3': 3, '#': 3}


class ArtError(Exception):
    pass


def grid(rows, name='', w=None, h=None):
    """Parse rows into a list of lists of pens, checking the size."""
    if isinstance(rows, str):
        rows = [r for r in rows.strip('\n').split('\n')]
    rows = [r.strip() if r.strip() else r for r in rows]
    width = w or len(rows[0])
    for i, r in enumerate(rows):
        if len(r) != width:
            raise ArtError(f'{name}: row {i} is {len(r)} wide, not {width}: {r!r}')
        bad = set(r) - set(PEN)
        if bad:
            raise ArtError(f'{name}: row {i} has {bad}')
    if h is not None and len(rows) != h:
        raise ArtError(f'{name}: {len(rows)} rows, not {h}')
    return [[PEN[c] for c in r] for r in rows]


def sym(half):
    """Mirror the left half of each row onto the right."""
    if isinstance(half, str):
        half = half.strip('\n').split('\n')
    half = [r.strip() for r in half]
    return [r + r[::-1] for r in half]


def stack(*parts):
    out = []
    for p in parts:
        out += list(p)
    return out


def hflip(g):
    return [list(reversed(r)) for r in g]


def blank(w, h, pen=T):
    return [[pen] * w for _ in range(h)]


def shift(g, dx, dy):
    h, w = len(g), len(g[0])
    out = blank(w, h)
    for y in range(h):
        for x in range(w):
            sx, sy = x - dx, y - dy
            if 0 <= sx < w and 0 <= sy < h:
                out[y][x] = g[sy][sx]
    return out


def paste(dst, src, x0, y0, opaque=False):
    """Draw src over dst at (x0, y0); transparent pixels leave dst."""
    for y, row in enumerate(src):
        for x, v in enumerate(row):
            if v == T and not opaque:
                continue
            X, Y = x0 + x, y0 + y
            if 0 <= Y < len(dst) and 0 <= X < len(dst[0]):
                dst[Y][X] = v
    return dst


def remap(g, m):
    """Replace pens: m maps a pen to another."""
    return [[m.get(v, v) for v in r] for r in g]
