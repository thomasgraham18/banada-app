---
name: banada-side-bet
description: Use when Thomas wants a new side bet at Igloo 21, or the payouts, odds or tooltip of an existing one changed.
---

# A new Igloo 21 side bet

Thomas names an idea ("something with sevens"). You hand back a bet with exact odds, a pay table, a tooltip card with a little hand for each win, and, after their yes, the bet built and tested at every table that has side bets.

This is shells, so it is money: count everything exactly, and never pay anything twice.

When Thomas decides something new about side bets, change this file the same day. The newest word wins.

## The order of work

1. **Read** project memory: `banada-side-bets.md`, `banada-igloo21-best.md` (bets that were designed, chosen and rejected, with their odds), `banada-tooltips.md`. Then `SideKind` in `core/src/blackjack.rs`.
2. **Design two or three versions**, with exact odds (below).
3. **Show Thomas one table**: what wins, what it pays, how often it hits, the house's share. Recommend one and say in a sentence what it feels like to play. Draw its tooltip card too.
4. **After their yes, build it** (below).
5. **Have the money read by a second pair of eyes** (Opus): only the paying, the settling and the server part.
6. **Show it working**, looked at by someone who didn't build it, then merge as `agent.md` says.

## A good bet

- The house keeps **3.7 to 4.7%**, like the others. Today: Match 3.67, 21+3 3.7, Pairs 4.1, Suited 4.17, Bust 4.27, Bounty 4.3, Lucky 4.65. Below that shells leak out, above it feels mean. King's Bounty once kept 13% and had to be brought down.
- It hits often enough to be fun: about one hand in seven to one in four, or a rare bet with a prize worth telling a friend about.
- Four to seven winning lines, best first, whole numbers, all "to 1". The top prize is 25 to 500.
- One sentence explains it. If it needs a second one, simplify the bet.
- It is decided by the cards as dealt, if at all possible. A bet on the dealer's finished hand (Bust) needs him to draw out when he otherwise wouldn't, and may not be told to a player while others can still act on it.
- It works for one hand. A bet that needs three hands is useless at the friends' table.
- 5 to 25 chips, shells only, never fish, beside a normal bet.
- Counting cards stays possible. Thomas wants no measures against it and no hints either. Check how much a perfect counter gains, so you know, and tell them if it is much more than King's Bounty's 2.7% of the bet per deal.

## The odds

Eight decks, 416 cards, counted card by card, never by playing many random hands.

- `calc.py` in the project's files, `banada/igloo21-weekly-side-bets/`: `ev(f)` goes over your two cards and the dealer's open one, `dealer(...)` over his whole hand. Write your bet as a function that names the winning line, then try pay tables with `report`.
- `count.py` beside it is the counting check.
- The house's share is 1 minus the sum of chance times (pays + 1). The stake comes back with a win: that is the 1, and forgetting it is the usual mistake.
- When two lines fit one hand, the better one pays. Say so if a win can add up, like two matches.

## Building it

Pairs and 21+3 are always there. The third spot changes every Monday, the same bet for everyone, and goes round the five in `SideKind::WEEKLY`.

| Where | What |
|---|---|
| `core/src/blackjack.rs` | A `SideKind`, in `EVERY` and `WEEKLY`; `slot`, `name` (one short word for the pill), `table`, `pays`. The numbers in `table` and `pays` must be the same. |
| Its tests | The exact share in `every_side_bet_favours_the_house_a_little`; each line and each near miss in the "pay as their tables say" test. |
| `core/src/table.rs`, `admin/src/table.rs` | The friends' table and the site. Usually nothing, unless the bet is settled late. |
| `core/src/fair.rs`, `fair/tests.rs` | A finished round must replay to the same result on Fair games. |
| `client/src/shell/games/cards.rs` | `side_words_of`: whole name, one sentence, "up to N to 1". The rules panel follows. |
| `ui/src/tip.rs` | `side_bet_words` and `side_bet_rows`: an example hand for each line, in the order of `table`. A test compares the number of lines. |
| `client/src/games/simulate/` | If players there should bet on it. |
| `CHANGELOG.md` | One line under Added. |

**The weekly turn.** Which bet a week gets is worked out from its place in `WEEKLY` and how long that list is. Adding one changes the coming weeks for everybody, and may change this week's. Print the next eight Mondays before and after and tell Thomas. Never let the bet change in the middle of a week in which friends are playing.

**App and site must agree.** The site decides the friends' table's bet, so the site server has to be restarted with the release that brings it. An app that isn't updated must lose nothing: chips meant for another bet are not taken. An unknown name from a newer site must read as "none", not as an error.

## On the table

The table's own rules are in the skill `banada-game-table`. For a side bet that means:

- Its name stands in its ring, and moves outside once chips lie there. Chips sit in the middle of the ring and never cover a word.
- Purple marks the ring under the pointer and a ring with chips.
- A chip on a side bet without a main bet first lays the smallest main bet.
- Shift, Ctrl or Alt with a chip's number lays it on the left, middle or right one. Max fills the main bet first, then that hand's side bets.
- Each hand has its own side bets, and up to 25 chips on each.
- The card with the hands comes after the pointer has rested there about a second.

## The tooltip card

- `Tip::tip_side_bet`, never egui's own hover text. Title, one sentence, then the lines: a small fanned hand, its name, what it pays.
- Each hand is a real example of its line, and not also of a better one. Mix the suits when the suit doesn't matter.
- "Paid when the round ends" only if it is.
- Look at it: `cargo run -p banada-ui --example tips -- out.png 1280x960` (under `xvfb-run`, with `libxkbcommon-x11-0`).

## Checks

- `cargo test -p banada-core blackjack`, `cargo test -p banada-core fair`, `cargo test -p banada-ui tip`.
- `cargo test -p banada-admin table` and `cargo test -p client --bin banada -- games::cards friends_table`.
- `cargo economy`: nothing broken, and the shells of a normal player hardly move.
- In the app: `scripts/ui_test.py`, `do "solo sides"` and `do "table bonus"`, at the smallest window too.
- By hand: a win, a loss, a push of the main hand with a side win, a split, and closing the app in the middle of a round. Shells before and after must add up each time.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: a win, a loss and a push at the table alone and with friends, with the shells added up.
- **Confirmed**: Thomas saw, heard or played it. They played it.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.

## Never

- Ship odds you only simulated.
- Change what a bet pays while a round is open.
- Add streak bonuses, growing jackpots, or anything that pushes someone to bet more. The bets are a bit of fun with made-up shells.
