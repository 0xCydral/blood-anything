"""Renders the explainer film of the README from scene.html. See README.md in this folder."""
import argparse
import base64
import io
import json
import shutil
import sys
import tempfile
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "docs" / "assets"
sys.path.insert(0, str(HERE.parent / "banner"))
from render import gif  # noqa: E402  the GIF writer of the banner

LOOP, FPS = 32.4, 25  # seconds, T in scene.html
NAMES = {"wide": "explainer", "phone": "explainer-mobile"}  # layout -> name of the pictures
FONTS = {"League": "LeagueGothic.ttf", "JB": "JetBrainsMono.ttf"}
MOMENTS = [4.8, 8.9, 12.9, 18.6, 24.22, 29.8]  # the six scenes of the still picture
GAP, LINE = 10, "#2e2c2b"  # between those scenes


def frames(browser, fonts, layout, times):
    """The film at these moments, as PNG files drawn one after another by the shaders."""
    page = browser.new_page()
    page.on("pageerror", lambda e: print("page error:", e))
    page.goto((HERE / "scene.html").as_uri())
    page.evaluate("([fonts, layout]) => begin(fonts, layout)", [fonts, layout])
    out = [base64.b64decode(page.evaluate("t => frame(t)", t)) for t in times]
    page.close()
    return out


def still(pngs, path):
    """Two scenes beside each other, for people who don't want motion."""
    scenes = [Image.open(io.BytesIO(p)).convert("RGB") for p in pngs]
    w, h = scenes[0].size
    sheet = Image.new("RGB", (2 * w + GAP, len(scenes) // 2 * (h + GAP) - GAP), LINE)
    for i, scene in enumerate(scenes):
        sheet.paste(scene, (i % 2 * (w + GAP), i // 2 * (h + GAP)))
    sheet.save(path, optimize=True)
    print(f"{path.name}: {sheet.width}x{sheet.height}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("fonts", type=Path, help="folder with LeagueGothic.ttf and JetBrainsMono.ttf, see scripts/pictures.py")
    ap.add_argument("layouts", nargs="*", default=list(NAMES), help="wide, phone")
    ap.add_argument("--out", type=Path, default=ASSETS)
    ap.add_argument("--still", action="store_true", help="only the still pictures, which takes seconds")
    ap.add_argument("--angle", default="swiftshader", help="what draws: swiftshader (processor) or, much faster, d3d11, gl, metal")
    ap.add_argument("--browser", help="a Chromium to use instead of Playwright's own")
    a = ap.parse_args()
    fonts = json.dumps({name: base64.b64encode((a.fonts / file).read_bytes()).decode() for name, file in FONTS.items()})
    args = [f"--use-angle={a.angle}", "--ignore-gpu-blocklist", "--enable-unsafe-swiftshader"]
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=a.browser, args=args)
        for layout in a.layouts or NAMES:
            still(frames(browser, fonts, layout, MOMENTS), a.out / f"{NAMES[layout]}-still.png")
            if a.still:
                continue
            pngs = frames(browser, fonts, layout, [i / FPS for i in range(round(LOOP * FPS))])
            with tempfile.TemporaryDirectory() as temp:  # the writer also makes a still of the first frame, not needed here
                film = Path(temp) / f"{NAMES[layout]}.gif"
                gif(pngs, film, 100 // FPS)
                shutil.move(film, a.out / film.name)
        browser.close()
