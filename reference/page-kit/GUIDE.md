# The page kit

Ready-made pieces for drawing a Banada page in the look of the Igloo 21 table, before it is built in Rust.
The skill `banada-page` (`.claude/skills/banada-page/SKILL.md`) holds the method and the rules. This file holds what only some pages need.

State: matches the table as built (0.120.0, 25 December 2026): surface, keys and tips.
Where the kit and the app's code differ, the code is right.

- See it: open `index.html` (the example: Files > Downloads) or `snow-market.html` (a bigger one with many states, drawn by a fresh
  Claude from the skill alone, then corrected; the owner has approved neither). `index.html?plain` is the drawing alone.
- New page: copy `pages/downloads.js`, change the last script, title and description in `index.html`.
- Check: `node check.js index.html /tmp/shots` (every state, five window sizes; needs Playwright).
- One file to publish: `python3 pack.py out.html` (needs Pillow). It takes pictures named as plain strings, so
  check the packed file too (`node check.js out.html`) and write `'snow-globe'`, never a name put together from parts.
- Pictures: `art('shell')` is `assets/places/shell.png`. Whole buddies are in `art/`: `art('kit/fox')`, `head`, `walrus`,
  `bear`, and three friends' buddies `b-kim`, `b-riley`, `b-sam`. The pictures in `assets/buddies` have a dark square behind them.
- `igloo21.webp` is the table this look comes from.
- Units: a page is 1600 x 1000 units. `u` is 1 at that size and goes from .78 to 1.3, like `pieces::Size`.

## The key in egui

`client/src/shell/games/full_table/keys.rs` (`Key { rect, round, depth, edge, color, lit, enabled, dead }`).
A page outside the card tables that needs keys: move that painting to `ui/src/` first and use it from both places.

1. The edge: the same rounded rectangle (13 units round, 11 small) in the key's colour, 5 units lower.
2. The cap: `#0a1130`, `#142150` under the pointer, with a 2 unit outline inside its rim.
3. The word: DM Mono capitals, centred on the cap without the edge, by the letters' own height and not the line's.
4. Pressed: the cap springs down onto its edge (`banada_ui::feel::press`). The room it takes stays the same.
5. Lit: flicker .8 s, then a steady glow (10 units at 75% and 24 at 45%), and a light over 22% of the outline, one lap in 3 s,
   in the key's colour mixed with white. No pulse. Repaint only while something is lit; still when animations are off.
6. Off: edge and words at about a third. A small tidy-up key stays solid and dark instead (`dead`).

The one coral button (`rack.rs`, `filled`): coral on a `#a94d4d` edge 6 units deep, 15 round, a coral glow;
off it is `#a55f58` with dark words.

## The tables' keyboard letters

W hit, S or Space stand, A split, D double, E ask Mr. Walrus (and take insurance), S "No thanks", X surrender,
Z undo, C clear, F max, R repeat, Space deal, 1 to 5 the chips. X is also ×2 on the rack, when no hand is being played.
Space stands only once the cards have landed and it has been let go for half a second. A chip's number a second time
lays it on the bet; Shift, Ctrl or Alt with a number lays it on the left, middle or right side bet; the left and right
arrows change hands. The letter sits slightly outside the key's edge, on every key.

## Tips

`ui/src/tip.rs` draws every one; never egui's `on_hover_text`. A dark card (`#0b112b` in the Igloo theme) 14 units round,
edged and glowing in the colour of what it explains, a 5 unit lip under it, a small tail at its owner, words no wider than 320.

## A game table

Nothing on it scrolls, and the left menu is hidden. `client/src/shell/games/full_table/` draws the card tables.

- Top row, out at the window's edges: a quiet "All games" and the game's name in plain script; Rules and "Your shells" with every digit.
- The dealer sits in an igloo arch behind the far rim. What he says stands in a quiet box next to him, short.
- The table is one big, nearly square shape with room round everything on it. Things lie on it, centred in their rings; nothing crosses the rim.
- The surface is real felt: deep blue, a twill weave, the deck's four suits in curved panes, and a very faint "Banada" in outline script
  across the middle. The app paints it with `banada_ui::felt::paint` (`ui/src/felt.rs`), which takes any table's outline, so a new
  table uses that and does not draw its own. In a drawing, `<div class="felt">` shows it. Around it is a rim of pale lines.
- Cards are dark with big ranks; a total is a warm white pill on the last card's corner. The hand whose turn it is has a purple ring (`ink::VIOLET`), never mint or blue.
- Keys: the two you always have are large and in the middle, mint Hit and coral Stand. What just became possible (Double, Split,
  Surrender) stands above them: Double and Surrender joined in the middle, and when splitting is possible they slide aside,
  about 0.2 seconds, and Split comes in between, the only one lit.
  What only tidies up (Undo, Clear, ×2, Max) is small, grey blue and never lit. The letter sits in a little box on the key's corner, never in the label.
- The end of a round: a win is loud and mint with the amount. A loss is quiet, "You lose" in coral in a thin outline, top left.
  No sums, no reasons unless the result looks odd.
- Help stays hidden until asked for.
- Everything on the table can be played with: chips stack and toss, the dealer reacts. None of it gets in the way of the round.
- Chips and other decorations carry no numbers unless the number is the bet.

## Why some rules are there

- Cramped, not centred and too busy are nearly all of the notes on earlier drawings, in that order.
- Bigger was tried and wasn't better. People want to see the whole thing at once, at a comfortable size.
- Keys and tips have a thick lower edge for the same reason: things feel like objects you can press or hold.
- The kit has no pie charts, gradients, drop shadows on cards or line-icon tiles, because none of the approved pages had them.
