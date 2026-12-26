---
name: banada-voice-lines
description: Use when Thomas wants new spoken lines, noises or reactions for a buddy, Mr. Walrus, Ellie, Hunter or a villager, or an existing clip redone.
---

# New voice lines

Thomas says who is talking and the mood or the moment. You hand back clips to listen to, in that character's own voice and accent. They pick, and only then do the clips go into the app.

You can't hear them. Say so, check what can be checked, and let Thomas's ear decide.

When Thomas decides something new about voices, change this file the same day. The newest word wins.

## The order of work

1. **Read** project memory: `banada-voice-casting.md` (every voice, its id, its fixed recipe, what was refused), `banada-buddy-language.md` and `banada-story.md`. For the sound side `banada-sounds.md`.
2. **Write the lines** (below) and show the list: number, when it plays, plain English, what is said. For a handful of lines the list and the clips may come together. For more than about twenty, wait for a yes to the list and say roughly what it costs.
3. **Record** one take of each line, two or three of a laugh, hum or other reaction.
4. **Cut and check** them.
5. **Send Thomas** one file with your picks in order, one with the spares if there are any, and the numbered list, so they can answer "laugh B". Say what it cost in credits.
6. **After their yes, put them in the app** (below). Nothing is wired in before they have heard it.

If they ask for a change, keep the file name, so nothing has to be wired again.

## Who speaks how

| Who | How |
|---|---|
| The buddies | Real English, from written lines, some only for certain buddies. The player picks their buddy's voice, and it ages with the buddy: baby, young, grown, elder, each acted, never pitched. Cartoon voices, never a real child's; mostly American, a few Canadian, never British; **never breathy, whispery or sultry**; no swearing. Record all the lines only after Thomas has heard every voice. The app still plays the older Driftish clips, from `voices::of`, until the new ones are approved. |
| Mr. Walrus | Warm, jolly British. Near-plain English you can follow. One voice everywhere, by the fixed recipe in memory. |
| Ellie | Posh British. Near-plain English. |
| Hunter | His own accent, a word that only he says, and rules about what he may say: all in memory. Near-plain English, or the joke is lost. |

- Driftish, the buddies' made-up language, is on its way out. Make no new Driftish clips or words.
- Names, game names and bet sizes stay plain.
- Fast, like a person mumbling. No beeps, no "tiki" syllables, no narrator or advert voice.
- Short: one to three seconds. A long line only for a moment that carries it.
- Sounds without words are short British words instead, said the way that character would.
- What a new friend hears first, in the tour, is English they can follow.
- Reactions are warm and teasing, never mean. No guilt when someone loses, no pushing to bet more.
- A pure laugh or hum carries no accent. Give it a few mumbled words.
- The words on screen stay plainly spelled. Only the text for the voice is respelled. Mr. Walrus's words on screen always go through `ui/src/walrus.rs`, which gives them his lettering.
- New story facts need Thomas's yes before they are recorded, even as a joke.

## Recording

With the ElevenLabs connector, `creative_generate_speech`, and the model and voice ids from memory. Never pick a voice from the library for someone who has one. If a voice is gone, stop and tell Thomas.

- **Credits.** Look at what is left first (`account_get_usage`). Speech has cost about half a credit a letter. Keep 5,000 in hand for voices, whatever else is being made. Never buy, upgrade or open an upgrade link, not even when credits run out: tell Thomas and stop. Only clips made on a paid month may go into the app.
- **ElevenLabs' own default voices end on December 31, 2026.** If memory says somebody speaks with one, record what is still to be said before that day.
- **Tag every line**, not only the first: `[warm jolly British accent, amused]`. Without it the accent drifts, and that has happened twice.
- About five lines a take, with `[long pause]` between them. A single word on its own drifts: say it as the last word of a sentence and cut that off.
- Never repeat a call because it seems slow. It charges again.
- If the download address is blocked, the result's `fallback_download_url` works.

## Cutting and checking

- Cut at the silences with `ffmpeg` (`silencedetect`), with a little air left at both ends. Look at the waveform and the lengths for a click at the cut, a breath cut in half, or the start of the next line.
- Transcribe each clip. It finds a stage direction read out loud, a missing word, two lines in one file. It says nothing about the accent.
- Keep the takes in the project's files, `banada/sounds/elevenlabs/<what>/`. For the app: mono Ogg Vorbis, 44,100 Hz, mean volume about -22 dB like the rest (`ffmpeg -af volumedetect`) and nothing clipped, into `banada/sounds/app/voices/<voice>/<name>.ogg`.
- The name starts with what the code asks for and then a hyphen: `react-laugh.ogg`, `05-win.ogg`.

## Into the app

1. `client/src/services/voices.rs`: a `Line`, its names in `Line::names`, and when it plays. A `voice` and `line` play through `say`, `walrus`, `hunter` or `tag`. Several names are takes that go in turn.
2. Say it at the moment itself, from the page or the table, and rarely: most lines come one time in several, never the same twice running, never over another voice. One voice speaks at a time: a line of the tour waits for whoever is talking, and its words appear when it starts. The rules are in `Cast`. A sound people hear every hand becomes a sound they switch off.
3. It obeys the voice volume and the off switches in Settings by itself if it goes through these functions.
4. List every new clip in `client/sounds.txt`. The release stops if one is missing.
5. Copy the clips into the sounds folder of the PC that builds releases (`agent.md`, "Sounds that may not be public") and compare them with the originals. A build without them is silent.
6. A test: that it plays when it should and stays quiet when it shouldn't. Add it to `every_line_has_its_recording`.
7. `BANADA_SOUNDS=<project files>/banada/sounds/app cargo test -p client --bin banada -- voices` checks the real clips.

Tell Thomas when they can hear it in the app itself: only in the next build.

## Saying how far it is

Use exactly these words, and never blend them:

- **Written**: the code, drawing or clip exists.
- **Tested**: the automatic tests pass.
- **Seen**: someone who didn't build it looked at the real thing running and compared it with what Thomas approved. Here nobody but Thomas can: we can't hear. The most a clip can be without them is tested.
- **Confirmed**: Thomas saw, heard or played it. They heard it in the app itself. A yes to the clip doesn't confirm the app.

Whoever built it never does the "seen" part. When Thomas approves something, keep that exact version with the id of the message where they said yes: that is what the app is compared with. If something they already raised comes back, find out how it slipped through, fix that too, and show them. "Done" means seen, at least. Every ask for Thomas's yes starts with what is **not checked**. Their notes, in their own words and with one of these states, are in the project's files, `banada/notes-checklist.md`: add a new one the moment they say it.

## Never

- Put a clip, a voice id or a line that is meant as a surprise into the repo, the changelog or a commit message. The repo is public and the clips may not be in it.
- Copy a real actor's voice, or a film or song.
- Use a clip Thomas hasn't heard, unless they said to pick for them. Then say which ones you picked.
