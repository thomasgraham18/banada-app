# Puts the logos in assets/brand/ where the apps and installers look for them.
# Needs Pillow (`pip install pillow`).
#
#   python scripts/icons.py
#
# The neon cubes are the apps' icons, one colour each (assets/brand/neon-cubes/, drawn
# by its source/render.js): Banada, Admin, Panel, and Banada MC for the Minecraft pack.
# "small" is the simpler drawing for the taskbar and the tray.
# Mr. Walrus and Sleepy Bear were Banada's icon before. Older versions still show
# assets/icon/banada-walrus-256.png and banada-256.png on Discord from main, so those
# two files stay as they are.
# The title bars show the same small cube as the tray, each app its own.
import os
import shutil

from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..")
BRAND = os.path.join(ROOT, "assets", "brand")
ICONS = os.path.join(ROOT, "assets", "icon")
GROUND = (0x07, 0x0B, 0x1F)
CUBES = os.path.join(BRAND, "neon-cubes")
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def load(name):
    return Image.open(os.path.join(CUBES, f"{name}.png")).convert("RGBA")


def ico(app, out):
    """A Windows icon where every size is its own drawing."""
    images = [load(f"{app}-{n}") for n in SIZES]
    images[-1].save(out, sizes=[(n, n) for n in SIZES], append_images=images[:-1])


def rgba(image, out):
    """The raw pixels, as the window and tray icons take them."""
    with open(os.path.join(ICONS, out), "wb") as f:
        f.write(image.tobytes())


def wizard(size, mark, out):
    """An installer picture: the mark in the middle of the navy ground."""
    page = Image.new("RGBA", size, GROUND + (255,))
    side = min(size) * 9 // 10
    art = mark.resize((side, side), Image.LANCZOS)
    page.alpha_composite(art, ((size[0] - side) // 2, (size[1] - side) // 2))
    page.convert("RGB").save(os.path.join(ICONS, out))


def main():
    for app, name in (("banada", "banada"), ("admin", "banada-admin"), ("panel", "banada-panel")):
        ico(app, os.path.join(ICONS, f"{name}.ico"))
        picture = "banada-cube-256.png" if app == "banada" else f"{name}-256.png"
        shutil.copyfile(os.path.join(CUBES, f"{app}-256.png"), os.path.join(ICONS, picture))
        # Shown small on the taskbar: the simple drawing.
        rgba(load(f"{app}-small-256"), f"{name}-256.rgba")
    ico("mc", os.path.join(CUBES, "mc.ico"))
    shutil.copyfile(os.path.join(CUBES, "banada-1024.png"), os.path.join(ICONS, "banada-icon-1024.png"))
    rgba(load("banada-small-64"), "banada-tray-64.rgba")
    for app in ("admin", "panel"):
        rgba(load(f"{app}-small-64"), f"banada-{app}-mark-64.rgba")
    wizard((410, 797), load("banada-512"), "banada-wizard.bmp")
    wizard((138, 140), load("banada-512"), "banada-wizard-small.bmp")


if __name__ == "__main__":
    main()
