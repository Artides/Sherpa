#!/usr/bin/env python3
"""Derives the IDE's logo assets from docs/ide/design/logo/sherpa_logo.png (design alignment brief, section 1 point 7).

Writes ide/assets/logo/: the mark without the wordmark and the full logo, each for the light and the dark theme (ink
recoloured to the Granite ink, sun unchanged), and sherpa.icns from the mark with the macOS icon grid's padding.
The original is never changed. Run from the repository root: python3 ide/xtask/logo.py (needs Pillow and iconutil).
"""
import os, shutil, subprocess, tempfile
from PIL import Image

SRC = 'docs/ide/design/logo/sherpa_logo.png'
OUT = 'ide/assets/logo'
INK_DARK = (0xE6, 0xEA, 0xE7)  # the Granite `ink` token
ALPHA = 20  # pixels fainter than this are background


def bbox(im, top, bottom):
    a = im.split()[3].point(lambda v: 255 if v > ALPHA else 0)
    box = a.crop((0, top, im.width, bottom)).getbbox()
    return (box[0], box[1] + top, box[2], box[3] + top)


def bands(im):
    a = im.split()[3]
    rows = [any(a.getpixel((x, y)) > ALPHA for x in range(0, im.width, 4)) for y in range(im.height)]
    runs, start = [], None
    for y, on in enumerate(rows + [False]):
        if on and start is None:
            start = y
        elif not on and start is not None:
            runs.append((start, y))
            start = None
    return runs


def dark(im):
    """Ink (dark, unsaturated) pixels become the light ink; the orange sun keeps its colour."""
    px = im.load()
    out = im.copy()
    po = out.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a and max(r, g, b) < 110:
                po[x, y] = INK_DARK + (a,)
    return out


def square(im, size, pad):
    """The image centred on a transparent square, with `pad` of the side left empty on every edge."""
    side = int(size * (1 - 2 * pad))
    w, h = im.size
    k = side / max(w, h)
    small = im.resize((max(1, round(w * k)), max(1, round(h * k))), Image.LANCZOS)
    canvas = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    canvas.paste(small, ((size - small.width) // 2, (size - small.height) // 2), small)
    return canvas


def main():
    im = Image.open(SRC).convert('RGBA')
    (m0, m1), (w0, w1) = bands(im)[:2]
    mark = im.crop(bbox(im, m0, m1))
    full = im.crop(bbox(im, m0, w1))
    os.makedirs(OUT, exist_ok=True)
    for name, img in (('mark', mark), ('logo', full)):
        for theme, variant in (('light', img), ('dark', dark(img))):
            square(variant, 256 if name == 'mark' else 512, 0.04).save(f'{OUT}/{name}-{theme}.png', optimize=True)
    # The macOS icon: the mark on a light rounded tile, inside the grid's 824/1024 safe area.
    work = tempfile.mkdtemp()
    iconset = os.path.join(work, 'sherpa.iconset')
    os.makedirs(iconset)
    tile = Image.new('RGBA', (1024, 1024), (0, 0, 0, 0))
    plate = Image.new('RGBA', (824, 824), (0, 0, 0, 0))
    from PIL import ImageDraw
    ImageDraw.Draw(plate).rounded_rectangle((0, 0, 823, 823), radius=185, fill=(0xF6, 0xF7, 0xF5, 255))
    plate.paste(square(mark, 824, 0.16), (0, 0), square(mark, 824, 0.16))
    tile.paste(plate, (100, 100), plate)
    for base in (16, 32, 128, 256, 512):
        tile.resize((base, base), Image.LANCZOS).save(f'{iconset}/icon_{base}x{base}.png')
        tile.resize((base * 2, base * 2), Image.LANCZOS).save(f'{iconset}/icon_{base}x{base}@2x.png')
    subprocess.run(['iconutil', '-c', 'icns', iconset, '-o', f'{OUT}/sherpa.icns'], check=True)
    shutil.rmtree(work)
    print('wrote', sorted(os.listdir(OUT)))


if __name__ == '__main__':
    main()
