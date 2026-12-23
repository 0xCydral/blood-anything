"""Draws docs/how-it-works*.svg, and the layouts of the moving banner: scripts/banner/wide.svg and phone.svg.

    pip install fonttools
    python3 scripts/pictures.py FONTS        (FONTS is a folder with the two files below)

Black, grey and blood red, and every letter is an outline, so the pictures need no font. The same fonts give the same
files, byte for byte. The fonts are not in this repository. Both are under the SIL Open Font License 1.1:

    LeagueGothic.ttf    League Gothic, https://github.com/theleagueof/league-gothic
        https://raw.githubusercontent.com/google/fonts/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/leaguegothic/LeagueGothic%5Bwdth%5D.ttf
        sha256 3b0e998c9a0034222394ffecdd383e6948259ad037b95555b139a217629ce1d0
    JetBrainsMono.ttf   JetBrains Mono, https://github.com/JetBrains/JetBrainsMono
        https://raw.githubusercontent.com/google/fonts/5b2a790a0441798066e4271b1052c4aa2237eeee/ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf
        sha256 48715a42ec242c21e9f02692891e147d022299a52e48d5e413e1a942193ffeda
"""
import random, sys
from pathlib import Path
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

if len(sys.argv) != 2:
    sys.exit(__doc__)
FONTS, DOCS = Path(sys.argv[1]), Path(__file__).resolve().parent.parent / "docs"
BG, INK, SOFT, DIM, RED, HOT = "#0a0a0a", "#f2f2f2", "#a0a0a0", "#505050", "#dc1f3a", "#ff4258"
F = {}
for key, file, loc in (("t", "LeagueGothic.ttf", None), ("b", "JetBrainsMono.ttf", {"wght": 700}), ("r", "JetBrainsMono.ttf", {"wght": 500})):
    f = TTFont(FONTS / file)
    F[key] = (f.getGlyphSet(location=loc) if loc else f.getGlyphSet(), f.getBestCmap(), f["head"].unitsPerEm, f["OS/2"].sCapHeight)
BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]


class Pic:
    def __init__(s, w, h, title, desc, seed):
        s.w, s.h, s.title, s.desc, s.defs, s.ids, s.body, s.rnd = w, h, title, desc, [], {}, [], random.Random(seed)

    def add(s, x): s.body.append(x)

    def text(s, x, y, text, size, fill, font="r", anchor="start"):
        gs, cmap, em, _ = F[font]; k = size / em
        width = sum(gs[cmap[ord(c)]].width for c in text) * k
        if anchor == "middle": x -= width / 2
        out, at = [], 0
        for c in text:
            g = gs[cmap[ord(c)]]
            if c != " ":
                if (font, c) not in s.ids:
                    s.ids[font, c] = f"g{len(s.ids)}"
                    pen = SVGPathPen(gs, ntos=lambda v: f"{round(v)}"); g.draw(pen)
                    s.defs.append(f'<path id="{s.ids[font, c]}" d="{pen.getCommands()}"/>')
                out.append(f'<use x="{at:g}" href="#{s.ids[font, c]}"/>')
            at += round(g.width)
        s.add(f'<g fill="{fill}" transform="translate({x:.1f} {y:g}) scale({k:.4f} -{k:.4f})">{"".join(out)}</g>')
        return x + width

    def torn(s, x, y, w, h, fill=RED, rough=4):
        """A box whose edges step in and out, like ink from a dry marker."""
        r, pts = s.rnd, []
        def edge(length):
            at, out = 0, []
            while at < length:
                step = min(r.choice((6, 9, 14, 22, 31)), length - at); d = r.choice((0, 0, 1, 2, rough))
                out += [(at, d), (at + step, d)]; at += step
            return out
        pts += [(x + a, y + d) for a, d in edge(w)] + [(x + w - d, y + a) for a, d in edge(h)]
        pts += [(x + w - a, y + h - d) for a, d in edge(w)] + [(x + d, y + h - a) for a, d in edge(h)]
        s.add(f'<path fill="{fill}" d="M{" ".join(f"{a:g} {b:g}" for a, b in pts)}Z"/>')

    def dither(s, x, y, w, h, px, tone, fill=RED):
        """Ordered dither: tone(u, v) between 0 and 1 is how much of the ink stays."""
        d = []
        for j in range(int(h // px)):
            run = None
            for i in range(int(w // px) + 1):
                on = i < w // px and tone((i + .5) * px / w, (j + .5) * px / h) > (BAYER[j % 4][i % 4] + .5) / 16
                if on and run is None: run = i
                if not on and run is not None:
                    d.append(f"M{x + run * px:g} {y + j * px:g}h{(i - run) * px:g}v{px}h-{(i - run) * px:g}z"); run = None
        s.add(f'<path fill="{fill}" d="{"".join(d)}"/>')

    def hatch(s, x, y, w, h):
        if "hatch" not in s.ids:
            s.ids["hatch"] = 1
            s.defs.append(f'<pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse"><path d="M-2 10L10 -2M-2 2L2 -2M6 10L10 6" stroke="{DIM}" stroke-width="1.6"/></pattern>')
        s.add(f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" fill="url(#hatch)"/>')

    def save(s, name):
        (DOCS / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="{s.w}" height="{s.h}" viewBox="0 0 {s.w} {s.h}" role="img" aria-labelledby="t d">'
            f'<!-- letters outlined from League Gothic and JetBrains Mono, both OFL -->\n<title id="t">{s.title}</title>\n<desc id="d">{s.desc}</desc>\n<defs>{"".join(s.defs)}</defs>\n'
            f'<rect width="{s.w}" height="{s.h}" fill="{BG}"/>\n' + "\n".join(s.body) + "\n</svg>\n", encoding="utf-8", newline="\n")


def words(p, x, y, size, parts):
    """A line of text; a part in a tuple stands in a torn red box."""
    cw = size * .6
    for part in parts:
        if isinstance(part, tuple):
            t = part[0]; p.torn(x, y - size * .95, len(t) * cw + size * .6, size * 1.3); p.text(x + size * .3, y, t, size, BG, "b"); x += len(t) * cw + size * .6
        else: x = p.text(x, y, part, size, INK, "b")


REELS = [["idea"], ["python", "js", "c"], ["go", "c", "js"], ["lua", "python", "go"]]  # what a box on top shows in turn


def columns(p, first, w, gap, top, low, h, size, sign):
    """Sources on top, boxes of blood below. The scene moves what is in the groups, so each group says where it stands."""
    for i, reel in enumerate(REELS):
        x = first + i * (w + gap); mid = x + w / 2; page = i == 0; y = top + h / 2; cw = size * .6
        if not page: p.hatch(x, top, w, h)
        p.add(f'<rect x="{x + 1:g}" y="{top + 1}" width="{w - 2}" height="{h - 2}" fill="none" stroke="{INK if page else SOFT}" stroke-width="2"' + (' stroke-dasharray="8 6"' if page else "") + "/>")
        p.add(f'<g class="column" data-x="{x:g}" data-w="{w}" data-top="{top}" data-low="{low}" data-h="{h}" data-sign="{sign}"/>')
        for text in reel:
            tw = len(text) * cw; left = mid - tw / 2 - (size * .35 if page else 0)
            p.add(f'<g class="source" data-col="{i}" data-left="{left:.1f}" data-step="{cw:.2f}" data-n="{len(text)}" data-top="{y - size * .5:.1f}" data-size="{size}">')
            if not page: p.add(f'<rect x="{mid - tw / 2 - size * .3:.1f}" y="{y - size * .62:.1f}" width="{tw + size * .6:.1f}" height="{size * 1.24:.1f}" fill="{BG}"/>')
            p.text(left, y + size * .33, text, size, INK, "b"); p.add("</g>")
        size2 = size * 1.12
        p.add(f'<g class="result" data-top="{low + h / 2 - size2 * .4:.1f}">'); p.text(mid, low + h / 2 + size2 * .35, ".blood", size2, BG, "b", "middle"); p.add("</g>")


# The banner moves: scripts/banner/render.py makes it from these two layouts.
PROMISE = [("WRITE",), " anything new, ", ("PORT",), " anything old,"], [("CHECKED",), " either way."]
D = "The layout of the moving banner. All its boxes and words, without the blood."
p = Pic(1600, 400, "blood-anything", D, 7)
p.add('<g class="title">'); p.text(60, 198, "BLOOD-ANYTHING", 176, RED, "t"); p.add("</g>")
for y, line in zip((284, 337), PROMISE): words(p, 64, y, 34, line)
columns(p, 976, 128, 16, 58, 270, 72, 28, 18)
p.save("../scripts/banner/wide.svg")
p = Pic(720, 540, "blood-anything", D, 11)
p.add('<g class="title">'); p.text(32, 126, "BLOOD-ANYTHING", 138, RED, "t"); p.add("</g>")
for y, line in zip((186, 230), PROMISE): words(p, 34, y, 27, line)
columns(p, 34, 151, 16, 264, 414, 68, 32, 19)
p.save("../scripts/banner/phone.svg")

DESC = "Two ways in. Something new starts with an idea: examples and rules are written before the code. Something old starts with the original function: its answers are recorded and locked. Your agent writes the code in Blood. The check builds it with the real compiler and compares it on known and on fresh inputs. When every check agrees, it says PASS and lists what it did not test. A wrong answer goes back to the code, with the input that caused it."


def box(p, x, y, w, h, title, lines, kind, size, sub):
    step, col = sub * 1.45, {"plain": INK, "grey": SOFT, "red": RED, "both": RED, "pass": RED}[kind]
    if kind == "grey": p.hatch(x, y, w, h)
    if kind == "both": p.hatch(x, y, w / 2, h); p.dither(x + w / 2, y, w / 2, h, 4, lambda u, v: .30 + .25 * u)
    if kind == "red": p.dither(x, y, w, h, 4, lambda u, v: .42)
    if kind == "pass": p.torn(x - 2, y - 2, w + 4, h + 4, rough=5)
    else:
        i = 9; p.add(f'<rect x="{x + i}" y="{y + i}" width="{w - 2 * i}" height="{h - 2 * i}" fill="{BG}"/><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="none" stroke="{col}" stroke-width="2"/>')
    y0 = y + h / 2 - len(lines) * step / 2 + size * .36
    p.text(x + w / 2, y0, title, size, BG if kind == "pass" else HOT if kind == "red" else INK, "b", "middle")
    for n, t in enumerate(lines): p.text(x + w / 2, y0 + step * (n + 1) + 2, t, sub, BG if kind == "pass" else SOFT if kind != "both" else INK, "b" if kind == "pass" else "r", "middle")


def wire(p, pts, col, dash=False):
    """A square-cornered line with an arrow head at its end."""
    (a, b), (x, y) = pts[-2:]; dx, dy = (x > a) - (x < a), (y > b) - (y < b); t = 10
    line = pts[:-1] + [(x - dx * t, y - dy * t)]
    p.add(f'<path d="M{" L".join(f"{u} {v}" for u, v in line)}" fill="none" stroke="{col}" stroke-width="2"{" stroke-dasharray=" + chr(34) + "6 5" + chr(34) if dash else ""}/>'
          f'<path d="M{x} {y}L{x - dx * t - dy * 6} {y - dy * t - dx * 6}L{x - dx * t + dy * 6} {y - dy * t + dx * 6}Z" fill="{col}"/>')


p = Pic(960, 372, "How blood-anything checks code", DESC, 3)
p.text(24, 36, "WRITE SOMETHING NEW", 14, INK, "b"); p.text(24, 228, "PORT SOMETHING OLD", 14, SOFT, "b")
box(p, 24, 52, 160, 100, "IDEA", ["what it must do"], "plain", 18, 14)
box(p, 212, 52, 160, 100, "EXAMPLES", ["and rules, before", "the code"], "plain", 18, 14)
box(p, 24, 244, 160, 100, "ORIGINAL", ["stays as it is"], "grey", 18, 14)
box(p, 212, 244, 160, 100, "RECORDING", ["its answers,", "locked"], "grey", 18, 14)
box(p, 400, 144, 160, 108, "CODE", ["in Blood,", "by your agent"], "red", 18, 14)
box(p, 588, 132, 160, 132, "CHECK", ["real compiler,", "known answers,", "fresh inputs"], "both", 18, 14)
box(p, 782, 142, 154, 112, "PASS", ["and a list of", "what it did", "not test"], "pass", 26, 14)
wire(p, [(184, 102), (212, 102)], INK); wire(p, [(372, 102), (450, 102), (450, 144)], INK)
wire(p, [(184, 294), (212, 294)], SOFT); wire(p, [(372, 294), (430, 294), (430, 252)], SOFT)
wire(p, [(560, 198), (588, 198)], RED); wire(p, [(748, 198), (780, 198)], RED)
wire(p, [(668, 264), (668, 312), (510, 312), (510, 252)], HOT, True)
p.text(640, 340, "a wrong answer goes back, with the input that caused it", 14, INK, "r", "middle")
p.save("how-it-works.svg")

p = Pic(480, 870, "How blood-anything checks code", DESC, 5)
p.text(20, 34, "WRITE NEW", 19, INK, "b"); p.text(254, 34, "PORT OLD", 19, SOFT, "b")
box(p, 20, 50, 206, 100, "IDEA", ["what it must do"], "plain", 23, 19); box(p, 20, 186, 206, 116, "EXAMPLES", ["and rules,", "before the code"], "plain", 23, 19)
box(p, 254, 50, 206, 100, "ORIGINAL", ["stays as it is"], "grey", 23, 19); box(p, 254, 186, 206, 116, "RECORDING", ["its answers,", "locked"], "grey", 23, 19)
box(p, 60, 354, 360, 104, "CODE", ["in Blood, by your agent"], "red", 23, 19)
box(p, 60, 502, 360, 150, "CHECK", ["real compiler,", "known answers, fresh inputs"], "both", 23, 19)
box(p, 60, 710, 360, 128, "PASS", ["and a list of", "what it did not test"], "pass", 34, 19)
wire(p, [(123, 150), (123, 186)], INK); wire(p, [(123, 302), (123, 354)], INK); wire(p, [(357, 150), (357, 186)], SOFT); wire(p, [(357, 302), (357, 354)], SOFT)
wire(p, [(240, 458), (240, 502)], RED); wire(p, [(240, 652), (240, 708)], RED)
p.save("how-it-works-mobile.svg")
