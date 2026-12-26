---
name: banada-neon-art
description: Use when drawing or changing an icon, an igloo, a village or shop thing, or any other picture in Banada that isn't a character, so it matches the blocky neon look.
---

# Blocky neon art

> **State, December 25, 2026.** Written from Thomas's notes, not yet used on a real job. It counts once it has been used and corrected; then remove this line.

Thomas names a thing. You hand back a picture of it built from neon blocks, that looks as if it was drawn on the same day as the rest.

Thomas calls the look "Minecraft blocky neon" and "neon line square cute". It is locked for 1.0: the last change of look. If they float another one, say so kindly and offer it for after 1.0.

This skill is the record of what Thomas decided about it. When they decide something new, change this file the same day. The newest word wins.

## What is blocky and what stays soft

| Blocky neon | Stays soft and round |
|---|---|
| Icons: places, games, apps, trophies, treats | Buddies, Mr. Walrus, the cats |
| Igloos, trees, fire, lamps, everything in the village | What a buddy wears |
| What the Snow Market sells for the village | The shell. Thomas wants it round, among square treats |
| The block world on the first start screen | The little snow drift at a thing's foot, falling snow |
| Home's land, sea, mountains, sky and sun, in three sceneries (Thomas, Dec 26: "I actually love them all") | |

Hats, glasses and scarves follow the buddy, not the blocks.

## The look

- **Built from blocks**, as you would build it in Minecraft. Few and clear: you know it from its outline.
- **Edges glow, sides are dim.** The top is the lightest side, then the front, then the other side. All of them are a thin tint of the line's colour over dark navy.
- **One line colour for each part**, and a dark edge under it so parts stay apart.
- **Only the main body glows.** If everything glows, nothing does.
- **One warm light** in a scene: the door, the fire or the lamp. The rest is cool.
- **Cute comes from faces and shapes**: square warm eyes, two cube ears with pink insides, a small coral nose. No hearts.
- Every thing has a colour of its own. Look at its neighbours before you choose.
- A glowing line has a job, or it goes. Thomas: lines that are "just there" are out.
- Shadows on the ground fade out. One with a hard straight end looked broken.

**Colours for icons**: cyan `#7ff0ff`, ice `#62dcff`, mint `#5ef2c2`, green `#4fe08f`, amber `#ffb36b`, gold `#ffc65c`, violet `#b49cff`, pink `#ff8fc4`, coral `#ff8a7a`, warm `#fff3e0`, snow `#dcf4ff`, silver `#cdd8f2`, bronze `#e08a5c`, on navy `#070b1f`. The village adds wood `#e0925a` and fire `#ff7a4d`.

## Which drawer

There are two. Use one of them and don't write another.

| | Icons | Scenes |
|---|---|---|
| For | A sign you read at 30 to 110 pixels | Things that stand in the snow, the village, the island, the shop |
| View | One fixed, flat angle | True perspective, camera 20 degrees up |
| Where | `scripts/neon_icons/icons.js` | `reference/neon-village/things.js` |
| How | `box`, `quad`, `line`, `slab`, `card`, `stack` and others, drawn back to front | `Blocks`: put blocks on a grid, `paint` does the light |
| State, December 25, 2026 | Approved, on `claude/project-thread-gac85t`, not on main yet | On main |

**An icon**
1. Add a function to `DRAW` in `icons.js` and its name to `NAMES` in `pack.js`.
2. Draw it twice: the full one, and a simpler one with thicker lines and fewer parts (`D.big` is false). The app takes the simple one by itself under 64 points.
3. `node scripts/neon_icons/pack.js FOLDER`, then `python3 scripts/pack_icons.py FOLDER`.

**A thing in a scene**
1. Add a builder to `things.js` and a line to `THINGS`: the thing, its width on screen at 1920x1080, picture pixels for each screen pixel, and whether it hangs.
2. Put its width in the app's units into `UNITS` in `render.js`. Replacing something: keep the old width, because other code places things by it.
3. `node reference/neon-village/render.js OUT name1 name2`. It also writes `sheet.png` next to OUT. Look at it.
4. `python3 scripts/pack_places.py OUT` adds or replaces only those.

The `isle-` names are the same things turned square, for the Minecraft page's island (`ui/src/island.rs`). Bought igloo finishes and strings of lights are drawn by the app: `ui/src/igloo_art.rs`.

`ui/src/sticker/files.rs` is written by the pack scripts. Never merge it by hand: whoever merges second runs the script again.

## What the signs mean

Keep a sign's meaning everywhere it shows.

- Home is the bear igloo made of blocks. Games is a pink die, Minecraft a snowy block and pickaxe, Mods a coral toolbox, Files a parcel, Movies square popcorn.
- Igloo 21 is an ace and a king on a mint slab, and coral with everyone's chips when it is for the pot. Hold'em is a violet spade slab, Plinko an ice board with a gold chip, Brick by Brick the Banada cube itself.
- The Pantry's sardine, salmon and jelly are square treats. The shell is round.
- A trophy is a cup carrying its game's sign, in gold, silver or bronze.
- An app's icon is the neon cube with something on top, one colour an app. By the Windows clock it is your own buddy in an open ice cube, readable at 16 to 32 pixels on a light and a dark taskbar.
- Small buttons (notifications, help, settings, fold) are thin square outlines that take their colour when pointed at or open. Folded, the sidebar shows icons only, and each says its name when pointed at.
- Friends' igloos come in four colours. A lit amber door means in, a dark igloo means away. Snow lies on both.

## The order of work

1. **Read** project memory: `banada-neon-icons.md`, `banada-village-neon.md`. See what is drawn, and who is drawing what right now.
2. **Keep the idea, redo the look.** Thomas likes the ideas of what is sold. Nobody loses a thing they bought.
3. **Draw three or four examples first.** Show old next to new on one sheet, at the sizes they are really seen, on the page they belong to. Mark the ideas that are yours.
4. **After their yes, draw the rest** and show the whole sheet.
5. **Put it in the app.** Then someone who didn't draw it compares the app with the approved sheet, at the six window sizes in the skill `banada-game-table`.

## Checks

- At its smallest real size: do you know what it is without its name?
- In a row with its neighbours: same line weight, same angle, same brightness? Could two be mixed up?
- On the light theme too, and dark next to lit for things that switch off.
- It stands on the ground: no gap, no hard shadow, no edge cut off.
- An idea from Minecraft is fine, its textures are not. Draw every block yourself.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: in the app, at its real sizes, beside the approved sheet.
- **Confirmed**: Thomas saw, heard or played it. A yes to the sheet doesn't confirm the app.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.

## Never

- Make a character blocky, or round off a thing.
- Go back to what was refused: glassy clear ice, round bricks, the old soft stickers.
- Put a hidden surprise, a friend's name or a private link into a picture or the repo. Project memory lists what must stay out.
- Delete an old picture that something still uses. Hide or replace it.
