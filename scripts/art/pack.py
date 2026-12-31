"""Makes the files Crumpet Market carries from the pictures `draw.py` made.

    python3 scripts/art/pack.py OUT_FOLDER crates/app/art

Each is cut to what is drawn on it, set in the middle of a square, made 480 px across and
kept as a lossy WebP with its transparency: about 15 kB each. Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image

SIZE = 480


def packed(path):
    image = Image.open(path).convert("RGBA")
    # (What is fainter than this is the denoiser's haze, not the picture.)
    image = image.crop(image.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox())
    side = max(image.size)
    square = Image.new("RGBA", (side, side))
    square.paste(image, ((side - image.width) // 2, (side - image.height) // 2))
    return square.resize((SIZE, SIZE), Image.LANCZOS)


def main():
    source, out = map(Path, sys.argv[1:3])
    out.mkdir(parents=True, exist_ok=True)
    total = 0
    for path in sorted(source.glob("*.png")):
        made = out / f"{path.stem}.webp"
        packed(path).save(made, quality=84, alpha_quality=90, method=6)
        total += made.stat().st_size
    print(f"{total / 1024:.0f} kB in {out}")


main()
