"""Draws the README's banner and colour strip (assets/readme/*.svg) in the
"Line Igloo" look. The letters become paths, because GitHub shows SVGs without
our fonts. The buddies come straight from ui/src/buddy_art.rs.

    pip install fonttools
    python scripts/readme_art.py
"""
import re
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "ui/assets/fonts"
OUT = ROOT / "assets/readme"
GROUND, CYAN, CORAL, CORAL_GLOW = "#070B1F", "#7FF0FF", "#FF8A7A", "#FF6A5C"
MINT, AMBER, VIOLET, WARM_WHITE = "#5EF2C2", "#FFB36B", "#B49CFF", "#FFF3E0"
TEXT_BODY, MUTED = "#B6C0EA", "#8A96C8"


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


def buddy(species, color, accent, x, ground, size):
    art = (ROOT / "ui/src/buddy_art.rs").read_text(encoding="utf-8")
    lines = re.search(rf'Species::{species} => r##"(.*?)"##', art).group(1).replace("ACC", accent)
    k = size / 120
    return (f'<g filter="url(#{color[1:]})"><g transform="translate({x} {ground - 106 * k:.1f}) scale({k:.3f})" color="{color}" stroke="{color}" '
            f'fill="{GROUND}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">{lines}</g></g>')


def banner():
    w, h, ground = 1280, 520, 300
    igloo = (f'<g transform="translate(460 {ground - 183})" fill="none" stroke-linecap="round" filter="url(#{CYAN[1:]})">'
             f'<path d="M10 180 A170 170 0 0 1 350 180" stroke="{CYAN}" stroke-width="3"/>'
             f'<path d="M50 180 A130 130 0 0 1 310 180" stroke="{CYAN}" stroke-width="2" opacity=".6"/>'
             f'<path d="M90 180 A90 90 0 0 1 270 180" stroke="{CYAN}" stroke-width="2" opacity=".45"/>'
             f'<path d="M180 10 V180" stroke="{CYAN}" stroke-width="1.5" opacity=".4"/></g>'
             f'<g transform="translate(460 {ground - 183})" fill="none" stroke-linecap="round" filter="url(#{CORAL[1:]})">'
             f'<path d="M225 180 V130 A37 37 0 0 1 299 130 V180" stroke="{CORAL}" stroke-width="3"/>'
             f'<path d="M243 180 V136 A19 19 0 0 1 281 136 V180" stroke="{CORAL}" stroke-width="2.5"/></g>')
    # A plain rectangle, not a line: a glow filter needs a box with a height.
    line = f'<rect x="130" y="{ground}" width="1020" height="3" fill="{VIOLET}" filter="url(#line)"/>'
    sky = "".join(f'<circle cx="{x}" cy="{y}" r="1.3"/>' for x, y in
                  [(92, 70), (188, 128), (262, 58), (352, 112), (420, 44), (874, 62), (958, 118), (1046, 50), (1120, 132), (1196, 78)])
    aurora = (f'<g fill="none" stroke-width="2" opacity=".45"><path d="M60 118 Q230 40 420 92 T800 74 T1220 96" stroke="{MINT}"/>'
              f'<path d="M60 142 Q230 64 420 116 T800 98 T1220 120" stroke="{VIOLET}"/></g>')
    friends = "".join([
        buddy("Bear", CYAN, MINT, 150, ground, 118), buddy("Penguin", AMBER, MINT, 262, ground, 92), buddy("Owl", VIOLET, AMBER, 356, ground, 82),
        buddy("Fox", VIOLET, AMBER, 838, ground, 98), buddy("Seal", MINT, VIOLET, 940, ground, 92), buddy("Hare", CORAL, CYAN, 1046, ground, 84),
    ])
    glows = "".join(glow(c[1:], c, 6, 0.6) for c in (CYAN, CORAL, VIOLET, MINT, AMBER))
    glows += glow("title", CORAL_GLOW, 7, 0.95) + f'<filter id="line" x="-5%" y="-900%" width="110%" height="1900%"><feGaussianBlur stdDeviation="5" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>'
    title = f'<g filter="url(#title)">{words("Banada", "Yellowtail-Regular.ttf", 120, w / 2, 412, WARM_WHITE)}</g>'
    tag = words("GAME MODS FOR YOUR FRIENDS, IN ONE CLICK", "DMMono-Medium.ttf", 19, w / 2, 470, CYAN, 0.2)
    (OUT / "banner.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Banada: game mods for your friends, in one click">'
        f'<defs>{glows}</defs><rect width="{w}" height="{h}" fill="{GROUND}"/><g fill="{WARM_WHITE}" opacity=".7">{sky}</g>{aurora}{igloo}{line}{friends}{title}{tag}</svg>\n',
        encoding="utf-8", newline="\n")


def colours():
    all_ = [("GROUND", GROUND, "THE NIGHT"), ("CYAN", CYAN, "LINES"), ("CORAL", CORAL, "THE ONE BUTTON"), ("MINT", MINT, "DONE"),
            ("AMBER", AMBER, "WAITING"), ("VIOLET", VIOLET, "THE SNOW LINE"), ("WARM WHITE", WARM_WHITE, "TITLES")]
    each, h = 180, 150
    w = each * len(all_)
    out = "".join(glow(f"c{i}", c, 5, 0.6) for i, (_, c, _) in enumerate(all_))
    out = f'<defs>{out}</defs><rect width="{w}" height="{h}" fill="{GROUND}"/>'
    for i, (name, c, use) in enumerate(all_):
        x = each * i + each / 2
        ring = MUTED if c == GROUND else c
        out += f'<circle cx="{x}" cy="46" r="20" fill="none" stroke="{ring}" stroke-width="2.5" filter="url(#c{i})"/><circle cx="{x}" cy="46" r="11" fill="{c}"/>'
        out += words(name, "DMMono-Medium.ttf", 13, x, 96, WARM_WHITE, 0.12) + words(use, "DMMono-Regular.ttf", 10.5, x, 118, TEXT_BODY, 0.1)
    (OUT / "colours.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="The Line Igloo colours">{out}</svg>\n',
                                     encoding="utf-8", newline="\n")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    banner()
    colours()
