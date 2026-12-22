#!/usr/bin/env python3
"""Packs the places and things made in Blender for the app: pack_places.py FOLDER

FOLDER is what places.py drew (NAME.png beside NAME.json, also in folders inside).
Writes assets/places/*.png (256 colours, which flat paint never misses) and
ui/src/sticker/files.rs. Needs Pillow."""
import json, pathlib, sys
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "places"


def variant(name):
    return "".join(w[:1].upper() + w[1:] for w in name.split("-"))


def main(folder):
    OUT.mkdir(exist_ok=True)
    rows = []
    for png in sorted(pathlib.Path(folder).rglob("*.png"), key=lambda p: p.stem):
        info = json.loads(png.with_suffix(".json").read_text())
        im = Image.open(png).convert("RGBA").quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE)
        im.save(OUT / png.name, optimize=True)
        rows.append((variant(png.stem), png.name, info["size"], info["foot"], info["unit"]))
    f = lambda v: repr(float(v))
    text = "//! Written by scripts/pack_places.py: each sticker's picture, its size, where the\n//! thing's own foot is in it, and how many pixels one of its units is.\n\nuse super::Made;\n\n"
    text += "#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]\npub enum Sticker {\n" + "".join(f"    {v},\n" for v, *_ in rows) + "}\n\n"
    text += "impl Sticker {\n    pub const ALL: &'static [Sticker] = &[\n" + "".join(f"        Sticker::{v},\n" for v, *_ in rows) + "    ];\n\n"
    text += "    pub(super) fn made(self) -> Made {\n        match self {\n"
    for v, file, size, foot, unit in rows:
        text += f"            Sticker::{v} => Made {{ png: include_bytes!(\"../../../assets/places/{file}\"), size: [{f(size[0])}, {f(size[1])}], foot: [{f(foot[0])}, {f(foot[1])}], unit: {f(unit)} }},\n"
    text += "        }\n    }\n}\n"
    (ROOT / "ui/src/sticker/files.rs").write_text(text)
    print(len(rows), "stickers,", sum(p.stat().st_size for p in OUT.glob("*.png")) // 1024, "KB")


main(sys.argv[1])
