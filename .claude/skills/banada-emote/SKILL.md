---
name: banada-emote
description: Add or change a buddy emote or table reaction in Banada (a move written in code that every kind of buddy can do). Use it for any new emote, for the emote wheel's content, and when a move clips.
---

# Buddy emotes

An emote is a move written once, in code, on the joints every buddy shares, so all kinds can do it with no new
model files. `ui/src/dance.rs` is the first one in the app. The sketches for the wheel are in `ui/examples/emotes.rs`.

State (2026-12-24): films only. Thomas approved the feel of the table reactions (fist pump, happy hops, shrug,
spin and bow), the wheel, and first passes of their six picks. Nothing is wired into the app yet.

## Writing one

1. Add a name and a length in seconds to `long`, and a branch in `pose` that turns joints as a function of time.
   Joints: `root`, `body`, `head`, `neck` (four-legged only), `arm_l`, `arm_l_2`, `leg_l`, `leg_l_2`, the same with
   `_r`, `tail`, `ear_l`, `ear_r`. Use `held` to fade a pose in and out and `hop` for a jump.
2. Four-legged buddies (`model.has("neck")`) get up on their hind legs for anything that needs arms. Add the
   emote to that list at the end of `pose`, or write a version of their own (a hop for a fist pump).
3. A paw that has to be at a place on the buddy (forehead, chin, chest) is never given as angles. Add a line to
   `reaches` with `find`: the place is in eye distances from the middle between the eyes, plus how far in front.
4. A reference clip is watched, never downloaded, and no real dance's, game's or song's name goes in the app,
   the changelog or release notes.

## Clipping: always on, never by hand

The models have nothing solid in them, so a move written as angles will put arms through bellies and heads.
`ui/src/model/solid.rs` fixes that for every buddy and every emote:

- `Solids::of(model)` works out an egg round each body part (wings and tails too) and balls along the
  forearms, paws, shins and feet.
- `Solids::calmly(model, clip, frames)` turns arms and legs out of the body and out of each other in every
  frame, as little as it takes, and holds each frame close to its neighbours. If a paw still turns much more
  sharply than the move as written does, it tries again more firmly. It returns the deepest overlap and the
  sharpest turn before and after, and whether it still twitches.

Every emote goes through `calmly` before it is shown. Don't tune angles per buddy to dodge a belly.

Check after writing or changing an emote (about a minute):

    cargo run --release -p banada-ui --example emotes -- check 2

It runs every emote on every kind at that age (0 to 3, about two minutes each) and lists the deepest overlap
and the sharpest turn before and after, with TWITCH on a move that still twitches. Add a new emote to `EMOTES`
in `check`. A buddy is about 20 units tall: under 0.3 can't be seen. On 2026-12-24 a handful stayed between
0.3 and 0.8, mostly the T. rex, whose arms grow out of its chest.

Not covered yet: worn hats and other worn things, and the upper arm near the shoulder.

## Films

    cargo run --release -p banada-ui --example emotes -- <emote> <pixels> <kind:age>... [raw] | \
      ffmpeg -f rawvideo -pix_fmt rgb24 -s <pixels x count>x<pixels> -r 60 -i - -pix_fmt yuv420p out.mp4

`raw` leaves the clipping fix off, for a before-and-after. Show Thomas films at 60 frames a second, on a
two-legged, a four-legged and a round one at least (yeti, fox, penguin).
