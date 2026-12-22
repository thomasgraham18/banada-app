# Puts the logos in assets/brand/ where the apps and installers look for them.
# Needs Pillow (`pip install pillow`).
#
#   python scripts/icons.py
#
# Sleepy Bear is Banada itself: its exe, window, installer and website.
# Neon Script B is the small mark: tray, title bar, sign-in page, Admin, Panel.
# The title bar's mark, one per theme (assets/icon/banada-mark-<theme>-64.rgba),
# is drawn by the media kit's generator, not here.
# The tile versions sit on the navy square; "full" is the detailed drawing
# (64 px and up), "icon" the simple one for small sizes.
import os
import shutil

from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..")
BRAND = os.path.join(ROOT, "assets", "brand")
ICONS = os.path.join(ROOT, "assets", "icon")
GROUND = (0x07, 0x0B, 0x1F)
BEAR, B = "sleepy-bear", "neon-script-b"


def source(mark, name):
    return os.path.join(BRAND, mark, f"{mark}-{name}.png")


def load(mark, name):
    return Image.open(source(mark, name)).convert("RGBA")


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
    for mark, app in ((BEAR, "banada"), (B, "banada-admin"), (B, "banada-panel")):
        shutil.copyfile(os.path.join(BRAND, mark, f"{mark}.ico"), os.path.join(ICONS, f"{app}.ico"))
        shutil.copyfile(source(mark, "full-tile-256"), os.path.join(ICONS, f"{app}-256.png"))
        # Shown small on the taskbar: the simple drawing.
        rgba(load(mark, "icon-tile-256"), f"{app}-256.rgba")
    shutil.copyfile(source(BEAR, "full-tile-1024"), os.path.join(ICONS, "banada-icon-1024.png"))
    rgba(load(B, "icon-tile-64"), "banada-tray-64.rgba")
    wizard((410, 797), load(BEAR, "full-transparent-512"), "banada-wizard.bmp")
    wizard((138, 140), load(BEAR, "full-tile-512"), "banada-wizard-small.bmp")


if __name__ == "__main__":
    main()
