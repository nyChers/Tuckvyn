#!/usr/bin/env python3
"""Rebuild the Tuckvyn icon assets.

The vector master is ``assets/branding/tuckvyn-icon.svg`` (1024 x 1024 grid).
Its committed 1024 px raster is ``assets/branding/png/tuckvyn-1024.png``.

By default the script derives every other asset from that committed raster:

* ``assets/branding/png/tuckvyn-<size>.png`` for 16, 24, 32, 48, 64, 128,
  256, 512 and 1024 px (RGBA, transparent outside the rounded tile);
* ``assets/branding/tuckvyn.ico`` with PNG-compressed 16..256 px frames for
  Windows;
* ``assets/branding/tuckvyn.icns`` for macOS, using a slightly inset master
  (80.5 % tile on a 1024 canvas) so it matches the macOS icon grid.

Pass ``--render-svg`` to rasterize the SVG again first with Edge, Chrome or
Chromium (headless). Without a browser the committed 1024 px raster is used.

Usage::

    python scripts/build-icons.py
    python scripts/build-icons.py --render-svg

Requires Pillow (the development runtime ships it).
"""

from __future__ import annotations

import argparse
import io
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "assets" / "branding"
SVG = BRAND / "tuckvyn-icon.svg"
PNG_DIR = BRAND / "png"
MASTER_PNG = PNG_DIR / "tuckvyn-1024.png"
ICO = BRAND / "tuckvyn.ico"
ICNS = BRAND / "tuckvyn.icns"

CANVAS = 1024
PNG_SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)

# macOS Big Sur+ grid: the rounded tile is about 80.5 % of the canvas. In the
# master the tile spans 912 / 1024 of the canvas, so scaling the whole master
# to 926 px puts the tile at ~824 px on a 1024 px canvas.
MACOS_MASTER = 926

# OSTypes written into the .icns container (PNG payloads).
ICNS_CHUNKS = (
    ("icp4", 16),
    ("icp5", 32),
    ("icp6", 64),
    ("ic07", 128),
    ("ic08", 256),
    ("ic09", 512),
    ("ic10", 1024),
    # @2x representations
    ("ic11", 32),
    ("ic12", 64),
    ("ic13", 256),
    ("ic14", 512),
)


def find_browser() -> str | None:
    """Return a Chromium-based browser that can rasterize an SVG."""
    explicit = os.environ.get("TUCKVYN_BROWSER")
    if explicit and Path(explicit).is_file():
        return explicit
    names = (
        "msedge",
        "msedge.exe",
        "chrome",
        "chrome.exe",
        "chromium",
        "chromium-browser",
        "google-chrome",
        "microsoft-edge",
    )
    for name in names:
        found = shutil.which(name)
        if found:
            return found
    known = (
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/microsoft-edge",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/snap/bin/chromium",
    )
    for candidate in known:
        if Path(candidate).is_file():
            return candidate
    return None


def render_svg(svg: Path, destination: Path) -> None:
    """Rasterize ``svg`` at 1024 px with a transparent background."""
    browser = find_browser()
    if browser is None:
        raise SystemExit(
            "no Chromium-based browser found for --render-svg; set TUCKVYN_BROWSER "
            "or drop --render-svg to use the committed 1024 px raster"
        )
    with tempfile.TemporaryDirectory(prefix="tuckvyn-icons-") as tmp:
        tmp_path = Path(tmp)
        screenshot = tmp_path / "render.png"
        args = [
            browser,
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--default-background-color=00000000",
            f"--window-size={CANVAS},{CANVAS}",
            f"--user-data-dir={tmp_path / 'profile'}",
            f"--screenshot={screenshot}",
            svg.resolve().as_uri(),
        ]
        result = subprocess.run(
            args,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            timeout=180,
            check=False,
        )
        if result.returncode != 0 or not screenshot.is_file():
            tail = result.stderr.decode("utf-8", errors="replace")[-600:]
            raise SystemExit(
                f"browser failed to rasterize {svg} (exit {result.returncode})\n{tail}"
            )
        with Image.open(screenshot) as image:
            if image.size != (CANVAS, CANVAS):
                raise SystemExit(
                    f"expected a {CANVAS}x{CANVAS} render, got {image.size[0]}x{image.size[1]}"
                )
            rgba = image.convert("RGBA")
        destination.parent.mkdir(parents=True, exist_ok=True)
        rgba.save(destination, optimize=True)


def square(image: Image.Image, size: int) -> Image.Image:
    """Downscale ``image`` to a square RGBA raster."""
    return image.convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)


def write_pngs(master: Image.Image) -> None:
    for size in PNG_SIZES:
        target = PNG_DIR / f"tuckvyn-{size}.png"
        square(master, size).save(target, optimize=True)
        print(f"wrote {target.relative_to(ROOT)} ({size}x{size})")


def write_ico(master: Image.Image) -> None:
    frames = [square(master, size) for size in ICO_SIZES]
    frames[-1].save(
        ICO,
        format="ICO",
        sizes=[(size, size) for size in ICO_SIZES],
        bitmap_format="png",
    )
    with Image.open(ICO) as check:
        found = sorted(check.info.get("sizes", []))
    expected = [(size, size) for size in ICO_SIZES]
    if found != expected:
        raise SystemExit(f"ICO frame check failed: expected {expected}, found {found}")
    print(f"wrote {ICO.relative_to(ROOT)} (frames: {', '.join(map(str, ICO_SIZES))})")


def write_icns(master: Image.Image) -> None:
    padded = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    inset = (CANVAS - MACOS_MASTER) // 2
    padded.alpha_composite(
        master.convert("RGBA").resize(
            (MACOS_MASTER, MACOS_MASTER), Image.Resampling.LANCZOS
        ),
        (inset, inset),
    )
    chunks: list[bytes] = []
    for kind, size in ICNS_CHUNKS:
        buffer = io.BytesIO()
        square(padded, size).save(buffer, format="PNG", optimize=True)
        payload = buffer.getvalue()
        chunks.append(kind.encode("ascii") + struct.pack(">I", len(payload) + 8) + payload)
    body = b"".join(chunks)
    ICNS.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)
    print(
        f"wrote {ICNS.relative_to(ROOT)} (chunks: {', '.join(kind for kind, _ in ICNS_CHUNKS)})"
    )


def verify_icns() -> None:
    data = ICNS.read_bytes()
    if data[:4] != b"icns":
        raise SystemExit("ICNS magic is wrong")
    declared = struct.unpack(">I", data[4:8])[0]
    if declared != len(data):
        raise SystemExit(f"ICNS length field {declared} != file size {len(data)}")
    offset = 8
    kinds: list[str] = []
    while offset < len(data):
        kind = data[offset : offset + 4].decode("ascii")
        length = struct.unpack(">I", data[offset + 4 : offset + 8])[0]
        payload = data[offset + 8 : offset + length]
        if payload[:8] != b"\x89PNG\r\n\x1a\n":
            raise SystemExit(f"ICNS chunk {kind} is not a PNG")
        kinds.append(kind)
        offset += length
    if offset != len(data):
        raise SystemExit("ICNS chunks do not add up")
    if kinds != [kind for kind, _ in ICNS_CHUNKS]:
        raise SystemExit(f"unexpected ICNS chunks: {kinds}")
    print("verified ICNS container and PNG payloads")


def verify_master(master: Image.Image) -> None:
    if master.size != (CANVAS, CANVAS):
        raise SystemExit(f"master must be {CANVAS}x{CANVAS}, got {master.size}")
    if master.mode != "RGBA":
        raise SystemExit(f"master must be RGBA, got {master.mode}")
    alpha = master.getchannel("A")
    corner = alpha.getpixel((0, 0))
    centre = alpha.getpixel((CANVAS // 2, CANVAS // 2))
    if corner != 0 or centre != 255:
        raise SystemExit(
            f"master transparency is wrong (corner alpha {corner}, centre alpha {centre})"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--render-svg",
        action="store_true",
        help="rasterize assets/branding/tuckvyn-icon.svg again before generating",
    )
    args = parser.parse_args()

    if args.render_svg:
        render_svg(SVG, MASTER_PNG)
        print(f"rendered {SVG.relative_to(ROOT)} -> {MASTER_PNG.relative_to(ROOT)}")
    elif not MASTER_PNG.is_file():
        render_svg(SVG, MASTER_PNG)
        print(f"rendered {SVG.relative_to(ROOT)} -> {MASTER_PNG.relative_to(ROOT)}")

    PNG_DIR.mkdir(parents=True, exist_ok=True)
    with Image.open(MASTER_PNG) as raw:
        master = raw.convert("RGBA")
    verify_master(master)
    write_pngs(master)
    write_ico(master)
    write_icns(master)
    verify_icns()
    print("Tuckvyn icon assets rebuilt")
    return 0


if __name__ == "__main__":
    sys.exit(main())
