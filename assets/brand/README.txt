The neon cubes (neon-cubes/) are the apps' icons since December 2026: one block per
app with something standing on it.
  banada  cyan, igloo          admin  purple, lookout tower
  panel   orange, server       mc     green, tree (Banada MC, the Minecraft pack)
  <app>-16 to -512.png         every size with its own detail
  <app>-small-256 / -64.png    the simple drawing, for the taskbar and tray
  <app>.svg, <app>-small.svg   the same two drawings
  mc.ico                       Windows icon (the others are in assets/icon/)
  banada-discord-1024.png      Discord picture, on a night sky
  source/                      the code that draws them all
Mr. Walrus (mr-walrus/) and the Sleepy Bear were Banada's icon before and are kept.
The Neon Script B was the mark in the title bar before; the cubes are there now.

Banada media pack: Sleepy Bear and Neon Script B
Line Igloo style. Redrawn 2026-12-21 (media kit 2).

Each mark has two versions:
  full  - the detailed drawing (bricks and zz / stars, glow).
          Use at 64px and up: website, Discord, splash, banners, print.
  icon  - simplified for small sizes. Use at 48px and below: taskbar, tray, favicon.

Each comes in two backgrounds:
  tile         - on the Banada night-navy rounded square (#070b1f).
  transparent  - just the line art, no background. Best on dark backgrounds;
                 the white and cyan lines are meant to glow on dark.

Folders, per mark:
  *.svg                      full/icon x tile/transparent
  *.png                      the sizes the apps and installers use
  <mark>.ico                 Windows icon, 16 to 256 px, each size drawn with its own detail.

Suggested uses:
  Discord server icon / bot avatar : full-tile-512.png
  App and installer icon           : <mark>.ico
  Tray icon                        : icon-transparent-16 / 32
  Website favicon                  : icon-tile-32.png (or the .ico)

Colours: navy #070b1f, cyan #7ff0ff, coral #ff8a7a (glow #ff6a5c), mint #5ef2c2,
violet #b49cff, warm white #fff3e0.

The B is the "B" from the Yellowtail font (Astigmatic, Apache 2.0 licence),
converted to outlines, so the SVGs need no font installed.
The glow in the full SVGs is an SVG blur filter. Some older tools ignore it and
show crisp lines instead; the PNGs always include it.
