"""Every move of a rigged buddy on one picture, ten moments each, as Banada draws it.

    cargo build -p banada-ui --example buddy3d
    ./target/debug/examples/buddy3d <frames folder> otter.glb
    python clip_sheet.py <frames folder> otter otter-sheet.png      # needs pillow"""
import sys, glob, os
from PIL import Image, ImageDraw
folder, who, out = sys.argv[1:]; N, Z = 10, 180
clips = sorted({os.path.basename(f)[len(who) + 1:].rsplit('-', 1)[0] for f in glob.glob(f'{folder}/{who}-*-*.png')})
S = Image.new('RGB', (N * Z, len(clips) * Z), '#070b1f')
for r, c in enumerate(clips):
    fs = sorted(glob.glob(f'{folder}/{who}-{c}-[0-9]*.png'))
    for i in range(N): a = Image.open(fs[i * len(fs) // N]).resize((Z, Z)); S.paste(a, (i * Z, r * Z), a)
    ImageDraw.Draw(S).text((4, r * Z + 4), f'{c} {len(fs) / 12:.1f} s', fill='white')
S.save(out)
