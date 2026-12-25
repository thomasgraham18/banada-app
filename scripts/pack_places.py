#!/usr/bin/env python3
"""Packs places and things for the app: pack_places.py FOLDER

FOLDER holds NAME.png beside NAME.json (size, foot, unit), also in folders
inside: from places.py (Blender) or reference/neon-village/render.js (blocks).
Each is added, or takes the place of the one of that name; the rest stay.
Writes assets/places/*.png (256 colours) and ui/src/sticker/files.rs. Needs Pillow."""
import json, pathlib, re, sys
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "places"
FILES = ROOT / "ui/src/sticker/files.rs"
ROW = re.compile(r'Sticker::(\w+) => Made \{ png: include_bytes!\("[^"]*/([^"/]+)"\), size: \[([^\]]+)\], foot: \[([^\]]+)\], unit: ([\d.]+) \}')


def variant(name):
    return "".join(w[:1].upper() + w[1:] for w in name.split("-"))


def main(folder):
    pair = lambda text: [float(v) for v in text.split(",")]
    rows = {file: (v, pair(size), pair(foot), float(unit)) for v, file, size, foot, unit in ROW.findall(FILES.read_text())}
    new = sorted(pathlib.Path(folder).rglob("*.png"), key=lambda p: p.stem)
    for png in new:
        info = json.loads(png.with_suffix(".json").read_text())
        im = Image.open(png).convert("RGBA").quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE)
        im.save(OUT / png.name, optimize=True)
        rows[png.name] = (variant(png.stem), info["size"], info["foot"], info["unit"])
    rows = [(v, file, *rest) for file, (v, *rest) in sorted(rows.items(), key=lambda r: r[0].removesuffix(".png"))]
    f = lambda v: repr(float(v))
    text = "//! Written by scripts/pack_places.py: each sticker's picture, its size, where the\n//! thing's own foot is in it, and how many pixels one of its units is.\n\nuse super::Made;\n\n"
    text += "#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]\npub enum Sticker {\n" + "".join(f"    {v},\n" for v, *_ in rows) + "}\n\n"
    text += "impl Sticker {\n    pub const ALL: &'static [Sticker] = &[\n" + "".join(f"        Sticker::{v},\n" for v, *_ in rows) + "    ];\n\n"
    text += "    pub(super) fn made(self) -> Made {\n        match self {\n"
    for v, file, size, foot, unit in rows:
        text += f"            Sticker::{v} => Made {{ png: include_bytes!(\"../../../assets/places/{file}\"), size: [{f(size[0])}, {f(size[1])}], foot: [{f(foot[0])}, {f(foot[1])}], unit: {f(unit)} }},\n"
    text += "        }\n    }\n}\n"
    FILES.write_text(text)
    print(len(new), "new of", len(rows), "stickers,", sum(p.stat().st_size for p in OUT.glob("*.png")) // 1024, "KB")


main(sys.argv[1])
