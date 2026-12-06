#!/usr/bin/env python3
"""Generate the benchmark images in assets/samples/.

Usage: python3 scripts/gen_samples.py [path/to/font.ttf]

Needs Pillow (`pip install pillow`). The images imitate screen captures:
  light.png  a paragraph of body text on a light background, Retina (2x) scale
  dark.png   dark-mode UI text, Retina (2x) scale
  small.png  12px UI text at 1x scale (a toolbar / settings list)
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "samples")

FONT_CANDIDATES = [
    "/System/Library/Fonts/Helvetica.ttc",
    "/System/Library/Fonts/SFNS.ttf",
    "C:/Windows/Fonts/segoeui.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
]

PARAGRAPH = [
    "Snipr turns any text on your screen into text you can",
    "paste. Press the hotkey, drag a box around a paragraph,",
    "and the words land on your clipboard a moment later.",
    "It works on images, video frames, scanned PDFs, error",
    "dialogs and slides on a shared screen.",
]

DARK = [
    "Build succeeded in 4.21s",
    "warning: unused variable `frame_count`",
    "Deploying version 2.14.0 to production...",
    "Request ID: 7f3a9c21-b84e-4d10-9a55-e0c1f2d6b789",
]

SMALL = [
    ("General", "Appearance", "Notifications"),
    ("Keyboard shortcut", "Ctrl+Shift+2", "Change"),
    ("Launch at login", "Enabled", "Edit"),
    ("Language", "English (US)", "Reset"),
]


def font(path, size):
    return ImageFont.truetype(path, size)


def light(path):
    f = font(path, 30)
    img = Image.new("RGB", (900, 330), (255, 255, 255))
    d = ImageDraw.Draw(img)
    for i, line in enumerate(PARAGRAPH):
        d.text((36, 30 + i * 56), line, font=f, fill=(29, 29, 31))
    return img


def dark(path):
    f = font(path, 28)
    img = Image.new("RGB", (900, 280), (30, 30, 30))
    d = ImageDraw.Draw(img)
    colors = [(152, 195, 121), (229, 192, 123), (220, 220, 220), (171, 178, 191)]
    for i, line in enumerate(DARK):
        d.text((32, 34 + i * 56), line, font=f, fill=colors[i])
    return img


def small(path):
    f = font(path, 12)
    img = Image.new("RGB", (420, 120), (246, 246, 246))
    d = ImageDraw.Draw(img)
    for i, (a, b, c) in enumerate(SMALL):
        y = 12 + i * 26
        d.text((12, y), a, font=f, fill=(40, 40, 40))
        d.text((170, y), b, font=f, fill=(90, 90, 90))
        d.text((340, y), c, font=f, fill=(0, 102, 204))
    return img


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else next(p for p in FONT_CANDIDATES if os.path.exists(p))
    os.makedirs(OUT, exist_ok=True)
    for name, fn in [("light", light), ("dark", dark), ("small", small)]:
        out = os.path.join(OUT, f"{name}.png")
        fn(path).save(out, optimize=True)
        print("wrote", os.path.normpath(out))


if __name__ == "__main__":
    main()
