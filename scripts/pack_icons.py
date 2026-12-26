#!/usr/bin/env python3
"""Puts the neon icons in the app: pack_icons.py FOLDER

FOLDER is what scripts/neon_icons/pack.js drew (NAME.png and NAME.small.png).
Writes them to assets/places, their rows in ui/src/sticker/files.rs (the other
stickers' rows stay as they are) and ui/src/sticker/small.rs. Needs Pillow."""
import json, pathlib, re, sys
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
        lone = not (pathlib.Path(folder) / f"{name}.small.png").exists()
        for png in [f"{name}.png"] + ([] if lone else [f"{name}.small.png"]):
            save(pathlib.Path(folder) / png)
        # As wide in units as the picture it takes the place of.
        old = re.search(r"size: \[([\d.]+), .*unit: ([\d.]+)", rows.get(v, ""))
        # Square for the blocks; the shell is wider than it is tall.
        wide, tall = Image.open(pathlib.Path(folder) / f"{name}.png").size
        unit = round(wide / (float(old[1]) / float(old[2])), 3) if old else 15.0
        enum.add(v)
        rows[v] = f'Made {{ png: include_bytes!("../../../assets/places/{name}.png"), size: [{wide}.0, {tall}.0], foot: [{wide / 2:.1f}, {tall - 10}.0], unit: {unit} }}'
        if not lone:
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
    moving = json.loads((pathlib.Path(folder) / "moving.json").read_text())
    arms = ""
    for name, kinds in sorted(moving.items()):
        parts = ""
        for i, kind in enumerate(kinds):
            left, top, right, bottom = Image.open(pathlib.Path(folder) / f"{name}-part{i}.png").getchannel("A").getbbox()
            parts += f"            Piece {{ picture: Sticker::{variant(f'{name}-part{i}')}, kind: Kind::{kind.title()}, at: [{(left + right) / 512:.3f}, {(top + bottom) / 512:.3f}] }},\n"
        arms += f"        Sticker::{variant(name)} => Moving {{ base: Sticker::{variant(name + '-base')}, pieces: &[\n{parts}        ] }},\n"
    (ROOT / "ui/src/sticker/moving.rs").write_text(
        "//! Written by scripts/pack_icons.py: the icons that come in pieces, so that they can play.\n\nuse super::Sticker;\n\n"
        "#[derive(Clone, Copy, PartialEq, Eq, Debug)]\npub enum Kind {\n    Card,\n    Stack,\n    /// What falls through the icon.\n    Drop,\n}\n\n"
        "/// One piece, drawn exactly over the whole icon. `at`: its middle, as parts of the picture.\n"
        "pub struct Piece {\n    pub picture: Sticker,\n    pub kind: Kind,\n    pub at: [f32; 2],\n}\n\n"
        "/// An icon as its block and the pieces on it, back to front.\npub struct Moving {\n    pub base: Sticker,\n    pub pieces: &'static [Piece],\n}\n\n"
        "pub fn moving(what: Sticker) -> Option<Moving> {\n    Some(match what {\n" + arms + "        _ => return None,\n    })\n}\n")
    print(len(names), "icons")


main(sys.argv[1])
