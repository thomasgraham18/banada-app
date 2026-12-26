---
name: banada-game-table
description: Use when building, changing or checking any Banada game screen (Igloo 21, Hold'em, Plinko or a new one), its chips, cards, keys, wins or reactions, solo or with friends.
---

# A game table Thomas is happy with

Thomas taught us all of this on Igloo 21, one note at a time. A new game starts from here, so they never have to say it twice.

This is the record of their decisions about game screens. When they decide something new, change this file the same day. The newest word wins.

The drawing kit's guide, `reference/page-kit/GUIDE.md`, has how a key and a tip are painted, the surface and the frame of the screen. It isn't repeated here. Where the two differ, this file is newer. For the rest of the app use `banada-page`, for pictures `banada-neon-art`, for sound `banada-game-sounds`, for bets beside the main one `banada-side-bet`.

## The order of work

1. **Read** project memory for the game, and `banada-igloo21-best.md`, `banada-big-wins.md`, `banada-chip-auras.md`, `banada-impact-feel.md`.
2. **A playable page first**, with every state on a switch. Thomas keeps it open while you work: put up small steps that work, and answer a look note fast with something to see.
3. **A fresh pair of eyes plays it** at every size before Thomas does, and writes notes as they would. Up to three rounds.
4. **Thomas says yes to the whole table.** Nothing of it goes to main before that.
5. **Build it one to one**, from the shared table code, and compare app and page side by side.
6. **Somebody who built none of it goes through every note Thomas gave**, one by one, in the running app, and writes a result for each: seen, not right, or can't be checked here. Page and app are compared in the same state, with the same shells and the same chips.

**The six sizes**: 960x660, 1280x800, 1366x768, 1720x1300, 1920x1080, 3440x1440. "It needs to be just as perfect at every resolution."

**Look at it used, not fresh.** Tall stacks after a run of wins, three hands with side bets, a split, five cards in a hand, long names, a full friends' table, a small window. A table that is only checked empty is not checked.

## Room

- Cramped is the deal breaker: "The chips are way too close to your bet. Big deal breaker."
- One big, nearly square table with straight sides and round corners, room all round. The keys stand a little off the bottom.
- Everything you own stays inside the felt's real edge, round corners included: chips lying, stacked high, dragged, thrown or landing.
- Cards are big and never squashed or bent out of shape to fit. They may lie over chips a little ("some mess is okay, adds character"), never over words.
- Chips sit in the middle of their ring. A bet's name moves outside once chips lie on it.
- The rules board stands at the right. In a small window it folds away.

## Keys

- They look like keys and say only the move: "Double", not what it does. Amounts only on insurance.
- The two you always have are large and in the middle, mint and coral. What just became possible stands above them. **Double and Surrender are joined in the middle**, one normal gap apart. When Split is possible they slide aside in about 0.2 seconds and Split comes in between; a press during the slide never lands on another key. Thomas took fixed places back: "The fix spot is the middle."
- **One key calls at a time.** When a split or insurance is possible only that one glows. A steady glow, no pulse.
- Undo, Clear, ×2 and Max are small, unlit and not squeezed together. The coral Deal says only "Deal", and stays coral when it can't be pressed, only duller. The total bet stands under "Place your bet" as a neon sign in our solid cursive, soft electric purple; no number with nothing bet.
- **The hotkey is never in the label**, on any button. It is a small badge on the corner, and the label is exactly centred.
- The button for one more hand is only a neon plus sign of our own in electric purple, no word.
- Every key has a letter near WASD, because "we're all gamers", in a small box a little outside its corner. The letters are in the guide. Also: the number of a chip twice lays it on the bet, Shift, Ctrl or Alt with a number lays it on the left, middle or right side bet, the arrows change hands.
- All letters are listed in the game's Rules.
- Space never does something you haven't seen coming: it stands only after the cards have landed and Space has been let go for half a second.

## Betting

- Drag and drop, or click to pick a chip up and click to lay it. Right click takes one back. No spot lights up before a chip is picked up.
- **Purple** marks the hand being played, the spot under the pointer and spots with chips. Mint and blue were tried and blended in.
- Five chips, 5 to 100 times the unit (`economy::bet_unit`), the same values, colours and chosen set in every game.
- A chip you can't afford leaves an empty spot with a ring that fills as you get closer. (Approved, on `claude/project-thread-bk9bq8`.)
- Max goes in steps: your bet, its side bets, the other hands, their side bets. A side bet first lays the smallest main bet.
- Repeat puts the same bet back and is off when you can't afford it.
- **Don't babysit.** Say a limit only when someone runs into it. Amounts can be typed and stepped. If they ask for more than fits, queue it.
- What lies on the table is always exactly what is bet. Chips laid are never swapped, recounted or gone without a move that shows where they went.

- **One number, one meaning.** Hold'em showed 980 as "your chips" where people read "my bet", and nobody could follow it. What you're in for stands under your ring, everything you own stands at the top right under the shells, and what you are laying down has its own number on its own pile.
- **A chip put down stays that chip.** Never top it up to the smallest allowed bet: a 10 that turned into 40 read as chips vanishing. Say what is missing instead ("20 more to call", "That's a raise"), light the key once it is enough, and keep it off until then.
- What a move doesn't take goes home the moment the key is pressed, also when a friends' table has yet to answer.

## Learning by playing

"I'm like learning poker by playing this, which should be totally possible."

- The dealer explains each new thing once, in a few words, the first time it happens to you, and never again. What was explained is kept in the save. With friends nobody waits for it.
- A note that explains is there only while it helps. It is gone once the chips are bet.

## Your chips on the table

- A massive pile at the left, up to 130 chips, that grows and shrinks with your shells. Mixed colours, spread out, no amounts.
- Only you see yours at a friends' table.
- Your buddy sits at the bottom right. In a narrow window the pile goes up instead of sideways.

## Things to play with

- Every click answers at once, and one click is already a whole, satisfying toss. Clicking fast builds up. Nothing is ignored or starts over.
- Real physics, not a canned trick: flips, small bounces, weight. Catching one in the air is forgiving, and gets harder the longer it lasts. The count shows from three.
- Hold to spill more. Chips gather chip by chip and stay where they are let go. A chip joins a pile only when it is dragged and let go on it. A chip that isn't in the hand is never pulled: "If I explode a pile, it should not fall back nicely into a pile." No grid, no snapping.
- Picking up and throwing is one normal quick flick, never a slow deliberate one.
- Thrown chips bounce, tumble and can land on their side. The table is a 3D space: gravity pulls into the felt, never to the bottom of the screen.
- **It is a mess area.** It starts as nice stacks. A mess the player makes stays until the player picks it up.
- The play area is one true L. Only its outer edge stops a chip, nothing inside it does. The edge shows faintly while you drag or juggle, and chips bounce off it and off the small keys. While a chip is held the mouse stops at the edge too, and is free the moment the chip is let go.
- The dealer and buddies can be poked, the felt knocked on, a card's corner bent.
- **None of it moves a bet, plays a move or shows a hidden card.** It rests when animations are off.

## Dealer and buddies

- Reactions are small and only for real moments. Idles are calm and varied. The dealer peeks only now and then.
- Everything loud is on the emote wheel, which opens with a right click on your own buddy.
- Whatever Mr. Walrus says is written in the same lettering as the "Ask Mr. Walrus" button (`ui/src/walrus.rs`). At blackjack that button is always in reach on your turn, and it alone gives advice on your best move.
- A chip dragged to the dealer is a tip. After asking for one he waits 5 to 10 seconds; the grumble about no tip is rare, and a tip gets a little "oh, thank you".

## The end of a round

- A win says what you won. A loss says "You lose", never that the dealer won: coral, thin outline, top left, with room. Each hand says bust or lose on itself.
- The result stays about 2.5 seconds alone and 7.5 with friends. A short line above the rim keeps the last results.
- Cards turn face down, slide together and go to the discard pile. They never just vanish.
- Space hurries on and puts the bet back. However fast it is hit, it never deals a bet you didn't see, never plays a new hand, never pays twice.
- A turn with a time limit shows a bar and seconds.

## Big wins

Balatro is the gold standard for how it feels. Never open or copy its files.

- Every win counts up. Bigger ones, from half, one and two and a half top bets, take longer and hit harder. Number, chips, cheer and chord land on the same instant, and the winnings fly to your pile.
- The slow card turn comes only with three top bets riding, and is decided by the money, never by the hidden card. Nothing hints at a card.
- Light round your chips grows with the bet, measured against one top bet: a neon outline, then violet flames and lightning, then black fire with red edges.
- Winning streaks warm the table at 3, 5 and 8. They never pay more.
- More is fine when it's earned: "I love when everything is maxed out". A plain round stays calm, and light must not wash the table out. Yellow rays over everything were "way overdone".
- A win's number is one electric purple at every table, on fire too. No yellow. A big win at cards fans the winning cards in purple neon. No growing circles: Thomas isn't a fan of them.
- **Fire never ends in a straight line** and never starts as a block. It burns shorter near words and keys (`auras.shy_of`) and still ends in points; it is never cut off. Sparks stay off the keys. Chips that fly to your pile go under the result's words.
- A loss is quiet. No sad sound, no blame, nothing that nudges to bet more.

## With friends

- The same table as alone: friends take the buddies' places. Not a second design.
- Show whose turn it is, who is away and which seat is open. Long names are cut.
- Someone who has never played must be able to follow each step: motion and place first, then a pause, then a few words.

## Fair and honest

- Shells only. No real money, no bets with fish.
- The result is drawn fairly first and the picture follows it. No nudging, no near misses made on purpose.
- Card counting stays possible, without hints. For the flow of blackjack, DraftKings' rules page is the yardstick.
- Payouts for a new game go through `cargo economy`, and Thomas sees the numbers before it opens.

## Per game

| Game | Its own rules | State, December 25, 2026 |
|---|---|---|
| Igloo 21 | The table all others follow | Out. Big wins with friends on `claude/project-thread-2ulaev` |
| Hold'em | Your ring says what you have in the pot. The pot counts up only as chips arrive. Half, Pot and Max only size a raise, Raise does it. Hand names sit below the cards. Solo and friends are one table (`holdem/table/`) | Out since 0.140.0. The new betting and big win are on `claude/project-thread-tw026x` |
| Plinko | Your own chips fall on igloo blocks. Auto becomes Stop. The slots stay calm. As it fills, the room goes black and two spotlights blaze. Soft gold for 10x, northern lights for 100x | A playable page, not in the app |

Look in project memory for what changed since.

## Where the code is

Don't copy it into a new game. Move what is shared up and use it from both.

| Where | What |
|---|---|
| `client/src/shell/games/full_table/` | Chips, cards, keys, rack, dragging, flights, sweep, wins, auras, emotes, and `toys/` for the play |
| `ui/src/felt.rs` | The surface, for any outline |
| `ui/src/feel.rs`, `ui/src/smooth.rs` | Weight and shake, and whether anything may move |
| `client/src/shell/games/cards/solo/`, `friends_table/` | How Igloo 21 uses it alone and with friends |

At Hold'em: `do "poker new|turn|jackpot|lesson 1"` and `do "holdem turn"` for friends.

See it without playing: `scripts/ui_test.py` with `do "solo places"`, `"solo hand"`, `"solo win-huge"`, `"solo win-flip"`, `"aura 3 2 beat"`. The words are in `cards/solo/preview.rs`.

## Before you say it's done

1. All six sizes, used and not fresh, alone and with friends, picture by picture.
2. At each one: is every chip on the felt, every word free, every ring centred, and only one key glowing?
3. What can be measured gets a test against the real shape, not only a picture: every chip inside the felt's true outline, no word covered, at all six sizes.
4. Play it badly: hit Space and the mouse as fast as you can, drag things off the table, resize in the middle of a round, close it and come back. Shells add up every time.
5. Say what you couldn't check: sound, real Windows, a real graphics card, two real people.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: the whole table, used and not fresh, at all six sizes, alone and with friends, beside the approved page in the same state.
- **Confirmed**: Thomas saw, heard or played it. They played it.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.
