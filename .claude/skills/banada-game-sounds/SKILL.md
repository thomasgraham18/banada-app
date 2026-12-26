---
name: banada-game-sounds
description: Use when Thomas wants sound effects, music or music that reacts for a Banada game or table, or says a sound is off, harsh, too loud or out of place.
---

# Game sounds and music

Thomas called the big-win sounds of Igloo 21 "literally perfect" and "addicting". This is how they were made, so that the next game sounds like the same place.

You can't hear them. Say so, measure what can be measured, and let Thomas's ear decide.

When Thomas decides something new about sound, change this file the same day. The newest word wins.

## What makes it feel good

- **One key and one beat for everything.** C major, 75 beats a minute. Every tick, landing and layer is a note of the song's own chords, so nothing can clash.
- **A count climbs.** Each step is a note higher than the last and the gaps get shorter. Then a breath of silence, then the landing chord. The silence does as much as the chord.
- **One big moment, not four.** Number, chips, cheer and chord come on the same instant. Everything else waits for it.
- **The room steps back.** Song and room go to .45 for a big win, .3 when it burns and .1 for the slow card, then come back over two seconds.
- **The song reacts, and stays background.** A drum joins at two top bets, ice notes at three. They slide in over a second or so while the rest gives way, so the total loudness never changes.
- **Never the same take twice running** for anything heard often: three takes, picked at random.
- **Losses are quiet.** No sad sound.

## Snowlight, December 26

- Keep Igloo 21 B's dreamy song and its short piano answers. The brush and piano are in the private base. The two gain curves in the mixer follow the full 48 bars independently of the table state.
- Classic B uses the real chips, up to 0.8% speed variation and a fraction of a dB. Keep the handling physics. The six replacement materials were rejected.
- Plinko keeps the low impact centred and the notes spread. Preserve all slot endings. Windowlight follows Music, Doorway follows Fire and wind. Brick decorations follow the live chords.
- The private build folder has a snowlight subfolder listed in client/sounds.txt. Keep the original assets for comparison. Approval covers the listening studies. The integrated mix needs its own hearing.

## What Thomas likes and doesn't

- Dreamy, warm, a round low bass, rich sounds. Hypnotizing: a song that never seems to start again.
- Notes above about 1.8 kHz are harsh to them.
- **No sharp, grating spike that stands out of the mix.** Thomas hears it as a whip, a crack or a flap, and it can be seen in the waveform. A swish with a sharp end does it. A soft fire crackle is fine.
- **Take out the spike and nothing else.** Thomas loves the sound design as it is. A sound they approved is never remade, dulled or swapped to fix one spot in it.
- A card should sound like a card, so build on the real recordings in `assets/sounds/cards`. The slow card turn they approved is a soft lift and a low, flat tap.
- **Button clicks are our own**, written in code, the same click and thock everywhere, Brick by Brick too. The recorded keyboard clicks leave the app. The recipe is in the project's files, `banada/plinko/source/sound.js`: `tap()`, `press1()` and `BUTTON`.
- For Plinko they picked the "big thock": a low, bassy key with weight that doesn't tire you, also on good headphones. Every chip plays its own little tune.
- The tune's ending says how it went. Plinko: 2x and up end on more notes the more they pay, 1x (your money back) on one soft low note, 0.2 and 0.4 on none. That nothing is wanted: "it like really drives home that feeling of you just lost or you just won".
- In Plinko the rows build up to an end note, and that note says how you did: full on the big slots, decent on 1x, hardly anything on 0.2 and 0.4.
- What is heard often must not tire: lower, softer, shorter than feels right the first time.
- No beeping, bleeping voices. Buddies speak real English in a voice the player picks; Driftish goes once the new voices are approved.
- **No sound stands out far above the rest.** The click on the felt was "way too loud compared to everything else". Turned far down it was "incredibly quiet", so the measure is the take Thomas picks: a firm knock with the weight of our keyboard thock, more felt than wood, no drum, and fast knocking never adds up to more than one knock.
- Music is "perfect background noise": it sits well under the cards. When in doubt, 2 dB lower.
- The gold standard for feel is Balatro. Never open, copy or ask for its files. Look, names and sounds are our own.

## Brick by Brick's music

- Thomas approved three samples on 2026-12-26 and wants all three to take turns, the workshop beat first. They are made by rule as they play (`services/brick_sounds/music.rs`), played by `table_music`: D major, calm then fuller, never the same twice, and a brick's sung note is moved into the chord that is on (the thock is unchanged). His complaint about the old state was "the same 5 or 6 notes over and over".

## The order of work

1. **Read** project memory: `banada-big-wins.md`, `banada-sounds.md`, `banada-table-music.md`.
2. **Make a listening sample** of about 30 seconds with the sounds in their moments and the song underneath, and send that first. Number the choices so they can answer "number 3".
3. **Change only what they name.** Keep every approved file; a new try gets a new name.
4. **A playable page, then a video,** before any app code.
5. **After their yes, put it in the app** (below).

## Making them

- **Effects** are written in Python (numpy), from sine and mallet notes and the CC0 card recordings: `make.py` (ticks, landings, burning, rare), `make_rich.py` (the fuller set that was chosen), `layers.py` (the song's drum and ice), `flips.py` (the card turn). They run in `/mnt/project-files/banada/big-wins/sounds/`, where their inputs lie.
- **Songs** come from ElevenLabs music (600 credits each). Always keep 5,000 credits for the voices and never buy more. Ask for a mood, a tempo and a key, never for an artist or a game.
- **A long song from a short one:** `long_song.py` cuts the approved bars on the bar line and lays them out again with parts that leave and come back, 48 bars in all. No new credits, and it stays the song they liked.
- **Loops** are cut to the sample on the bar line, at 44.1 kHz. A layer is exactly four bars (12.8 s).
- **Which music where:** the song belongs to Igloo 21. Other places use the soft tracks there are (`client/src/services/table_music.rs`), whose maker must stay in the credits. It can be switched off in Settings, and stops when the friend's own music plays.
- **Check:** no jump at the seam, peak under -1 dB, loudness beside the approved ones (the song is about -18 LUFS), and no swish-then-crack.

## Checks before a build

The page Thomas approved and the app they play are two different things. Check the app.

1. **The right files.** Compare the checksums of the approved clips with the ones packed into the build. A name that exists proves nothing: it can be an older take.
2. **Every clip the game can play**, chips and cards too, not only the new ones: look for a spike far above what is around it.
3. **The app's own sound.** Record a big win, a slow card and a plain round from the app's mixer (`app_mix`, below) and look at it. Then a short recording of the app itself on Thomas's Windows PC goes to them, before they are asked for a yes. If no sound changed, the ask says so. "You'll hear it when you play" is not a check. No rule about sound counts as checked until then: a measurement can find a fault, only their ear can say it's right.
4. **If Thomas names a sound, find that one.** Play the moment they describe, match it to its clip, and show it is gone with a before and after. Everything outside that spot stays as it was. Don't change a neighbour and hope.

## In the app

- `client/src/services/mixer.rs` mixes, `igloo_sound.rs` is Igloo 21's band: `hit(sound, when)`, `bed(level, seconds)`, `stakes(top bets)`, `burn(on)`. A count is sent ahead of time, so every tick is heard with its chip.
- Volumes are those of the approved page at the usual volume notch. Change one there only when Thomas asks.
- Clicks: `client/src/services/clicks.rs`. Brick by Brick: `brick_sounds.rs`. Sounds written in our own code may be in the repo.
- **Recorded or bought files never go into the public repo**, unless their licence is free like the cards'. They lie in the release PC's sounds folder under `igloo21`, are listed in `client/sounds.txt`, and `client/build.rs` packs them in. Copies for building in the cloud: `/mnt/project-files/banada/sounds/app` (`BANADA_SOUNDS`).
- **One volume for the whole app**, with a mute, in Settings and in the panel under a table's "Sound" key (`shell/sound_panel.rs`). It lives in `services/sound.rs`, the only file that may reach a sound output: play everything through its `Player`, `Stream` or `play_once`. It starts at 55%, 10.4 dB under the full mix (Thomas, December 25: the mix is good, the overall was too loud). The mix itself is always measured and tested at full.
- **Each kind of sound has its own slider and mute** (`services/volumes.rs`: music, voices, cards, chips, fire and wind, Plinko and bricks, buttons, Windows pop-ups), on Settings' Sound page. A new sound plays at the notch `Settings::heard(kind)` gives, and its file is listed in the test there: the build fails on one that isn't.
- Listen to the whole mix without a sound card: `BANADA_SOUNDS=... cargo test -p client app_mix -- --ignored` writes a sound file.
- A recording of the running app without a sound card: `BANADA_UI_TEST_TAPE` and `scripts/ui_tape.py` (`agent.md`, "The app's own sound").
- **The balance is a test** (`client/src/services/balance.rs`): every page's worst moment through the real services, for clipping at every volume and for the order wind, music, clicks, voices, wins. A new sound gets into a scene there (`balance/scenes.rs`). Every page's numbers: `BANADA_SOUNDS=... cargo test -p client balance -- --ignored --nocapture`; `BANADA_BALANCE=<folder>` writes the sound too.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here nobody but Thomas can: we can't hear. The most a sound can be without them is tested, whatever a measurement says.
- **Confirmed**: Thomas saw, heard or played it. They heard a recording of the app itself, or played it.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.
