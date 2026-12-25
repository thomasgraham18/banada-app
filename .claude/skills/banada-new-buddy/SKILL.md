---
name: banada-new-buddy
description: Use when Thomas wants a whole new kind of buddy in Banada, from the first shape to all four ages, moves, hats, voice, story and hatching.
---

# A new buddy

Thomas names an animal or a legend. At the end friends can hatch it: four ages, thirteen moves, a face that acts, hats that fit, a voice, a story. It is the biggest job in Banada, so it goes in stages, and Thomas says yes to each one before the next starts.

When Thomas decides something new about the buddies, change this file the same day. The newest word wins.

The full recipes are in the project's files, `banada/buddies/3d/quality/`: `README.md` (shapes, and what went wrong per body type) and `RIGGING.md` (joints, hats, cloth, checks). This page is the order and what those two don't cover. The kit, the `.blend` files and the old moves are not for the public repo.

## The stages

| | You make | Thomas says yes to |
|---|---|---|
| 1 | The idea: who it is, in drawings of all four ages | The character |
| 2 | Shapes, four ages, still | The shapes |
| 3 | Joints, moves, face, cloth, hats | A film |
| 4 | Its voice, story and lines | The words and the sound |
| 5 | Everything in the app | Seeing it in a build of their own |

## 1. The idea

- Read in project memory: `banada-buddies-inked.md` and the note of the nearest body type, `banada-3d-in-app.md`, `banada-buddy-species.md`, `banada-story.md`. They hold names and things that may never appear in the repo.
- It needs one thing nobody else has: a silhouette you'd know in black. Check it against all kinds there are.
- Say what it wakes up holding as a baby and keeps for life, what it is like, and how it changes: Hatchling, Fledgling, Grown, Elder. Each age is visibly bigger than the last and more itself.
- Buddies stay soft and round. The blocky neon look (`banada-neon-art`) is for icons and things, not for characters.
- Cute, not girly. No hearts. For gamers in their 20s and 30s.
- Ask who may hatch it: everyone, or only the friends' role ("Out of the Ice"). It decides where it goes in the code.
- Before 1.0 is out, say kindly that a new buddy is an after-1.0 thing.

## 2. Shapes

- The approved fox is the bar: `pictures/fox/`, `kit/x-fox.py`. Write `kit/x-<kind>.py`, start from the nearest relative, and use the shared helpers in `kit/w-buddy.py` and its group's `w-<letter>.py`. One kind, one file. Don't change a shared file while another thread uses it.
- `pip install bpy`, then `python3 build.py <kind>-<age> --engine cycles`. No window or graphics card needed.
- Use the part names from `RIGGING.md` from the start. A tail or long ear needs its line (`A.bends`), eyes need `face=` for the lids.
- Under 10,000 triangles an age, about 6,500 points, 500 KB for the file with all four. Look at the slimmed model, not the full one: manes go flat, stripes go rough, thin grooves tear open.
- Show front, quarter, side and back of all ages, next to two approved buddies in the same light.

The fox's four shapes took 27 minutes with everything shared still to be built. Swimmers, flyers and odd ones take longer.

## 3. Joints, moves, hats

Follow `RIGGING.md` in its order. In short:

1. `kit/r-<kind>.py`, then `python3 rig_kind.py <kind>-<age> <out>.glb`. A body type nobody has done needs a stand-in of its own: look in `w-rig-a` (four legs), `-b` (two legs), `-c` (wings), `-d` (water).
2. The kind has no old moves to take over, unlike the first 28. Borrow the nearest relative's and give it one `special` of its own.
3. `fit_worn.py`, and `fits/<kind>.json` where a hat is off. Look at every hat, pair of glasses and scarf at every age.
4. `scripts/pack_buddies.py <folder>`, all four ages together, into `ui/models/<kind>.buddy`.
5. The film: `cargo run --release -p banada-ui --example alive`, 60 a second, with `stroke`, `poke`, `lift`, `walk` and `happy`.

Things that went wrong before: legs hung on `root` slide, closed eyes sink into the cheek without the head's real shape, the friend's own scarf has to give way to a bought one, and the Minecraft mod reads the same files, so a joint is never renamed. Cloth moves only when the buddy moves.

## 4. Voice, story and words

- **Voice**: share one of the voices there are (`voices::of`). A new one only if none fits: use the skill `banada-voice-lines`.
- **Story**: five chapters in `client/src/shell/buddy/story/`, and what it says about it as an Elder. Read three others first. Thomas reads the words before they go in.
- **Mr. Walrus's hint** at the hatch, one line that names nothing: `hint` in `client/src/shell/buddy/hatch.rs`.
- **Small talk** of its own in `smalltalk.rs`: a few remarks that only this kind would make.

## 5. Into the app

- `core/src/buddy.rs`, `Species`: its word is saved and sent, so it never changes. **Order matters.** The first eight are pinned for old buddies, the first twelve are what everybody can hatch (`BASIC`), the rest is `ICE`. A new one goes at the very end. For one that everybody may hatch, change how `BASIC` is made, and never move the others.
- `ui/src/model_files.rs`: the file's name. Then let the compiler lead you through the exhaustive matches (voice, `core/src/ranks.rs`, and so on), and search for a neighbour's word, because not all lists are checked: `slides`, `in_words`, `aura.rs`, `signature.rs`, the chess pieces, Admin's Buddies page.
- `ui/assets/points.json` holds a list for every kind. Memory says what it is for and how it is made.
- **Pictures for Discord**: 16 in `assets/buddies/3d/`, `<kind>-<glow>-<accent>.png`. They must be on GitHub's main before a friend has the buddy. The bot has pictures of its own.
- **The site server and Admin go first or together** with the app: an older server refuses a card with a kind it doesn't know. Note it for the release.
- **Minecraft**: tell the coordinator before the merge, because that project imports `ui/models/`.
- The changelog names it only if Thomas wants it announced.

## Checks

- `cargo test -p banada-core buddy`, `cargo test -p banada-ui`, `cargo test -p client --bin banada -- hatch story voices`.
- `cargo run --release -p banada-ui --example cast -- <folder>`: everyone together. Does it belong?
- `--example worn -- <folder> <kind>`: every hat, glasses, scarf, at every age.
- In the app: `do "buddy <kind> elder"` on Home, its page, the village, a table, the hatch and the Snow Market. The dance and every aura too.
- Every emote, at all four ages, plain and dressed: `cargo run --release -p banada-ui --example emotes -- check 2 dressed`. The skill `banada-emote` says how to read it. Arms through a belly is what Thomas sees first.
- Its head small: by the Windows clock, in the open ice cube, at 16 to 32 pixels.
- A buddy that was hatched before this version is still the same animal.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here: every age, moving, dressed, in the app, beside the approved film.
- **Confirmed**: Thomas saw, heard or played it. They saw it in a build of their own.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.

## Never

- Start a stage before Thomas's yes to the one before.
- Make something that was already refused: memory says what.
- Give away, reset or change a friend's buddy to try it. Use a made-up one.
