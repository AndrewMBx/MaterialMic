"""Draws the installer's side picture and small corner picture (run by hand; the .bmp files are kept).

The brand's purple, a big soft flower and a few shapes of the same family, like the QR code.
"""
import math
from PIL import Image, ImageDraw

A, B = (0x35, 0x22, 0x78), (0x6A, 0x3F, 0xC4)
PAPER = (0xFE, 0xF9, 0xFF)
S = 4  # drawing scale for smooth edges


def gradient(w, h):
    img = Image.new("RGB", (w, h))
    px = img.load()
    for y in range(h):
        for x in range(w):
            t = (x / w * 0.35 + y / h * 0.65)
            px[x, y] = tuple(int(A[i] + (B[i] - A[i]) * (1 - t)) for i in range(3))
    return img


def flower(draw, cx, cy, r, lobes, depth, angle, fill):
    pts = []
    for k in range(720):
        a = k / 720 * 2 * math.pi
        rr = r * (1 - depth + depth * math.cos(lobes * a))
        pts.append((cx + rr * math.cos(a + angle), cy + rr * math.sin(a + angle)))
    draw.polygon(pts, fill=fill)


def blend(c, bg, a):
    return tuple(int(bg[i] + (c[i] - bg[i]) * a) for i in range(3))


def side(w=328, h=628):
    img = gradient(w * S, h * S)
    d = ImageDraw.Draw(img)
    bg = lambda: (0x55, 0x30, 0x9C)
    flower(d, w * S * 0.30, h * S * 0.88, w * S * 0.62, 8, 0.12, 0.2, blend(PAPER, bg(), 0.10))
    flower(d, w * S * 0.95, h * S * 0.50, w * S * 0.34, 5, 0.2, 0.5, blend(PAPER, bg(), 0.08))
    flower(d, w * S * 0.10, h * S * 0.40, w * S * 0.18, 3, 0.2, -1.2, blend(PAPER, bg(), 0.10))
    # The mark: a paper flower with a purple one inside.
    cx, cy = w * S * 0.5, h * S * 0.2
    flower(d, cx, cy, w * S * 0.27, 8, 0.14, 0.0, PAPER)
    flower(d, cx, cy, w * S * 0.11, 4, 0.3, 0.4, (0x6A, 0x3F, 0xC4))
    return img.resize((w, h), Image.LANCZOS)


def small(n=110):
    img = Image.new("RGB", (n * S, n * S), PAPER)
    d = ImageDraw.Draw(img)
    flower(d, n * S / 2, n * S / 2, n * S * 0.46, 8, 0.14, 0.0, (0x6A, 0x3F, 0xC4))
    flower(d, n * S / 2, n * S / 2, n * S * 0.2, 4, 0.3, 0.4, PAPER)
    return img.resize((n, n), Image.LANCZOS)


big = side()
for w, h in [(164, 314), (246, 471), (328, 628)]:
    big.resize((w, h), Image.LANCZOS).save(f"images/side_{w}.bmp")
sm = small(110)
for n in (55, 82, 110):
    sm.resize((n, n), Image.LANCZOS).save(f"images/small_{n}.bmp")
