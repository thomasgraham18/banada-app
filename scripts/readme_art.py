"""Draws the README's banner (assets/readme/banner.svg): Banada's cube with the
fire on, in slow snow. The letters become paths, because GitHub shows SVGs
without our fonts. The cube is the app's own icon.

    pip install fonttools
    python scripts/readme_art.py
"""
import random
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "ui/assets/fonts"
OUT = ROOT / "assets/readme"
GROUND, CORAL_GLOW = "#070B1F", "#FF6A5C"
MINT, AMBER, VIOLET, WARM_WHITE = "#5EF2C2", "#FFB36B", "#B49CFF", "#FFF3E0"


def words(text, font, size, x, y, color, spacing=0.0):
    """Text as one path, centred on x with its baseline on y."""
    f = TTFont(FONTS / font)
    glyphs, cmap, k = f.getGlyphSet(), f.getBestCmap(), size / f["head"].unitsPerEm
    out, at = [], 0.0
    for c in text:
        g = glyphs[cmap[ord(c)]]
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.0f}")
        g.draw(pen)
        out.append(f'<path transform="translate({at:.1f} 0)" d="{pen.getCommands()}"/>')
        at += g.width + spacing * size / k
    left = x - (at - spacing * size / k) * k / 2
    return f'<g fill="{color}" transform="translate({left:.1f} {y}) scale({k:.5f} {-k:.5f})">{"".join(out)}</g>'


def glow(name, color, size, strength):
    return (f'<filter id="{name}" x="-40%" y="-60%" width="180%" height="220%"><feGaussianBlur in="SourceAlpha" stdDeviation="{size}" '
            f'result="b"/><feFlood flood-color="{color}" flood-opacity="{strength}"/><feComposite in2="b" operator="in" result="g"/>'
            f'<feMerge><feMergeNode in="g"/><feMergeNode in="SourceGraphic"/></feMerge></filter>')


def snow(w, h):
    """Slow snow. It loops without a seam, and stands still for who asked for less motion."""
    rnd = random.Random(21)
    out = ""
    for size, count, seconds in ((1.2, 46, 38), (1.9, 26, 26), (2.8, 12, 18)):
        dots = [(rnd.randrange(w), rnd.randrange(h)) for _ in range(count)]
        flakes = "".join(f'<circle cx="{x}" cy="{y + up}" r="{size}"/>' for x, y in dots for up in (0, -h))
        out += f'<g class="snow" style="animation-duration:{seconds}s">{flakes}</g>'
    return f'<g fill="{WARM_WHITE}" opacity=".55">{out}</g>'


def banner():
    w, h = 1280, 560
    label = "Banada, the cozy blackjack igloo"
    cube = (ROOT / "assets/brand/neon-cubes/banada.svg").read_text(encoding="utf-8")
    cube = cube.replace('width="256" height="256"', f'x="{w / 2 - 125}" y="52" width="250" height="250"', 1)
    aurora = (f'<g fill="none" stroke-width="2.5" opacity=".4"><path d="M0 118 Q200 40 420 92 T860 74 T1280 96" stroke="{MINT}"/>'
              f'<path d="M0 146 Q200 68 420 120 T860 102 T1280 124" stroke="{VIOLET}"/></g>')
    hills = (f'<path d="M0 330 L120 268 L210 306 L330 236 L450 300 L560 270 L700 304 L820 262 L950 308 L1070 240 L1180 298 L1280 262 V{h} H0 Z" '
             f'fill="#0B1233" stroke="#26336E" stroke-width="2"/>')
    warm = (f'<radialGradient id="fire"><stop offset="0" stop-color="{AMBER}" stop-opacity=".5"/><stop offset=".45" stop-color="{AMBER}" stop-opacity=".16"/>'
            f'<stop offset="1" stop-color="{AMBER}" stop-opacity="0"/></radialGradient>')
    style = ("<style>.snow{animation:fall linear infinite}.fire{animation:flicker 7s ease-in-out infinite}"
             f"@keyframes fall{{to{{transform:translateY({h}px)}}}}"
             "@keyframes flicker{0%,100%{opacity:.8}22%{opacity:1}38%{opacity:.86}61%{opacity:.98}80%{opacity:.76}}"
             "@media (prefers-reduced-motion:reduce){.snow,.fire{animation:none}}</style>")
    title = f'<g filter="url(#title)">{words("Banada", "Yellowtail-Regular.ttf", 138, w / 2, 430, WARM_WHITE)}</g>'
    tag = words("the cozy blackjack igloo", "DMSans-Medium.ttf", 32, w / 2, 496, AMBER, 0.02)
    (OUT / "banner.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="{label}">{style}'
        f'<defs>{warm}{glow("title", CORAL_GLOW, 7, 0.8)}</defs><rect width="{w}" height="{h}" fill="{GROUND}"/>{aurora}{hills}'
        f'<ellipse class="fire" cx="{w / 2}" cy="222" rx="430" ry="230" fill="url(#fire)"/>{snow(w, h)}{cube}{title}{tag}</svg>\n',
        encoding="utf-8", newline="\n")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    banner()
