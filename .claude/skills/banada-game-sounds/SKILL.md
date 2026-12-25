---
name: banada-game-sounds
description: Use when Thomas wants sound effects, music or music that reacts for a Banada game or table, or says a sound is off, harsh, too loud or out of place.
---

# Game sounds and music

Thomas called the big-win sounds of Igloo 21 "literally perfect" and "addicting". This is how they were made, so that the next game sounds like the same place.

You can't hear them. Say so, measure what can be measured, and let Thomas's ear decide.

## What makes it feel good

- **One key and one beat for everything.** C major, 75 beats a minute. Every tick, landing and layer is a note of the song's own chords, so nothing can clash.
- **A count climbs.** Each step is a note higher than the last and the gaps get shorter. Then a breath of silence, then the landing chord. The silence does as much as the chord.
- **One big moment, not four.** Number, chips, cheer and chord come on the same instant. Everything else waits for it.
- **The room steps back.** Song and room go to .45 for a big win, .3 when it burns and .1 for the slow card, then come back over two seconds.
- **The song reacts, and stays background.** A drum joins at two top bets, ice notes at three. They slide in over a second or so while the rest gives way, so the total loudness never changes.
- **Never the same take twice running** for anything heard often: three takes, picked at random.
- **Losses are quiet.** No sad sound.

## What Thomas likes and doesn't

- Dreamy, warm, a round low bass, rich sounds. Hypnotizing: a song that never seems to start again.
- Notes above about 1.8 kHz are harsh to them.
- Never a swish followed by a sharp crack: they hear a whip. A card should sound like a card, so build on the real recordings in `client/assets/sounds/cards`.
- Music sits well under the cards. When in doubt, 2 dB lower.
- The gold standard for feel is Balatro. Never open, copy or ask for its files. Look, names and sounds are our own.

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
- **Check:** no jump at the seam, peak under -1 dB, loudness beside the approved ones (the song is about -18 LUFS), and no swish-then-crack.

## In the app

- `client/src/services/mixer.rs` mixes, `igloo_sound.rs` is Igloo 21's band: `hit(sound, when)`, `bed(level, seconds)`, `stakes(top bets)`, `burn(on)`. A count is sent ahead of time, so every tick is heard with its chip.
- Volumes are those of the approved page at the usual volume notch. Change one there only when Thomas asks.
- **None of these files go into the public repo.** They lie in the release PC's sounds folder under `igloo21`, are listed in `client/sounds.txt`, and `client/build.rs` packs them in. Copies for building in the cloud: `/mnt/project-files/banada/sounds/app` (`BANADA_SOUNDS`).
- The song follows Table music in Settings, the effects Card and chip sounds, the room Igloo room sound. New sounds go under one of these.
- Listen to the whole mix without a sound card: `BANADA_SOUNDS=... cargo test -p client app_mix -- --ignored` writes a sound file.
- A recording of the running app without a sound card: start `scripts/ui_test.py` with `BANADA_SOUND_TAP=<folder>` set and every `Stream` (Igloo 21's mix, the background music) is written there as raw stereo. It does not hold the card, click or voice sounds, which go another way.
