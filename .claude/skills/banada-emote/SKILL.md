---
name: banada-emote
description: Use when Thomas names a move, dance or reaction for the buddies, for the emote wheel or for a moment at a table. Draft until the first six emotes are approved.
---

# A new emote

> **Draft, December 24, 2026.** Written while the first emotes were still being made. The filming and the traps are tried. The wheel doesn't exist in the app yet, and Thomas hasn't approved the first six. Read `banada-buddy-emotes.md` in project memory for how far that is, and correct this page when they are done.

Thomas names a move. You hand back a film of real buddies doing it, one of each body type. After their yes it goes on the wheel, or plays by itself at the right moment.

One emote is written once, in code, on the joints every buddy shares. No new models, no new files.

## The order of work

1. **Read** `banada-buddy-emotes.md` and `banada-buddy-dancing.md` in project memory, and `ui/src/dance.rs`.
2. **Say what the move is** in one line: the one pose or beat people know it by. If you only know its name, say so and ask what makes it that move. Don't guess at a link you couldn't open.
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
- Table reactions are small and only for real moments: a blackjack, a bust, a big win. Idle moves are calm and rare. Everything loud belongs on the wheel, where you choose it.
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

- `ui/examples/emotes.rs` is the sketching tool: a name in `long` (seconds) and in `pose`. If it isn't on main, memory names the branch. Turns are in radians: x nods forward, y turns, z tilts. `held` gives an in, a hold and an out. `hop` gives crouch and height.
- `cargo run --release -p banada-ui --example emotes -- <emote> <pixels> <name:age>...`, age 0 to 3, writes raw rgb24 frames side by side, 60 a second:

```
cargo run --release -p banada-ui --example emotes -- pump 360 yeti:2 fox:2 penguin:2 bear:0 |
  ffmpeg -y -f rawvideo -pix_fmt rgb24 -s 1440x360 -r 60 -i - -pix_fmt yuv420p out.mp4
```

- Always film at 60 a second. 12 looked choppy to Thomas.
- Look at stills first: the wind-up, the peak, the landing, the last frame.

**Traps**
- A paw that has to touch the face lands somewhere else on every buddy. Search for the arm's angles per buddy, as `reach` in `dance.rs` and `forehead` in the sketch do, and check it from the side too.
- Squashing `body` hard pulls the arms off the bigger ones.
- On four legs, turn the legs back by as much as the body turns up, and lift the body, or the feet leave the snow.
- `root` lifts everything. `body` leaves the feet where they are.
- Scarves, capes, ears and tails swing by themselves. Don't animate cloth.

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

`raw` after the names in the film command leaves the clipping fix off, for a before-and-after.

## Into the app

Not built yet. What is decided: the wheel opens with a right click on your own buddy only, because a right click on a chip takes it off the bet. Six is enough. The solo Igloo 21 table first, friends seeing it later. How a move reaches the buddy already exists: `Pose::dance` in `ui/src/buddy3d.rs`.

When you build it, check: it stops cleanly when a card is dealt or the page changes, it stands still with animations off and with Graphics on Potato, it never covers a bet or a button, every one of the kinds in `Species::ALL` does it at all four ages, and hats, glasses and scarves stay on.

## Before you show it

1. All six body types above, in one film, next to each other.
2. Feet on the ground whenever they should be. No arm through a belly, no head through the edge of the picture.
3. Play it small. Would someone who knows the move name it?
4. Say honestly what is off, and what you couldn't check yourself.
