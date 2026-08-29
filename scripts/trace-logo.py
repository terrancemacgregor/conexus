#!/usr/bin/env python3
"""
Trace the original Conexus PNG into the vector master.

This runs ONCE, to turn docs/design/assets/source/conexus-logo-original.png into
docs/design/assets/source/conexus-logo.svg. After that the SVG is the master and
this script is only history. Re-run it if the original artwork ever changes.

How it works:

  1. Split the PNG into two masks, one for the blue mark and one for the orange
     links, by nearest brand colour.
  2. Grow the orange mask a little, so it slides under the blue mark. Without
     this, the two traced shapes leave a hairline gap where they meet.
  3. Trace each mask with potrace.
  4. Write one SVG. The orange links are drawn first, the blue mark on top, which
     is the same stacking order as the original.
  5. Crop to the ink and centre it on a square canvas.

Each path carries both a plain fill attribute and a class. The attribute is the
fallback for any tool that throws the stylesheet away. The class is what a dark
version overrides, because a CSS rule beats a fill attribute.

Note: a fill attribute cannot hold a CSS variable. `fill="var(--mark)"` is not
valid and renders black. Colours have to be set from a style rule.
"""

import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "docs/design/assets/source"
ORIGINAL = SRC / "conexus-logo-original.png"
OUT = SRC / "conexus-logo.svg"

MARK = (0x0A, 0x4C, 0x86)  # brand blue
LINK = (0xFF, 0x75, 0x1F)  # brand orange

VIEW = 512.0  # square canvas of the finished SVG
MARGIN = 32.0  # blank space on every side, in canvas units

# How far the orange grows under the blue, in original pixels.
UNDERLAP = 6


def masks(img: Image.Image):
    """Split the artwork into a blue mask and an orange mask."""
    px = np.array(img.convert("RGBA"))
    alpha = px[:, :, 3].astype(int)
    rgb = px[:, :, :3].astype(int)

    ink = alpha > 128
    d_mark = np.linalg.norm(rgb - np.array(MARK), axis=2)
    d_link = np.linalg.norm(rgb - np.array(LINK), axis=2)

    mark = ink & (d_mark <= d_link)
    link = ink & (d_link < d_mark)
    return mark, link


def grow(mask: np.ndarray, pixels: int) -> np.ndarray:
    """Widen a mask by a few pixels on every side."""
    img = Image.fromarray((mask * 255).astype(np.uint8))
    img = img.filter(ImageFilter.MaxFilter(pixels * 2 + 1))
    return np.array(img) > 127


def trace(mask: np.ndarray, tmp: Path) -> str:
    """Run potrace over one mask and return its path data."""
    pbm = tmp.with_suffix(".pbm")
    svg = tmp.with_suffix(".svg")
    # potrace reads black as filled, so invert.
    Image.fromarray(np.where(mask, 0, 255).astype(np.uint8)).convert("1").save(pbm)
    subprocess.run(
        [
            "potrace", str(pbm),
            "--svg",
            "--alphamax", "1.0",   # let it round the corners it should round
            "--opttolerance", "0.2",
            "--turdsize", "16",    # drop specks left by antialiasing
            "--output", str(svg),
        ],
        check=True,
    )
    text = svg.read_text()
    found = re.findall(r'\sd="([^"]+)"', text)
    if not found:
        sys.exit(f"potrace found no shapes in {pbm}")
    # potrace flips the y axis with a transform on the <g>. Read its scale and
    # translate so we can bake the flip into our own transform instead.
    m = re.search(r'transform="translate\(([-\d.]+),([-\d.]+)\) scale\(([-\d.]+),([-\d.]+)\)"', text)
    if not m:
        sys.exit("could not read the potrace transform")
    tx, ty, sx, sy = (float(v) for v in m.groups())
    return " ".join(found), (tx, ty, sx, sy)


def main() -> None:
    if not ORIGINAL.exists():
        sys.exit(f"missing {ORIGINAL}")

    img = Image.open(ORIGINAL)
    mark, link = masks(img)

    tmp = Path("/tmp/conexus-trace")
    # Grow the orange only into blue territory, never into open space, or the
    # visible part of the line gets fatter than it is in the original.
    link_under = link | (grow(link, UNDERLAP) & mark)

    mark_d, xf = trace(mark, tmp.with_name("conexus-mark"))
    link_d, _ = trace(link_under, tmp.with_name("conexus-link"))

    tx, ty, sx, sy = xf
    ink = mark | link
    ys, xs = np.where(ink)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    w, h = x1 - x0, y1 - y0

    # Fit the ink inside the square, then centre it.
    box = VIEW - 2 * MARGIN
    scale = box / max(w, h)
    ox = (VIEW - w * scale) / 2 - x0 * scale
    oy = (VIEW - h * scale) / 2 - y0 * scale

    # potrace works in its own flipped, scaled space. Chain our fit on top of it.
    outer = f"translate({ox:.4f} {oy:.4f}) scale({scale:.6f})"
    inner = f"translate({tx:.4f} {ty:.4f}) scale({sx:.6f} {sy:.6f})"

    mark_hex = "#%02X%02X%02X" % MARK
    link_hex = "#%02X%02X%02X" % LINK
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"
     role="img" aria-label="Conexus">
  <title>Conexus</title>
  <style>
    .mark {{ fill: {mark_hex}; }}
    .link {{ fill: {link_hex}; }}
  </style>
  <g transform="{outer}">
    <g transform="{inner}">
      <path class="link" fill="{link_hex}" fill-rule="evenodd" d="{link_d}"/>
      <path class="mark" fill="{mark_hex}" fill-rule="evenodd" d="{mark_d}"/>
    </g>
  </g>
</svg>
"""
    OUT.write_text(svg)
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")
    print(f"ink {w}x{h} px in the original, scaled by {scale:.4f}")


if __name__ == "__main__":
    main()
