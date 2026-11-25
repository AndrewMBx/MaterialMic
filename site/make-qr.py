#!/usr/bin/env python3
"""Draws the QR code of the Android download in the style of the QR code of the apps (soft joined squares,
purple ink, flowers for the lone squares and the corner marks, a flower in the middle).
Needs `pip install segno`. Writes site/img/qr-android.svg."""
import math, segno, pathlib

URL = "https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic.apk"
INK_A, INK_B, PAPER = "#352278", "#6A3FC4", "#FEF9FF"
SHAPES = [(0, 0.0), (1, 0.0), (3, 0.2), (5, 0.17), (6, 0.15), (7, 0.14), (9, 0.12)]

q = segno.make(URL, error="m")
n = len(q.matrix)
dark = lambda x, y: 0 <= x < n and 0 <= y < n and bool(q.matrix[y][x])
finder = lambda x, y: (x < 7 and y < 7) or (x >= n - 7 and y < 7) or (x < 7 and y >= n - 7)
mid = n / 2
centre = lambda x, y: (x + .5 - mid) ** 2 + (y + .5 - mid) ** 2 <= 2.6 ** 2
lone = lambda x, y: dark(x, y) and not finder(x, y) and not centre(x, y) and not (dark(x-1, y) or dark(x+1, y) or dark(x, y-1) or dark(x, y+1))

def h(x, y): return ((x * 73856093) ^ (y * 19349663) ^ 0x5bd1) % len(SHAPES)
def shape_at(x, y):
    k = h(x, y)
    for dx, dy in [(-1, -1), (1, -1), (-2, 0), (0, -2)]:
        nx, ny = x + dx, y + dy
        if nx >= 0 and ny >= 0 and lone(nx, ny) and h(nx, ny) == k: k = (k + 1) % len(SHAPES)
    return k

def f(v): return f"{v:.2f}".rstrip("0").rstrip(".")
def rrect(x, y, w, h_, r):  # r = (tl, tr, br, bl)
    tl, tr, br, bl = r
    return (f"M{f(x+tl)} {f(y)}H{f(x+w-tr)}" + (f"A{f(tr)} {f(tr)} 0 0 1 {f(x+w)} {f(y+tr)}" if tr else "") +
            f"V{f(y+h_-br)}" + (f"A{f(br)} {f(br)} 0 0 1 {f(x+w-br)} {f(y+h_)}" if br else "") +
            f"H{f(x+bl)}" + (f"A{f(bl)} {f(bl)} 0 0 1 {f(x)} {f(y+h_-bl)}" if bl else "") +
            f"V{f(y+tl)}" + (f"A{f(tl)} {f(tl)} 0 0 1 {f(x+tl)} {f(y)}" if tl else "") + "Z")
def flower(cx, cy, R, lobes, depth, ang=0.0):
    pts = []
    for i in range(36):
        t = 2 * math.pi * i / 36
        r = R * (1 - depth + depth * math.cos(lobes * (t - ang)))
        pts.append(f"{f(cx + r*math.cos(t))} {f(cy + r*math.sin(t))}")
    return "M" + "L".join(pts) + "Z"
def circle(cx, cy, r): return f"M{f(cx-r)} {f(cy)}a{f(r)} {f(r)} 0 1 0 {f(2*r)} 0a{f(r)} {f(r)} 0 1 0 {f(-2*r)} 0Z"

Q = 2.2  # quiet zone inside the paper, in modules
d = []
for y in range(n):
    for x in range(n):
        if not dark(x, y) or finder(x, y) or centre(x, y): continue
        if lone(x, y):
            lobes, depth = SHAPES[shape_at(x, y)]
            cx, cy = x + .5, y + .5
            d.append(circle(cx, cy, .5) if lobes == 0 else rrect(x, y, 1, 1, [.32]*4) if lobes == 1 else flower(cx, cy, .56, lobes, depth))
            continue
        l, r, u, dn = dark(x-1, y), dark(x+1, y), dark(x, y-1), dark(x, y+1)
        c = lambda a, b: 0 if (a or b) else .5
        g = .04
        d.append(rrect(x - (g if l else 0), y - (g if u else 0), 1 + (g if l else 0) + (g if r else 0), 1 + (g if u else 0) + (g if dn else 0), [c(l, u), c(r, u), c(r, dn), c(l, dn)]))
body = "".join(f'<path d="{p}"/>' for p in d) if False else f'<path d="{"".join(d)}"/>'
rings, cores = "", ""
for k, (fx, fy) in enumerate([(0, 0), (n - 7, 0), (0, n - 7)]):
    rings += f'<path fill-rule="evenodd" d="M{fx} {fy}h7v7h-7zM{fx+1} {fy+1}v5h5v-5z"/>'
    mx, my = fx + 3.5, fy + 3.5
    lobes, R = [(3, 2.2), (5, 2.15), (7, 2.1)][k]
    cores += f'<path class="sp s{k}" style="transform-origin:{f(mx)}px {f(my)}px" d="{flower(mx, my, R, lobes, [.2, .2, .14][k], -math.pi/2 if k == 0 else 0)}"/>'
mid_ = f'<circle cx="{f(mid)}" cy="{f(mid)}" r="2.8" fill="{PAPER}"/><path class="sp s3" style="transform-origin:{f(mid)}px {f(mid)}px" d="{flower(mid, mid, 2.35, 8, .16)}"/><path class="sp s4" style="transform-origin:{f(mid)}px {f(mid)}px" fill="{PAPER}" d="{flower(mid, mid, 1.0, 4, .3, math.pi/4)}"/>'
size = n + 2 * Q
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="{-Q} {-Q} {f(size)} {f(size)}" role="img" aria-label="QR code: download Material Mic for Android">
<style>.sp{{animation:t 24s linear infinite}}.s1{{animation-duration:30s;animation-direction:reverse}}.s2{{animation-duration:36s}}.s4{{animation-direction:reverse}}@keyframes t{{to{{transform:rotate(360deg)}}}}@media (prefers-reduced-motion:reduce){{.sp{{animation:none}}}}</style>
<defs><linearGradient id="ink" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="{n}" y2="{n}"><stop stop-color="{INK_A}"/><stop offset="1" stop-color="{INK_B}"/></linearGradient></defs>
<rect x="{-Q}" y="{-Q}" width="{f(size)}" height="{f(size)}" rx="{f(size*0.1)}" fill="{PAPER}"/>
<g fill="url(#ink)">{body}{rings}{cores}</g>{mid_.replace('<path class="sp s3"', '<path fill="url(#ink)" class="sp s3"')}
</svg>
'''
out = pathlib.Path(__file__).parent / "img" / "qr-android.svg"
out.write_text(svg)
print(out, len(svg), "bytes", n, "modules")
