#!/usr/bin/env python3
"""Photograph Banada's pages at many window sizes, to look through by eye.

    ui_sizes.py [folder] [--pages today,game-night] [--quick]

It starts the app as `ui_test.py start client --fresh` does, fills it with a
player who has everything, and takes each page at every size below, a few of
them zoomed and scrolled; then the same pages for a brand new player. The
pictures and an index.html that shows them all go to target/ui-test/sizes/.
A size your screen can't hold is left out and named at the top of that page.
--quick takes only the sizes that matter most. The many-sizes test
(`shell::sizes`) finds words that overlap or are cut; what is too big, cramped
or empty takes somebody looking.
"""

import argparse
import html
import struct
from pathlib import Path

import ui_test as ui

# The screens in Steam's hardware survey (November 2026), full screen; the
# window as it first opens; and shapes a window is dragged to.
QUICK = ["3440x1440", "1920x1080", "1600x960", "1366x768", "960x660"]
SURVEY = [
    "1280x720", "1280x800", "1360x768", "1440x900", "1470x956", "1512x982", "1600x900", "1680x1050",
    "1920x1200", "2560x1080", "2560x1440", "2560x1600", "2880x1800", "3840x2160", "5120x1440",
]
DRAGGED = ["1100x900", "1200x660", "1280x1024", "1720x1300", "3000x700"]
# Presses of Ctrl + (or -, below zero), and the window they are taken in.
ZOOMS = [-2, 1, 2, 3]
ZOOMED = ["1920x1080", "1366x768"]
SCROLLED = ["960x660", "1200x660"]

# Each page: how to get there. A page with tabs names the tab to click.
PAGES = {
    "home": ("page home", None),
    "arrange": ("page home", "Arrange"),
    "today": ("page buddy", "Today"),
    "story": ("page buddy", "Story"),
    "collection": ("page buddy", "Collection"),
    "about": ("page buddy", "About"),
    "game-night": ("page game-night", None),
    "minecraft": ("minecraft ready", None),
    "mods": ("mods some", None),
}
# Pages there is nothing for until something is owned.
OWNED = ["arrange"]
FULL = ["buddy griffin grown toque", "shells 1185561", "friends 6", "talk", "waiting", "night none", "trophies", "story 3", "village built", "items all", "decor all"]
NEW = ["buddy griffin hatchling", "friends 1", "talk", "night none"]


class Camera:
    def __init__(self, folder):
        self.folder, self.mcp, self.taken = folder, ui.Mcp(), []
        self.too_big = set()

    def open(self, page):
        words, tab = PAGES.get(page, (f"page {page}", None))
        ui.do("page settings")  # what a page was doing ends when it is left
        ui.settle(0.3)
        ui.do(words)
        ui.settle(0.4)
        if tab:
            self.mcp.call("click", pos=ui.find(tab, None).center())

    def size(self, size):
        width, height = map(int, size.split("x"))
        self.mcp.call("resize", width=width, height=height)
        ui.settle(0.9)
        self.wanted = (width, height)

    def press(self, key, times=1):
        for _ in range(times):
            self.mcp.call("press_key", key=key, modifiers={"ctrl": True, "command": True, "shift": False})
        ui.settle(1.8 if times else 0)  # past the note that says the new size

    def take(self, *name):
        file = "-".join(name) + ".png"
        self.mcp.call("screenshot", save_path=str(self.folder / file))
        # A desktop keeps a window within its screen: such a picture isn't
        # the size it says. (One pixel to the point; zoomed, fewer points.)
        got = struct.unpack(">II", (self.folder / file).read_bytes()[16:24])
        if "zoom" not in name and any(abs(g - w) > 4 for g, w in zip(got, self.wanted)):
            (self.folder / file).unlink()
            self.too_big.add("{}x{}".format(*self.wanted))
            return
        self.taken.append(file)

    def round(self, page, sizes, who="full"):
        self.open(page)
        for size in sizes:
            self.size(size)
            self.take(page, who, size)

    def zoomed(self, page):
        self.open(page)
        for size in ZOOMED:
            self.size(size)
            for steps in ZOOMS:
                self.press("Plus" if steps > 0 else "Minus", abs(steps))
                self.take(page, "zoom", f"{steps:+}", size)
                self.press("0")

    def scrolled(self, page):
        for size in SCROLLED:
            self.size(size)
            self.open(page)
            width, height = map(int, size.split("x"))
            for place, points in [("middle", 450), ("end", 5000)]:
                self.mcp.call("scroll", pos={"x": width / 2, "y": height / 2}, delta={"x": 0, "y": points})
                ui.settle(0.8)
                self.take(page, "scrolled", place, size)

    def index(self):
        shots = "\n".join(
            f'<figure><a href="{html.escape(f)}"><img loading="lazy" src="{html.escape(f)}"></a><figcaption>{html.escape(f[:-4])}</figcaption></figure>'
            for f in self.taken
        )
        style = "body{background:#222;color:#eee;font:14px sans-serif;display:flex;flex-wrap:wrap;gap:12px}figure{margin:0}img{width:620px}"
        left = ""
        if self.too_big:
            left = f'<p style="width:100%">Left out, too big for this screen: {", ".join(sorted(self.too_big))}</p>'
        (self.folder / "index.html").write_text(
            f"<!doctype html><title>Banada at every size</title><style>{style}</style>{left}{shots}\n", encoding="utf-8")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder", nargs="?")
    p.add_argument("--pages", type=lambda v: v.split(","), help="default: every page there is")
    p.add_argument("--quick", action="store_true", help="the five sizes that matter most, no zoom")
    a = p.parse_args()
    folder = Path(a.folder).resolve() if a.folder else ui.BASE / "sizes"
    folder.mkdir(parents=True, exist_ok=True)
    for who, commands in [("full", FULL), ("new", NEW)]:
        ui.stop()
        ui.start("client", fresh=True)
        for words in commands:
            ui.do(words)
        camera = Camera(folder) if who == "full" else camera
        camera.mcp = ui.Mcp()
        pages = a.pages
        if not pages:
            covered = {words.removeprefix("page ") for words, _ in (PAGES[p] for p in PAGES)}
            pages = list(PAGES)
            # A new player has most other pages closed: only the usual ones.
            if who == "full":
                pages += [p for p in ui.do("pages") if p not in covered and p not in PAGES]
        for page in pages:
            if who == "new" and page in OWNED:
                continue
            if who == "new":
                camera.round(page, QUICK[:4], who)
                continue
            camera.round(page, QUICK if a.quick else QUICK + SURVEY + DRAGGED)
            if not a.quick:
                camera.zoomed(page)
            camera.scrolled(page)
    ui.stop()
    camera.index()
    print(f"{len(camera.taken)} pictures: {folder / 'index.html'}")


if __name__ == "__main__":
    main()
