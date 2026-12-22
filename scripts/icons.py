# Puts the logos in assets/brand/ where the apps and installers look for them.
# Needs Pillow (`pip install pillow`).
#
#   python scripts/icons.py
#
# Mr. Walrus is Banada itself: its exe, window and installer. "face" is the simple
# drawing for the taskbar; the .ico switches to it at 48 px and below. He is a
# render of the app's own 3D model, so there is no SVG.
# Sleepy Bear was Banada's icon before him. Versions up to 0.45 still show
# assets/icon/banada-256.png on Discord from main, so that file stays the bear.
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
WALRUS, B = "mr-walrus", "neon-script-b"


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
    for mark, app, big, small in (
        (WALRUS, "banada", "256", "face-256"),
        (B, "banada-admin", "full-tile-256", "icon-tile-256"),
        (B, "banada-panel", "full-tile-256", "icon-tile-256"),
    ):
        shutil.copyfile(os.path.join(BRAND, mark, f"{mark}.ico"), os.path.join(ICONS, f"{app}.ico"))
        picture = "banada-walrus-256.png" if app == "banada" else f"{app}-256.png"
        shutil.copyfile(source(mark, big), os.path.join(ICONS, picture))
        # Shown small on the taskbar: the simple drawing.
        rgba(load(mark, small), f"{app}-256.rgba")
    shutil.copyfile(source(WALRUS, "1024"), os.path.join(ICONS, "banada-icon-1024.png"))
    rgba(load(B, "icon-tile-64"), "banada-tray-64.rgba")
    wizard((410, 797), load(WALRUS, "512"), "banada-wizard.bmp")
    wizard((138, 140), load(WALRUS, "512"), "banada-wizard-small.bmp")


if __name__ == "__main__":
    main()
