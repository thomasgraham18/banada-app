#!/usr/bin/env python3
"""Puts the neon icons in the app: pack_icons.py FOLDER

FOLDER is what scripts/neon_icons/pack.js drew (NAME.png and NAME.small.png).
Writes them to assets/places, their rows in ui/src/sticker/files.rs (the other
stickers' rows stay as they are) and ui/src/sticker/small.rs. Needs Pillow."""
import pathlib, re, sys
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "places"
FILES = ROOT / "ui/src/sticker/files.rs"


def variant(name):
    return "".join(w[:1].upper() + w[1:] for w in name.split("-"))


def save(png):
    im = Image.open(png).convert("RGBA")
    im.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(OUT / png.name, optimize=True)


def main(folder):
    text = FILES.read_text()
    names = sorted(p.stem for p in pathlib.Path(folder).glob("*.png") if not p.stem.endswith(".small"))
    enum = set(re.findall(r"^        Sticker::(\w+),$", text, re.M))
    rows = dict(re.findall(r"^            Sticker::(\w+) => (Made \{.*\}),$", text, re.M))
    small = ""
    for name in names:
        v = variant(name)
        for png in (f"{name}.png", f"{name}.small.png"):
            save(pathlib.Path(folder) / png)
        # As wide in units as the picture it takes the place of.
        old = re.search(r"size: \[([\d.]+), .*unit: ([\d.]+)", rows.get(v, ""))
        unit = round(256 / (float(old[1]) / float(old[2])), 3) if old else 15.0
        enum.add(v)
        rows[v] = f'Made {{ png: include_bytes!("../../../assets/places/{name}.png"), size: [256.0, 256.0], foot: [128.0, 246.0], unit: {unit} }}'
        small += f'        Sticker::{v} => include_bytes!("../../../assets/places/{name}.small.png"),\n'
    all_ = sorted(enum)
    head = text[: text.index("pub enum Sticker {")]
    text = head + "pub enum Sticker {\n" + "".join(f"    {v},\n" for v in all_) + "}\n\n"
    text += "impl Sticker {\n    pub const ALL: &'static [Sticker] = &[\n" + "".join(f"        Sticker::{v},\n" for v in all_) + "    ];\n\n"
    text += "    pub(super) fn made(self) -> Made {\n        match self {\n" + "".join(f"            Sticker::{v} => {rows[v]},\n" for v in all_) + "        }\n    }\n}\n"
    FILES.write_text(text)
    (ROOT / "ui/src/sticker/small.rs").write_text(
        "//! Written by scripts/pack_icons.py: the neon icons' simpler drawings, for small sizes.\n\nuse super::Sticker;\n\n"
        "pub(super) fn small(what: Sticker) -> Option<&'static [u8]> {\n    Some(match what {\n" + small + "        _ => return None,\n    })\n}\n")
    print(len(names), "icons")


main(sys.argv[1])
