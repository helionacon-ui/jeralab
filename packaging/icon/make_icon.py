#!/usr/bin/env python3
"""Draws assets/icon-1024.png: OctaveCraft's own icon (a feedback loop: summing junction,
block, output, and the return path), white on the control-engineering blue. Needs Pillow.
Run from the repository root: python3 packaging/icon/make_icon.py"""
from PIL import Image, ImageDraw

S = 4  # supersampling
N = 1024 * S
img = Image.new("RGBA", (N, N), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

# Background: a rounded square, blue fading to a deeper blue.
grad = Image.new("RGBA", (N, N))
gd = ImageDraw.Draw(grad)
top, bottom = (0x2f, 0x62, 0xe6), (0x16, 0x38, 0xa0)
for y in range(N):
    t = y / (N - 1)
    gd.line([(0, y), (N, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
mask = Image.new("L", (N, N), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, N - 1, N - 1], radius=220 * S, fill=255)
img.paste(grad, (0, 0), mask)

W = (255, 255, 255, 255)
lw = 34 * S
u = S

def line(points):
    d.line([(x * u, y * u) for x, y in points], fill=W, width=lw, joint="curve")

def arrow(x, y):
    a = 46
    d.polygon([((x - a) * u, (y - a * 0.75) * u), (x * u, y * u), ((x - a) * u, (y + a * 0.75) * u)], fill=W)

cy = 430
# Input, summing junction, block, output.
line([(150, cy), (262, cy)])
arrow(300, cy)
r = 70
d.ellipse([(370 - r) * u, (cy - r) * u, (370 + r) * u, (cy + r) * u], outline=W, width=lw)
d.line([(370 - 34) * u, cy * u, (370 + 34) * u, cy * u], fill=W, width=lw // 2)
d.line([370 * u, (cy - 34) * u, 370 * u, (cy + 34) * u], fill=W, width=lw // 2)
line([(440, cy), (520, cy)])
arrow(556, cy)
d.rounded_rectangle([556 * u, (cy - 110) * u, 790 * u, (cy + 110) * u], radius=36 * u, outline=W, width=lw)
# A step response inside the block.
pts = [(600 + k * 3.6, cy + 60 - 120 * (1 - 2.718 ** (-k / 14))) for k in range(46)]
d.line([(x * u, y * u) for x, y in pts], fill=W, width=lw * 2 // 3, joint="curve")
line([(790, cy), (900, cy)])
arrow(920, cy)
# Feedback path back into the junction from below.
line([(850, cy), (850, 700), (370, 700), (370, cy + r + 40)])
arrow_up = 46
d.polygon([((370 - arrow_up * 0.75) * u, (cy + r + 46) * u), (370 * u, (cy + r) * u), ((370 + arrow_up * 0.75) * u, (cy + r + 46) * u)], fill=W)
# A minus sign by the feedback input.
d.line([300 * u, 560 * u, 336 * u, 560 * u], fill=W, width=lw // 2)

img.resize((1024, 1024), Image.LANCZOS).save("assets/icon-1024.png")
print("assets/icon-1024.png")
