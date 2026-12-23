# The explainer film

The film under "The idea in 30 seconds": 32.4 seconds, no sound, and the end meets the start. WebGL2 shaders draw it frame by frame. GitHub runs no scripts in a README, so the frames are stored as GIF files, and six scenes as a PNG for people who asked their system for less motion:

| Layout | Pictures in `docs/assets/` |
|---|---|
| `wide` | `explainer.gif`, `explainer-still.png` |
| `phone` | `explainer-mobile.gif`, `explainer-mobile-still.png` |

- `scene.html` is the film: words, times, both layouts and the shaders. One drop falls through seven places. Everything is a function of the time.
- `render.py` opens it in a browser without a window, asks for every frame and writes the pictures. It uses the GIF writer of [`scripts/banner/`](../banner/README.md).

When you change what the film says, change its alt text in the README of the repository too.

## Make the pictures again

```sh
pip install playwright pillow numpy
playwright install chromium-headless-shell
python scripts/explainer/render.py FONTS
```

`FONTS` is a folder with `LeagueGothic.ttf` and `JetBrainsMono.ttf`. The top of [`scripts/pictures.py`](../pictures.py) has their addresses and checksums. Both are under the SIL Open Font License 1.1, and neither is in this repository.

`--still` makes only the still pictures, in seconds. `--angle d3d11` draws with the graphics card on Windows; the pictures in the repository were made that way. Drawn by the processor, up to about 3% of the pixels in a scene differ, in the dots of the blood.
