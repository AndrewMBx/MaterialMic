"""Makes the extra Material 3 Expressive-like shapes used on the page (rounded polygons and lobed
shapes) as SVG <symbol>s for the sprite at the top of index.html.   python3 make-shapes.py > shapes.txt"""
import math
from shapely.geometry import Polygon
from shapely import affinity

def poly_ngon(n, rot=-90):
    return Polygon([(math.cos(math.radians(rot + 360 * i / n)), math.sin(math.radians(rot + 360 * i / n))) for i in range(n)])

def polar(f, n=360):
    return Polygon([(f(t) * math.cos(t), f(t) * math.sin(t)) for t in [2 * math.pi * i / n for i in range(n)]])

def rounded(p, r):
    return p.buffer(-r, join_style=1).buffer(r, join_style=1)

def soft(p, r):  # round the corners both ways
    return p.buffer(-r, join_style=1).buffer(2 * r, join_style=1).buffer(-r, join_style=1)

def norm(p):
    minx, miny, maxx, maxy = p.bounds
    s = 96 / max(maxx - minx, maxy - miny)
    p = affinity.translate(p, -(minx + maxx) / 2, -(miny + maxy) / 2)
    p = affinity.scale(p, s, s, origin=(0, 0))
    return affinity.translate(p, 50, 50)

def path(p):
    p = p.simplify(0.15)
    pts = list(p.exterior.coords)[:-1]
    return "M" + "L".join(f"{x:.1f},{y:.1f}" for x, y in pts) + "Z"

arch = Polygon([(-1, 1)] + [(-1, 0)] + [(math.cos(math.pi + math.pi * i / 60), math.sin(math.pi + math.pi * i / 60)) for i in range(61)] + [(1, 0), (1, 1)])
star = Polygon([(math.cos(t) ** 3, math.sin(t) ** 3) for t in [2 * math.pi * i / 240 for i in range(240)]])
shapes = {
    "triangle": rounded(poly_ngon(3), 0.28),
    "pentagon": rounded(poly_ngon(5), 0.22),
    "gem": rounded(poly_ngon(6, 0), 0.18),
    "diamond": rounded(poly_ngon(4, -90), 0.3),
    "puffy": polar(lambda t: 1 + 0.1 * math.cos(8 * t)),
    "sparkle": soft(star, 0.12),
    "arch": rounded(arch, 0.22),
    "oval": affinity.rotate(polar(lambda t: 1 / math.sqrt((math.cos(t) / 1.0) ** 2 + (math.sin(t) / 0.72) ** 2)), -30),
}
for name, p in shapes.items():
    print(f'<symbol id="{name}" viewBox="0 0 100 100"><path d="{path(norm(p))}"/></symbol>')
