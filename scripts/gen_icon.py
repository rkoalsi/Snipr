#!/usr/bin/env python3
"""Render the app icon (assets/icon.png, 1024x1024). Needs Pillow.

A selection box (corner brackets) around two lines of text on a blue tile,
matching the tray icon drawn in crates/app/src/tray.rs.
"""
import os

from PIL import Image, ImageDraw

S = 1024
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "icon.png")


def main():
    # Supersample for smooth edges.
    k = 4
    big = S * k
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # macOS icon grid: ~10% margin, continuous-corner-ish radius.
    m = int(big * 0.098)
    tile = (m, m, big - m, big - m)
    # Vertical gradient: #3B82F6 -> #1D4ED8
    grad = Image.new("RGBA", (1, big))
    for y in range(big):
        t = y / big
        c = tuple(int(a + (b - a) * t) for a, b in zip((59, 130, 246), (29, 78, 216))) + (255,)
        grad.putpixel((0, y), c)
    grad = grad.resize((big, big))
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(tile, radius=int(big * 0.18), fill=255)
    img.paste(grad, (0, 0), mask)

    white = (255, 255, 255, 255)
    inset = int(big * 0.27)
    t = int(big * 0.045)
    ln = int(big * 0.13)
    x0, y0, x1, y1 = inset, inset, big - inset, big - inset
    r = t // 2
    for (cx, cy, dx, dy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)]:
        hx = (cx, cx + ln) if dx > 0 else (cx - ln, cx)
        hy = (cy, cy + t) if dy > 0 else (cy - t, cy)
        vx = (cx, cx + t) if dx > 0 else (cx - t, cx)
        vy = (cy, cy + ln) if dy > 0 else (cy - ln, cy)
        d.rounded_rectangle((hx[0], hy[0], hx[1], hy[1]), radius=r, fill=white)
        d.rounded_rectangle((vx[0], vy[0], vx[1], vy[1]), radius=r, fill=white)

    bar = int(big * 0.05)
    gap = int(big * 0.055)
    lx0 = x0 + int(big * 0.09)
    lx1 = x1 - int(big * 0.09)
    mid = big // 2
    d.rounded_rectangle((lx0, mid - gap // 2 - bar, lx1, mid - gap // 2), radius=bar // 2, fill=white)
    d.rounded_rectangle((lx0, mid + gap // 2, lx0 + int((lx1 - lx0) * 0.62), mid + gap // 2 + bar), radius=bar // 2, fill=white)

    img.resize((S, S), Image.LANCZOS).save(OUT, optimize=True)
    print("wrote", os.path.normpath(OUT))


if __name__ == "__main__":
    main()
