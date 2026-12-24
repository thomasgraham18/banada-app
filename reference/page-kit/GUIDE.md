# The page kit

Ready-made pieces for drawing a Banada page in the look of the Igloo 21 table, before it is built in Rust.
The skill `banada-page` (`.claude/skills/banada-page/SKILL.md`) holds the method and the rules. This file holds what only some pages need.

State: taken from the table as drawn on 2026-12-24, which Thomas called "the vision" but had not signed off yet.
When they do, compare `kit.css` with the final table once and correct the values here.

- See it: open `index.html` (the example: Files > Downloads) or `snow-market.html` (a bigger one with many states, drawn by a fresh
  Claude from the skill alone, then corrected; Thomas has approved neither). `index.html?plain` is the drawing alone.
- New page: copy `pages/downloads.js`, change the last script, title and description in `index.html`.
- Check: `node check.js index.html /tmp/shots` (every state, five window sizes; needs Playwright).
- One file to publish: `python3 pack.py out.html` (needs Pillow). It takes pictures named as plain strings, so
  check the packed file too (`node check.js out.html`) and write `'snow-globe'`, never a name put together from parts.
- Pictures: `art('shell')` is `assets/places/shell.png`. Whole buddies are in `art/`: `art('kit/fox')`, `head`, `walrus`,
  `bear`, and three friends' buddies `b-kim`, `b-riley`, `b-sam`. The pictures in `assets/buddies` have a dark square behind them.
- `igloo21.webp` is the table this look comes from.
- Units: a page is 1600 x 1000 units. `u` is 1 at that size and goes from .78 to 1.3, like `pieces::Size`.

## The key in egui

The first version is `client/src/shell/games/full_table/keys.rs` on the table's branch (`Key { rect, round, depth, edge, color, lit, enabled }`).
Once that is on main, move its painting to `ui/src/` and let `pieces::Press`, `pieces::call` and `Fit::button` use it. Until then, do that move as part of the first page.

1. The edge: the same rounded rectangle in the key's colour, 5 units lower (6 for `call`, in the coral at 65%).
2. The cap: `#0a1130`, hover a little lighter, with a 2 unit outline inside its rim. `call` is filled coral.
3. The word: DM Mono capitals, centred on the cap without the edge, by the letters' own height and not the line's.
4. Pressed: the cap goes down by the whole edge within .07 s and the edge is gone. The room it takes stays the same.
5. Lit: flicker .8 s, then the outline three times (wider, fainter) as a steady glow, and a light over 22% of the outline, one lap in 3 s, in the key's colour mixed half with white. No pulse. Repaint only while something is lit; still when animations are off.
6. Off: the key at a third of its strength. `call` turns a dull coral, dark words.

## A game table

Nothing on it scrolls, and the left menu is hidden. `client/src/shell/games/tabletop.rs` holds the shared sheet.

- Top left: a quiet "All games" and the game's name in plain script. Top right: Rules, then "Your shells" with every digit.
- The dealer sits in an igloo arch behind the far rim. What he says stands in a quiet box next to him, short.
- The table is one big shape in true perspective with room round everything on it. Things lie on it, centred in their rings; nothing crosses the rim.
- Dark felt (`#142a66` in the middle to `#0b1538`), a rim of thin lines. Cards are dark with big ranks; a total is a warm white pill on the last card's corner.
- The hand whose turn it is has a mint ring. Rest stays thin.
- Keys: the two you always have are large and in the middle, coral on one side and mint on the other. What just became possible stands in a centred row by itself. What only tidies up (undo, clear, double, max) is smaller and dimmer. The letter sits in the corner, clear of the word.
- The end of a round: a win is loud and mint with the amount. A loss is quiet, coral words in a thin outline, top left. No sums, no reasons unless the result looks odd.
- Help stays hidden until asked for.
- Everything on the table can be played with: chips toss, cards bend, the dealer reacts. None of it gets in the way of the round.
- Chips and other decorations carry no numbers unless the number is the bet.

## Why some rules are there

- "Too cramped", "not centred" and "too busy" are nearly all of Thomas's notes on drawings, in that order.
- Bigger was tried and wasn't better. People want to see the whole thing at once, at a comfortable size.
- Keys and tips have a thick lower edge for the same reason: things feel like objects you can press or hold.
- The kit has no pie charts, gradients, drop shadows on cards or line-icon tiles, because none of the pages Thomas liked had them.
