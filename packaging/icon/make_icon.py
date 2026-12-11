#!/usr/bin/env python3
"""Draws assets/icon-1024.png: JeraLab's own icon, the rune Jera (two angles that turn about
each other: the year and its harvest) in white on the control-engineering blue. Our own drawing
of a letter of the old runic alphabet. Needs Pillow.
Run from the repository root: python3 packaging/icon/make_icon.py"""
from PIL import Image, ImageDraw

S = 4  # supersampling
N = 1024 * S
img = Image.new("RGBA", (N, N), (0, 0, 0, 0))

# Background: a rounded square, blue fading to a deeper blue.
grad = Image.new("RGBA", (N, N))
gd = ImageDraw.Draw(grad)
top, bottom = (0x2F, 0x62, 0xE6), (0x16, 0x38, 0xA0)
for y in range(N):
    t = y / (N - 1)
    gd.line([(0, y), (N, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
mask = Image.new("L", (N, N), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, N - 1, N - 1], radius=220 * S, fill=255)
img.paste(grad, (0, 0), mask)

d = ImageDraw.Draw(img)
W = (255, 255, 255, 255)
lw = 70 * S


def stroke(points):
    pts = [(x * S, y * S) for x, y in points]
    d.line(pts, fill=W, width=lw, joint="curve")
    for x, y in (pts[0], pts[-1]):
        d.ellipse([x - lw / 2, y - lw / 2, x + lw / 2, y + lw / 2], fill=W)


# The same points as the icon the app draws (apps/jeralab/src/icons.rs), on a 1024 square.
stroke([(562, 212), (322, 452), (472, 602)])
stroke([(552, 422), (702, 572), (462, 812)])

img.resize((1024, 1024), Image.LANCZOS).save("assets/icon-1024.png")
print("assets/icon-1024.png")
