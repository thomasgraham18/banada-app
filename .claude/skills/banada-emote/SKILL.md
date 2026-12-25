---
name: banada-emote
description: Use when Thomas names a move, dance or reaction for the buddies, for the emote wheel or for a moment at a table.
---

# A new emote

> **State, December 25, 2026.** Thomas approved the first six moves ("great") and the wheel ("I love the wheel in app"). They are in the app since 0.130.0, at Igloo 21 played alone. The wheel is full: Smooth, Sweep, Easy, Bounce, Elbows, Luck, Pump and Bow. Friends seeing each other's emotes comes after 1.0.

Thomas names a move. You hand back a film of real buddies doing it, one of each body type. After their yes it goes on the wheel, or plays by itself at the right moment.

One emote is written once, in code, on the joints every buddy shares. No new models, no new files.

When Thomas decides something new about emotes, change this file the same day. The newest word wins.

## The order of work

1. **Read** `banada-buddy-emotes.md` and `banada-buddy-dancing.md` in project memory, and `ui/src/dance.rs`.
2. **Say what the move is** in one line: the one pose or beat people know it by. If you only know its name, say so and ask what makes it that move. Don't guess at a link you couldn't open. Watch a clip only to see the move, never save it.
3. **Write it** and look at stills of the key moments before you film anything.
4. **Film it** and send it to Thomas with what you already see wrong. They are the judge of whether it is "that one".
5. Repeat until they say yes. Change what they name and leave what they liked.
6. **After their yes, put it in the app.** Not into a build that is being finished for something else.

## A good emote

- Recognisable in the first half second, also small, from the front, without sound.
- Wind up, do it, settle. It starts and ends in the normal standing pose, so it can follow anything.
- Two to five seconds. A dance lands on the beat and can go round.
- The signature part is bigger than feels right. These are round little animals with short arms.
- The rest of the body joins in: tail, ears, a tilt of the head, some squash on landing.
- Table reactions are small and only for real moments: a blackjack, a bust, a big win. On two legs that is a fist pump, on four an excited hop. Thomas wants more idle moves, as long as they stay calm and "not overwhelming". Everything loud belongs on the wheel, where you choose it.
- Animated by us, by hand. No files, sound or song from a game, and not a move's real name in the app, the changelog or the repo. It gets a name of our own.

## Every body type

| Body | Show | What changes |
|---|---|---|
| Two legs | yeti, bear | As written. |
| Short and round, wings for arms | penguin, owl | Arms hardly reach. Let the body do it. |
| Four legs, grown and elder | fox, mammoth | `model.has("neck")`. It gets up on its hind legs, or does its own version, like a hop for a fist pump. |
| Young ones, sitting | any `:0` | Legs are tucked under. Kicks don't show, so arms and body carry it. |
| No arms or legs to use | seal, narwhal, megalodon, nessie | A version of its own: a flipper slap, a roll, a nod. |
| Many of them | kraken, crab, cerberus | Check that the extra ones don't stand still. |

## Writing and filming it

- The moves live in `ui/src/emote.rs`: a variant of `Emote` with its `name` (what the wheel calls it, our own), `word`, `long` (seconds) and `peak` (the moment for its picture on the wheel), and a branch in `pose`. Turns are in radians: x nods forward, y turns, z tilts. `held` gives an in, a hold and an out. `hop` gives crouch and height.
- A paw that has to be at a place on the buddy (forehead, chin, chest) is never given as angles. Add a line to `reaches` with `find`: the place is in eye distances from the middle between the eyes, plus how far in front.
- `ui/examples/emotes.rs` films it with the app's own code, raw rgb24 frames side by side, 60 a second, age 0 to 3:

```
cargo run --release -p banada-ui --example emotes -- pump 360 yeti:2 fox:2 penguin:2 bear:0 |
  ffmpeg -y -f rawvideo -pix_fmt rgb24 -s 1440x360 -r 60 -i - -pix_fmt yuv420p out.mp4
```

- Always film at 60 a second. 12 looked choppy to Thomas.
- Look at stills first: the wind-up, the peak, the landing, the last frame.

**Traps**
- A paw that has to touch the face lands somewhere else on every buddy. Give it a line in `reaches` (above) and check it from the side too.
- Squashing `body` hard pulls the arms off the bigger ones.
- On four legs, turn the legs back by as much as the body turns up, and lift the body, or the feet leave the snow.
- `root` lifts everything. `body` leaves the feet where they are.
- Scarves, capes, ears and tails swing by themselves. Don't animate cloth.

## Clipping: always on, never by hand

The models have nothing solid in them, so a move written as angles puts arms through bellies and heads. `ui/src/model/solid.rs` fixes that for every buddy and every emote, and `Routine::make` in `emote.rs` always runs it:

- `Solids::of(model)` works out an egg round each body part (wings and tails too) and balls along the forearms, paws, shins and feet. `.wearing(model, worn)` adds an egg round each hat, pair of glasses, crown or scarf the buddy has on.
- `Solids::calmly` turns arms and legs out of the body, out of each other and out of what is worn in every frame, as little as it takes, and holds each frame close to its neighbours. If a paw still turns much more sharply than the move as written, it tries again more firmly.

Don't tune angles per buddy to dodge a belly. Check after writing or changing an emote (two minutes an age):

    cargo run --release -p banada-ui --example emotes -- check 2
    cargo run --release -p banada-ui --example emotes -- check 2 dressed

It runs every emote on every kind at that age (0 to 3), plain or in a hat, glasses and a crown, and lists the deepest overlap and the sharpest turn before and after, with TWITCH on a move that still twitches. A buddy is about 20 units tall: under 0.3 can't be seen. On 2026-12-25 eight of 280 stayed between 0.3 and 0.8 at the grown age, mostly the T. rex, whose arms grow out of its chest.

Not covered yet: the upper arm near the shoulder. `raw` after the names in the film command leaves the fix off, for a before-and-after.

## Into the app

- `Pose::emote = Some((emote, seconds))` makes any buddy drawn with `paint_buddy` do it. It takes a second or two to work an emote out for one buddy in what it wears, on a thread of its own: `buddy3d::emote_warm` starts all of the wheel's, `emote_ready` says when one can play. Until then the buddy just stands.
- The wheel is `client/src/shell/games/full_table/emotes.rs`: `Emotes::hear` (the right click on your buddy, and what it does now) and `Emotes::wheel`. Solo's table calls both where it draws your buddy (`cards/solo/draw.rs`, `me`). It opens with a right click on your own buddy only, because a right click on a chip takes it off the bet. Friends seeing it comes later.
- A new emote for the wheel goes into `Emote::WHEEL`, which has eight places, all taken. Ask Thomas which one makes room, or whether it plays by itself instead. The one that goes stays in the code.
- **By itself at the table** (same file): when a round's result is told, solo's table calls `Emotes::react` once. `reaction(temper, four_legged, ended, round)` picks the answer: a fist pump on two legs or happy hops on four for a win, a spin and a bow for a blackjack or a big win, a smile (`Emote::Smile`, the face and a lift of the head) for a quiet win, now and then a shrug for a loss. `nature(temper)` holds the numbers: how often each temper moves, bows, shrugs, and how much of the time it is up to its small idle things (`lively`; otherwise `Pose::calm`, it only breathes and blinks). Your own pick always goes first, a deal ends it, and nothing starts while you decide. The friends' table does the same for your own buddy (`friends_table/yours.rs`, `felt::Own`, through `Emotes::does`, without the wheel); the others' buddies keep their plain happy move there.
- An emote carries a face (`Emote::mood`): glad for most, worried for the shrug. It stays a few seconds after.
- Keep it calm. One short move a round at most, only after the result, only approved moves. A new automatic moment needs Thomas's yes first.
- The wheel is off where nothing may move (`Desk::moves`). It never touches a bet, a card or the save: the test in `cards/solo/tests.rs` holds that.

## Before you show it

1. All six body types above, in one film, next to each other.
2. Feet on the ground whenever they should be. No arm through a belly, no head through the edge of the picture.
3. Play it small. Would someone who knows the move name it?
4. Say honestly what is off, and what you couldn't check yourself.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: all body types, in the app, beside the film Thomas approved.
- **Confirmed**: Thomas saw, heard or played it. They saw it in the app.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.
