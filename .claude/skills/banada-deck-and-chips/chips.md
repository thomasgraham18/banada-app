# Chips Thomas calls perfect

The recipe behind the eight sets of December 2026, and the code that draws them (`drawing/`). Use it for every new set, and when an old one is redone.

## What they asked for

The sets before these were neat, flat drawings. Thomas's words on them: "really good right now", but they "kind of look cheap", they want "a bit more pizzazz", "they're missing that extra passive love", and "they should all have something special". On the new ones: "Definite standout. Wow." and "this is perfect". Chips are "a centerpiece on so many screens", so they are worth the time.

## The recipe

1. **A thing, not a pattern.** Decide what the chip is made of before drawing: cut ice, hot coals, a curled dragon, neon tubes, marble with gold in its cracks. The rim is built of that material, not decorated with its colour.
2. **One light, from the top left.** Paint every part as colour, height and shine, and light the whole chip once. Bevels, shadows and metal then agree with each other, which is most of what reads as expensive. Never paint a highlight by hand to fake depth.
3. **Three levels.** A raised rim, a sunk middle, and a thin bright ring where they meet. The very edge is darker, so the chip has a thickness.
4. **Something of its own on every value**, small, where the theme allows it: a suit, a piece of loot, a buddy. It helps tell values apart, but the colour still does that job first.
5. **A special chip that is a different object**, not the same chip in another colour. It is the thing you would think of first in that theme: the fire itself, the dragon's eye, the wheel, one huge diamond, Mr. Walrus. It is matte black in every set, drawn in `drawing/black.js`; the set's own light is all the colour it has. It still shares the set's size.
6. **One quiet movement**: coals breathe, light goes round the ice, diamonds sparkle, the wheel turns. Slow, and never under the number. A quiet set (Tactical) hardly moves.
7. **A calm middle** for the number, in the colour that reads best there, with a dark line round it if the middle is busy.

| Set | Rim | Special chip | Moves |
|---|---|---|---|
| Plain | cut ice stones, the value's sign between them | black with red ice lines and snowflakes | northern lights round the middle |
| Campfire Nights | coals round a glowing ring, a slice of log | the fire, in black coals | the glow breathes |
| Dragon Keep | a dragon curled round | its eye, nearly shut, in black scales | its eyes glow, light runs along the scales |
| Buddy Court | cloth and gold rope, a buddy each | Mr. Walrus, whole, on black and gold | a glint now and then |
| 8-Bit | raised blocks, loot | black blocks, a ring of every colour | blocks blink |
| Night Drive | neon tubes round a sunset | the car's wheel, blacked out, neon lines | tubes hum, the wheel turns |
| High Roller | marble, gold, diamonds | one black diamond, gold lines | sparkles |
| Tactical | machined metal, screws, carbon | black and red | almost nothing |

## What went wrong on the way

- **Flat fills with an outline** looked cheap, however good the drawing was. Depth fixed it, more detail did not.
- **Round coals with a highlight looked like snails, and pointed flames like teeth.** Broken, dark shapes with the light behind them read as fire.
- **A strong texture in the middle** fought the number. Turn its height down until you only notice it when looking for it.
- **A figure and a number share badly.** At playing size the figure needs its own drawing (`small`): bigger number, the figure peeking over it.
- **A wide figure gets cut at the rim.** Check elbows, ears and horns on every value.

## Drawing it

`drawing/kit.js` is the paint and the light, `sets.js` and `sets2.js` are the sets, `heads/` the buddies' heads. A set is an entry in `NEW`:

- `face(P, v)`: the chip in a box of 512, `v` 0 to 4 the values, 5 the special chip. `P.put(shape, { c, h, m, s })`: colour, height, metal and shine, the last three from 0 to 1. Draw from the bottom up.
- Light that moves goes on `P.G` (breathes) or `P.S` (goes round). It is added to the chip, so black there is nothing.
- `side(P, v)`: a strip of 1440 by 64, once round, that has to join up with itself. What sits on the rim at an angle continues at 4 times that angle.
- `over` lays a finished picture on top, `small` is the drawing for playing size.

```
node drawing/bake.js --sheet /tmp/chips.png dragon_keep     # look at it, large and at playing size
node drawing/bake.js ../../../ui/assets/chips dragon_keep   # the app's files, from this skill's folder
```

Look at the sheet after every change. Show Thomas the chips large, in a pile on the table's felt, and moving.

## In the app

- `ui/src/chip_sets.rs`: `number` (colour, line, place and size of the number) and in `face` how its light moves. `ui/src/chip_sets/files.rs`: a row for each chip's files, and `None` for a part it hasn't got.
- The table lays the finished pictures on ovals at its own angle, so nothing is drawn or lit while playing. Only the top chip of a pile draws its face.
- Smooth means: 130 chips under a millisecond a frame, and the first showing of a set without a stutter you can see. Measured in December 2026 in a release build on four slow cores: 0.5 ms, and about 50 ms once.
- With animations off a chip stands still, half lit.
- A whole set is about half a megabyte in the app.
