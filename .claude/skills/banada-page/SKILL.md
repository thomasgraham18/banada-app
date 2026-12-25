---
name: banada-page
description: Use when redoing, restyling or adding any page, screen or dialog of the Banada app, or drawing one, so it matches the Igloo 21 table's look.
---

# Redo a Banada page

Thomas names a page. You hand back that page in the look of the Igloo 21 table, right the first time. "Right" means Thomas has nothing to say about spacing, centring, words or noise, because you already caught it.

The look: an arctic night lit by neon. Near-black navy, thin quiet lines, chunky keys that sink when pressed, things built from blocky neon squares, soft round characters, big plain numbers. Almost everything is at rest, so the one thing that matters stands out.

## The record of Thomas's decisions

This skill is their bible for the look of Banada. It has two parts: the rules on this page, and **[decisions.md](decisions.md)**, every decision by area with its date and what it replaced.

- **Read `decisions.md` for the areas you touch before you start.**
- **Every design decision is written there on the same day**, before the work on it starts, by whoever heard it. An old rule that no longer holds comes out of this page and every other skill in the same change.
- Thomas's own words, with the message, go on the project's one notes checklist (in the project folder, never in this repo). Where a skill and that list differ, the list wins.
- **Approved means saved.** The exact version Thomas said yes to is kept in the project's `approved/` folder with the message of the yes. What gets built must match it.
- Say **Written**, **Tested**, **Seen** or **Confirmed**, never just "done". You built it, so you can't call it Seen: someone who didn't build it compares the running app, with the skill `banada-release-check`.

Next to this one: `banada-game-table` for game screens, `banada-neon-art` for icons and things, `banada-game-sounds` for sound.

## The order of work

1. **Know the page.** Update the banada-app repo to the latest main. Read "Adding a page" in `agent.md` (search it, it is long), the page's code, and every state it has: empty, loading, failed, offline, full, a huge amount, a long name. Start with a list of everything the page can do. Nothing on it may be lost without telling Thomas: say what you cut, words too. Read project memory about that page for what they have already said.
2. **Decide before drawing.** Write one sentence: what someone comes here to do. That thing gets the middle, the size and the only coral button. Rank the rest. Cut what repeats, what explains the obvious, and what nobody acts on.
3. **Draw it** with the kit in `reference/page-kit/` (below), playable, with every state on its switch.
4. **Check it** with `node check.js` and then with your own eyes at every size (see "Before you show it"). Fix and repeat until you find nothing.
5. **Show Thomas** the playable page: `python3 pack.py out.html`, publish that as a private artifact, link it. Say in two or three sentences what changed and what you removed.
6. **After their yes, build it 1 to 1** in the app with the shared code (see "Building it"). Put a screenshot of the app next to the drawing and fix every difference, in the same state (same shells, same hands, same names) and in a full, used one. Someone who didn't build it does that comparison again. Never merge a new look before that yes, whatever `agent.md` says about merging finished work.

If Thomas only asked for a drawing, stop at 5. Take the intent of what they say, not each word: a note about one button usually holds for all of its kind.

## The kit

`reference/page-kit/`: `kit.css` (every colour, size, shadow), `kit.js` (the pieces), `frame.js` (window sizes, signpost, tips), `check.js`, `pack.py`, `GUIDE.md` (game tables, the key in egui, the why). Copy `pages/downloads.js` to `pages/<page>.js`, change the last script line, title and description in `index.html`, and write only the page. Do not restyle a piece in a page. A piece another page could use goes into the kit, anything else stays in your page's file.

| Piece | For |
|---|---|
| `go` | The one main button. Filled coral, dark capitals, a 6 px edge under it, a soft glow. |
| `key` | Something you do to what you are looking at. Dark cap, 2 px outline and 5 px edge in its own colour. |
| `key {lit}` | A choice that has just become possible, and only then: flickers on, holds a steady glow, a pale light circles. |
| `quiet`, `link` | Everything else you press: going somewhere, tools, folders. Thin line, no glow. |
| `places`, `choice` | Parts of a page (with their icons), two to four options. |
| `pick`, `shelf`, `tick`, `toggle`, `field` | Picking a thing, a shelf of things (bare pictures over their names, no box until picked), on and off, typing. |
| `section`, `row`, `stat`, `tag`, `bar` | A small cyan label over a list with hairlines. A big number under a small muted label. |
| `card` | The one glowing card, only if the page has one subject. |
| `nothing`, `question`, `say` | Empty, a question before something that costs or can't be undone, a short toast. |
| `title`, `purse`, `amount`, `price` | Script title, your own shells with every digit, any other amount as "1.2 million", an amount with its shell. |

## The rules

**Room**
- Cramped is Thomas's most common complaint. 30 units between parts, 56 between columns, 16 to 20 between buttons. Nothing within 20 of an edge, corner or outline.
- If it doesn't fit, cut something or make its place bigger. Never squeeze, never shrink the text.
- Dead space is the other fault. Few things means larger pictures and numbers in the middle, not a small block in a corner. A page with little on it is `roomy: true` (`pieces::page_roomy`), so all of it grows in a big window. A tall window may stay empty below. On 21:9 the extra width goes to the scene and wider columns.
- A card is as tall as what is in it. If its button must keep its place, let the picture take the room that is left, not emptiness.
- Buttons stand clear of the things they act on, together as one centred group.
- Pictures never touch or overlap each other, unless one stands on the other.

**Centring**
- Everything is centred by eye: words in buttons, pictures in rings, the row on one line. A button in a card stands alone on the card's middle. A size or price goes with the thing's name, not next to the button.
- The pieces of a row share one centre line and one height.

**The game room's games** are a board, not a grid of icons (Thomas, December 25): one row a game, its block at the left, its name, and why to play now. A line says only what real data says and is left out otherwise. The row's block plays while pointed at.

**One thing calls**
- One coral `go` a page, at most one `card`, and glow only on that card, the chosen place and lit keys. Too much neon reads as busy.
- What needs attention gets a different colour, not more glow. Cyan blends in, so "your turn" and "ready" are mint.
- When the main thing is done or already yours, the coral button gives its place to one `key` ("Open", "Put away"). The page then has no coral, and that is right.
- The main button keeps its colour when it can't be used, only duller. It never turns blue or grey.

**Colour is meaning**: coral = the main action, stop, lost. Mint = yes, ready, on, won. Amber = new, careful. Violet = secondary. Cyan = chosen, links, labels. Warm white = titles and numbers. Muted = small labels. Never colour for decoration.

**Fixed places**
- Nothing moves when something appears, changes or is pressed. Keep the room for it. The same button is always in the same spot and does the same thing. One exception, at Igloo 21: Double and Surrender slide aside to let Split in between.
- A choice shows only when it can be used. Something that is only temporarily off stays, dimmed.
- Pointing previews, a click selects, only the button starts.

**Buttons and their hotkeys**
- The hotkey is never in the label. The label is exactly centred; the hotkey is a small badge on the button's corner, slightly outside it. Everywhere in the app.

**Words**
- Buttons are one or two words: "Download", "Hit", not "Take a card". An amount on a button only when pressing it spends that amount ("Buy 800").
- Cut every sentence that people can see for themselves, every sum they can do, and every fact shown twice. No instructions on the page: put them in a tip, and only if someone would really wonder.
- Say something only when the result looks odd or when they try what isn't allowed. Then a few words on the spot, saying why.
- A line in a buddy's or Mr. Walrus's own voice is not an instruction. Keep one if the page had one, short, where it doesn't compete.
- Plain, warm, short. No jargon, no exclamation marks in a row, no emoji, no hearts, no long dashes. The people are gamers in their 20s and 30s: cute is fine, girly isn't.
- Never let people type what they could pick.

**Boxes**
- Lines, not boxes. A list is rows with hairlines. No box inside a box, no filled or see-through blue panels, no grid of equal cards.
- Group things as a place would hold them (a shelf, a counter, a table), not as a settings form.

**Pictures**
- Things and icons are blocky neon, drawn as `banada-neon-art` says. **No new sticker art**: where an old sticker still stands (in `assets/places`), its neon version replaces it. Characters and what they wear stay soft and round. No stock art, no decoration that looks as if it means something.
- The buddy stands on the signpost, or on the page if the page is about it (then `buddyAway: true`, never both). Small breathing and reactions are loved.

**Type**: Yellowtail only for the logo and one page title. DM Mono capitals for labels, buttons and numbers. DM Sans for names and sentences. Sizes are in `kit.css`. Nothing under 11 px on screen.

**Size**: size follows importance. Comfortable, then it stops growing. The same page for everyone: scale it down first, change the columns only when it is narrow.

**Always stays**: the signpost, neon lines, the fonts, the bar of places with its icons, the 3D buddies.

## An ordinary page is not a game table

| | Ordinary page | Game table |
|---|---|---|
| Left | The signpost | Hidden: "All games" and the game's name at the top left |
| Top | `places` or a script title at the left, `purse` or one quiet tool at the right | Rules and the purse at the right |
| Middle | Columns and lists, at most one card. May scroll | One big table in true perspective. Never scrolls |
| Buttons | One `go`, a few `key`s, the rest `quiet` | Keys in a centred group, each with its letter slightly outside its edge |
| Not here | Felt, chips, key letters, lit keys without a reason | Lists, sections, tags |

For a table read the skill `banada-game-table` and `GUIDE.md` first.

## Before you show it

`check.js` finds cut words and pictures, overlaps, tiny text, crowded buttons, a second coral button, and hints at empty room (`look:`). It can't see taste. Open every picture, at 960x660, 1280x800, 1366x768, 1720x1300, 1920x1080 and 3440x1440, and ask:

1. Squint: is the first thing you see the thing people came for? Is there a second one fighting it?
2. Is anything touching, tight, or off its centre by even a few pixels? Zoom in on each button and card.
3. Is a large part of the window empty while something in it is small?
4. Take each word away in your head. If nobody would miss it, delete it.
5. Is a fact there twice? Does any picture or colour suggest something untrue?
6. Go through the states: does anything jump? Is the empty one inviting? Does the longest name and 46,400,000,000 fit?
7. Put it next to `igloo21.webp` in the kit and the example page. Same family?
8. Is everything the old page could do still there, or named in your message?

9. Go through `decisions.md` for this area line by line. Is each one there?

If you would have to explain or excuse something, it isn't finished.

## Building it

- Rust and egui. Pieces in `ui/src/pieces.rs` (`page`, `page_roomy`, `top`, `columns`, `middle`, `title`, `head`, `row`, `places`, `choice`, `tick`, `switch`, `search`, `tag`, `bar`, `glow_card`, `nothing`, `ask`), named like the kit's. Sizes in `size.px(units)`, the same units as the drawing. Tips: `use banada_ui::tip::Tip as _`, never `on_hover_text`. The purse is `games::Purse`.
- **Buttons live in one place.** `go` is `pieces::call`, `key` and `quiet` are `pieces::Press`. If those still draw the older flat outlines, change them there once (GUIDE.md says how), so every page gets it. Never a copy inside a page.
- Colours come from `accent()`, `look()` and `pal::*`, because there are five themes. A test refuses colour constants in a screen.
- Moves through `ui/src/smooth.rs` and `feel.rs`, and still when animations are off. No blurs: draw a glow as a few wider, fainter lines. Lag is noticed.
- A look rule that can be measured becomes a test, such as things staying inside the outline they belong in.
- One test per page: `sizes::fits("Name", |ui| page.show(ui, ...))`. Then look at the real app: `python3 scripts/ui_test.py start client --fresh`, `tour --pages <page>`, `stop`, and `python3 scripts/ui_sizes.py --pages <page> --quick`. Never run `cargo fmt` here.
- Banada Admin has its own rules (`ui/src/panes.rs`). Use this skill's words, room and button rules there, not its page layout.

## Never

- Release anything, or merge a new look, before Thomas has seen it and said yes.
- Put secrets, real friends' names or spoilers in a drawing or in the public repo. Invent the names.
- Show Thomas something you know is off. Fix it first.
