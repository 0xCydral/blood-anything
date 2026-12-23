"""Renders the moving banners of the README from scene.html. See README.md in this folder."""
import argparse
import base64
import io
import math
from pathlib import Path

import numpy as np
from PIL import Image
from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "docs" / "assets"
LOOP = 8.0    # seconds, T in scene.html
FIRST = 6.38  # the moment of the first frame and of the still: all four are full, the heartbeat is in the name
JOBS = {"wide": ("banner", 1.5), "phone": ("banner-mobile", 1.5)}  # layout -> name of the pictures, pixels per unit
KEEP = 255    # palette entry that means "as in the frame before"


def frames(browser, name, scale, count):
    """The loop as PNG files, drawn one after another by the shaders."""
    page = browser.new_page()
    page.on("pageerror", lambda e: print("page error:", e))
    page.goto((HERE / "scene.html").as_uri())
    page.evaluate("([svg, scale]) => begin(svg, scale, 2)", [(HERE / f"{name}.svg").read_text(encoding="utf-8"), scale])
    shot = lambda t: base64.b64decode(page.evaluate("t => frame(t)", t))
    out = [shot(FIRST + i * LOOP / count) for i in range(count)]
    assert shot(FIRST + LOOP) == out[0], "the loop does not close"
    page.close()
    return out


def colours(png):
    a = np.asarray(Image.open(io.BytesIO(png)).convert("RGB")).astype(np.uint32)
    return a[..., 0] << 16 | a[..., 1] << 8 | a[..., 2]


def pixels(index, palette):
    """One picture as GIF image data, packed by Pillow."""
    im = Image.fromarray(index)
    im.putpalette(palette)
    f = io.BytesIO()
    im.save(f, "GIF", optimize=False, interlace=False)
    data = f.getvalue()
    at = 13 + (3 << (data[10] & 7) + 1)
    while data[at] == 0x21:  # skip extensions
        at += 2
        while data[at]:
            at += data[at] + 1
        at += 1
    local = data[at + 9]
    assert data[at] == 0x2C and not local & 0xC0 and data[-1] == 0x3B
    return data[at + 10:-1]


def gif(pngs, path, delay):
    """One palette for all frames and no dither: the dots are the shader's. A frame stores only what changed."""
    seen = {}
    for png in pngs:
        for c, n in zip(*(v.tolist() for v in np.unique(colours(png), return_counts=True))):
            seen[c] = seen.get(c, 0) + n
    rgb = lambda cs: np.array([[c >> 16, c >> 8 & 255, c & 255] for c in cs], int)
    ranked = rgb(sorted(seen, key=seen.get, reverse=True)[:KEEP])
    every = np.array(sorted(seen))
    distance = ((rgb(every)[:, None] - ranked[None]) ** 2).sum(2)
    nearest = distance.argmin(1).astype(np.uint8)
    palette = ranked.astype(np.uint8).tobytes().ljust(768, b"\0")
    exact = sum(seen[c] for c, d in zip(every.tolist(), distance.min(1)) if d == 0) / sum(seen.values())

    first = colours(pngs[0])
    size = lambda *v: b"".join(int(x).to_bytes(2, "little") for x in v)
    out = [b"GIF89a", size(first.shape[1], first.shape[0]), b"\xf7\0\0", palette, b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0"]
    before = None
    for png in pngs:
        now = nearest[np.searchsorted(every, colours(png))]
        y0, x0, (y1, x1), part = 0, 0, now.shape, now
        if before is not None:
            ys, xs = np.nonzero(now != before)
            y0, y1, x0, x1 = (ys.min(), ys.max() + 1, xs.min(), xs.max() + 1) if len(ys) else (0, 1, 0, 1)
            part = np.where(now == before, KEEP, now).astype(np.uint8)[y0:y1, x0:x1]
        out += [b"\x21\xf9\x04\x05", size(delay), bytes([KEEP]), b"\0\x2c", size(x0, y0, x1 - x0, y1 - y0), b"\0", pixels(np.ascontiguousarray(part), palette)]
        before = now
    path.write_bytes(b"".join(out) + b"\x3b")

    with Image.open(path) as im:  # read it back and compare
        assert im.n_frames == len(pngs)
        for i in range(0, len(pngs), 20):
            im.seek(i)
            want = palette_rgb(nearest[np.searchsorted(every, colours(pngs[i]))], palette)
            assert (np.asarray(im.convert("RGB")) == want).all(), f"frame {i} reads back wrong"
    still = Image.fromarray(nearest[np.searchsorted(every, first)])  # the first frame, for people who don't want motion
    still.putpalette(palette)
    still.save(path.with_suffix(".png"), optimize=True)
    print(f"{path.name}: {first.shape[1]}x{first.shape[0]}, {len(pngs)} frames, {len(pngs) * delay / 100:.2f} s, "
          f"{path.stat().st_size / 1e6:.2f} MB, {exact:.2%} of the pixels in their exact colour")


def palette_rgb(index, palette):
    return np.frombuffer(palette, np.uint8).reshape(-1, 3)[index]


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("names", nargs="*", default=list(JOBS), help="wide, phone")
    ap.add_argument("--out", type=Path, default=ASSETS)
    ap.add_argument("--delay", type=int, default=4, help="hundredths of a second for each frame: 3 or 4")
    ap.add_argument("--scale", type=float, help="pixels for each unit of the layout")
    ap.add_argument("--browser", help="a Chromium to use instead of Playwright's own")
    a = ap.parse_args()
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=a.browser, args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
        for layout in a.names or JOBS:
            name, scale = JOBS[layout]
            gif(frames(browser, layout, a.scale or scale, math.floor(LOOP * 100 / a.delay)), a.out / f"{name}.gif", a.delay)
        browser.close()
