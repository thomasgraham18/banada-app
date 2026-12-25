---
name: banada-deck-and-chips
description: Use when Thomas names a theme for a new card deck, a new chip set, or both, to sell in Banada's Snow Market, or wants an existing one changed.
---

# A new deck and chip set

Thomas gives a theme. You hand back a deck and a matching chip set that look like that theme at a glance, play as clearly as the plain ones, and cost a fair number of shells.

When Thomas decides something new about cards or chips, change this file the same day. The newest word wins.

## The order of work

1. **Read** project memory: `banada-card-themes.md` (what they loved, dropped and why, prices, where the drawings are) and `banada-shell-economy.md`. Look at the decks and sets there are, so the new one isn't a second version of one of them.
2. **Say the idea in one line per part**: ground and edge, back, the one picture, the chip's rim and middle. If Thomas gave their own idea, build theirs, not a tidier one.
3. **Draw both together** (below), next to each other on the table. Drawing only. For chips read [chips.md](chips.md) first: it is the recipe Thomas called perfect.
4. **Show Thomas** the page. Change what they say and show it again. A remark about one chip usually holds for the whole set.
5. **After their yes, build it** (below), then have someone who didn't build it compare the app with the drawing.
6. **Price it**, run the economy, and report the day a daily player can afford it.

## What stays the same in every theme

People play for shells with these, so reading them comes before the theme.

**Cards**
- The four suits are Banada's own: snowflake, fish, moon, star, in that order. Each keeps a colour of its own that stands apart from the other three on this deck's ground: blue, green, violet, amber, darker on a light card.
- The rank is large in the top left corner, because covered cards show only that corner. The big suit sits at the bottom right.
- A card is 84 by 118 units. Look at it at 42 by 59 pixels: rank and suit must still read.
- The back can't be mistaken for a face, or for the back of another deck.

**Chips**
- Five values, always the same colours in the same order: mint, sky, amber, pink, violet. A set changes the drawing, never which colour is which. The five are the same in Igloo 21, Hold'em, Plinko and every game after them. A quiet set may dull them, but they must stay five different colours in a stack.
- Each set has its own special chip, worth ten of the largest: the one thing that theme is about, on matte black in every set (Thomas: "make it black, but like make it fit each design"). The set's own light is the only colour on it. No number is written on it and no glint crosses it. Plinko drops it on a free pour, and it lies in your own pile.
- The table writes the number, the set doesn't. Leave its place calm, and check it at the smallest size it is played at (44 pixels across).
- A chip a friend can't afford shows as an empty spot with a ring that fills, "Classified" for Tactical. Check that the new set works with it: `client/src/shell/games/full_table/lock.rs` (on `claude/project-thread-bk9bq8` until it is merged).
- Your pile mixes all colours, spread out. Look at the set like that too.
- Chips are stacked, tilted, tossed and dragged. Draw the side too, and look at it as a pile and lying at an angle.

**Taste, from what Thomas has said**
- One strong idea. No Banada or igloo logo on a chip or card.
- Tactical and matte is part of the look they like: little colour, plain numbers. But "plain black is boring": quiet still needs something to look at.
- White and gold was refused for the biggest chip.
- Figures are Banada's own buddies and Mr. Walrus, never a new character. No real brands, films or games by name or by copied art.

## Drawing it

In the project's files under `banada/`:

- `card-themes/source/make.js`: the decks as SVG, one entry a deck in its list of themes. `chip-sets/site/`: `cards.js` and the page that shows sets beside their decks. Its `chips.js` holds the old, flat chips: new ones come from this skill's `drawing/`.
- Work on a copy, add the new theme to both, and draw: the back, A J Q K 10 7 2 in different suits, a covered hand, all five chips and the special one, a pile of each, and a hand on the table's felt.
- `chip-sets/make_hook.py` puts decks and sets behind switches on the playable table drawing. That page may belong to another thread: ask before you change it.
- Publish the page as a private artifact and link it.

## Building it

**The deck**
- `ui/src/decks.rs`: a `Deck` variant, its place in `ALL` (cheapest first), `word`, `label`, `about`, its colours in `ink`, its ground in `ground_of`, its faces in `face_svg`, its back in `back_svg`. The compiler points at each match you missed.
- `word` goes into saved files and to friends' apps. Only `a` to `z` and `_`, at most 16 letters, never changed later. An app that doesn't know the word shows plain cards.
- `about` is one short line in the shop. Plain words.
- A figure: `Who`, stood on the card by `stand_on`. It follows the 3D model.

**The chips**
- `ui/src/chip_sets.rs`: a `ChipSet` variant, `ALL`, `deck` (it shares that deck's word, name and price), `about`, in `number` how the number is written, and in `face` how its light moves.
- The pictures: draw the set in `drawing/`, bake it into `ui/assets/chips`, and add its files to `ui/src/chip_sets/files.rs`. Keep the drawing here, so the set can be changed later.

**Buying**: `client/src/games/decks.rs`, only the price. The Cards and Chips tabs (Thomas wants them together under one Games tab, being redrawn), the economy report and the friends' table take it from `ALL`.

**Changelog**: one line under Added, naming both.

## A fair price

Start from the day a friend who plays daily should be able to buy it, then find the number. Each deck so far costs a thousand times the one before:

| Shells | 1e9 | 1e12 | 1e15 | 1e18 | 1e21 | 1e24 | 1e27 | 1e30 |
|---|---|---|---|---|---|---|---|---|
| Day, daily player | 4 | 8 | 16 | 34 | 50 | 68 | 86 | 105 |

- Always adding at the end makes every new one later. If the theme is for everybody, give it a price between two others and put it at that place in `ALL`.
- A test wants every deck dearer than the one before it, so no two cost the same.
- A chip set is bought on its own for its deck's price. Don't bundle or discount without asking.
- Never change the price of something already sold without Thomas's yes.
- Run `cargo economy` (about two minutes) and read the days under "Card decks" and "Chip sets". The table above is from December 2026: trust the run, not the table.

## Checks

- `BANADA_DECK_SHEET=/tmp/decks.png cargo test -p banada-ui decks` and `BANADA_CHIP_SHEET=/tmp/chips.png cargo test -p banada-ui chip_sets` draw everything on one sheet. Open it and compare the new row with the rest.
- `cargo test -p client --bin banada -- games::decks market`.
- In the app, a debug build with `BANADA_BUDDY_PREVIEW="market deck-<word>"` and `"market chips-<word>"`. Both also work with a table's preview words: `solo bets`, `solo hand`, `table-asking`.
- With your own eyes: can you tell all five chips apart in a pile without the numbers? All four suits on a covered card? Does it still look like the theme at the size it is played at?

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: in the app, at playing size and in a pile, beside the approved drawing.
- **Confirmed**: Thomas saw, heard or played it. A yes to the drawing doesn't confirm the app.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.

## Never

- Merge a deck or set Thomas hasn't seen. A yes to the theme is not a yes to the drawing.
- Sell anything for real money, for a limited time, or by chance. Decks change looks only, never the odds.
- Save, quote or link private pages and chats in the repo. It is public.
