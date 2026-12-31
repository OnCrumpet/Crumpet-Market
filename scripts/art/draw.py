"""Draws the pictures of the categories with Blender, on this computer.

    blender -b -P scripts/art/draw.py -- OUT_FOLDER [--size 512] [--samples 160] [name...]

One PNG each, with nothing behind it. `pack.py` beside this makes the files Crumpet
Market carries from them.
"""

import sys
import time
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kit  # noqa: E402
import scenes  # noqa: E402


def main():
    asked = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    size, samples = 512, 160
    for option in ("--size", "--samples"):
        if option in asked:
            at = asked.index(option)
            value = int(asked[at + 1])
            del asked[at : at + 2]
            size, samples = (value, samples) if option == "--size" else (size, value)
    out, names = Path(asked[0]).resolve(), set(asked[1:])
    out.mkdir(parents=True, exist_ok=True)
    failed = []
    for scene in scenes.CATEGORIES + scenes.KINDS:
        name = scene.__name__.replace("_", "-")
        if names and name not in names:
            continue
        began = time.time()
        try:
            kit.fresh(size, samples)
            scene()
            kit.take(str(out / f"{name}.png"))
            print(f"{name}: {time.time() - began:.1f} s", flush=True)
        except Exception:
            traceback.print_exc()
            failed.append(name)
    if failed:
        sys.exit(f"not drawn: {', '.join(failed)}")


main()
