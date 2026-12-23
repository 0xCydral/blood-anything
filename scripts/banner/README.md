# The moving banner

WebGL2 shaders draw the banner frame by frame. GitHub runs no scripts in a README, so the frames are stored as GIF files, and the first frame as a PNG for people who asked their system for less motion:

| Layout | Pictures in `docs/assets/` |
|---|---|
| `wide.svg` | `banner.gif`, `banner.png` |
| `phone.svg` | `banner-mobile.gif`, `banner-mobile.png` |

- The layouts hold every word and box, without the blood. [`scripts/pictures.py`](../pictures.py) draws them. To change a word, change it there.
- `scene.html` is the scene. The letters of the title, the streams, the drops and the pools are one signed distance field, lit and broken into dots by an ordered dither in four inks. Everything is a function of the time inside the loop, so the last frame meets the first.
- `render.py` opens the scene in a browser without a window, asks for every frame and writes the pictures. All frames share one palette, and a frame stores only the pixels that changed.

## Make the pictures again

```sh
pip install playwright pillow numpy
playwright install chromium-headless-shell
python scripts/banner/render.py
```

`render.py wide` makes only the wide ones. `--delay 3` gives 33 frames a second instead of 25, and larger files. `--browser PATH` uses a Chromium that is already there. The script stops if the loop does not close, or if a sample of the frames reads back with other pixels.

`T` in `scene.html` and `LOOP` in `render.py` are the length of the loop in seconds and must stay the same.

## Fonts

The pictures and layouts need no font: every letter is an outline. Only `scripts/pictures.py` needs the two fonts, [League Gothic](https://github.com/theleagueof/league-gothic) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL Open Font License 1.1. They are not in this repository.
