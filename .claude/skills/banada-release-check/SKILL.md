---
name: banada-release-check
description: Use before any Banada build goes out, to Thomas's own PCs or to everyone, before a branch goes to main, and when Thomas asks "is it ready?" or "what's in the next build?". Someone who built none of it runs it. It checks and reports; it never gives permission to release.
---

# Release check

> **Not proven yet.** This check counts only once it has been run in full on a real build (0.130.0, by someone who isn't told what is wrong with it) and has been corrected afterwards. Until then nothing goes to main or out on its word. Whoever finishes that run replaces this note with its date and what it missed.

You find out whether the running app is what Thomas asked for and approved, item by item, and you tell them plainly what isn't and what nobody could check. Then **Thomas decides**.

It exists because a build went out with faults Thomas had already named. Everybody thought somebody else had looked.

## Words you may use

| Word | Means |
|---|---|
| **Written** | The code exists. |
| **Tested** | Automated tests pass. |
| **Seen** | Someone who didn't build it compared the real running app with what Thomas approved. |
| **Confirmed** | Thomas saw, heard or played it. |

Never blend them. "Done" means at least Seen. "The thread says so", "it's on main" and "the tests are green" are not Seen.

Seen only counts when the exact case was done in the running app: the key pressed, the hand played, the size opened. The line says how. If a part of the item wasn't tried, the line says Not checked and names that part. Reading the code, or a state that looks close, is never Seen.

## Who, and on what

- **You built none of it.** If you wrote or changed any part of this build, stop and hand it to someone who didn't. Several checkers can split the list by area. Speed never cuts an item: if the time runs out, the time moves, and Thomas hears it.
- **Don't ask the builders how it is** and don't read what they say about it before your own pass. Ask them only how to reach a state.
- **One commit.** Write down the commit you check. Exactly that one is released. Anything merged later is checked too, everywhere it reaches, or it waits.
- **Don't fix while you check.** Write it down, finish the pass, then hand each fault to whoever has it. A fixed thing is checked again by someone who didn't fix it.

## What you check against

All in the project folder, `/mnt/project-files/banada/`. None of it ever goes into the public repo.

1. `notes-checklist.md`: every note of Thomas's, in their words. **The master.** Every line is an item.
2. `approved/README.md`: the exact approved version of each screen, video and sound, with the message id of the yes and how to reach the same state.
3. The lasting rules: the skill `banada-page` and its `decisions.md`, `banada-game-table`, `banada-neon-art`, `banada-game-sounds`. Where they and the checklist differ, the checklist wins, and you say so.

Then read the project chat and the threads of this build since the checklist was last changed. A note that isn't on the list goes on it first, in Thomas's words with the message id. **A list that misses a note is a fault too.**

## 1. Look at every item

Start the app as `agent.md` says under "Testing the screens yourself" (`scripts/ui_test.py`). `do` brings it to a state, `shot` takes the picture.

**At all six sizes:** 960x660, 1280x800, 1366x768, 1720x1300, 1920x1080, 3440x1440.

**Each screen twice:**
- **In the same state as the approved picture:** same shells, bets, hands, buddy and window. A table with a thousand shells next to a drawing with a billion proves nothing. Lay the two pictures side by side and go over them part by part, not at a glance.
- **Used, not fresh:** a full purse and tall stacks, after a run of wins, three hands with every side bet, a split into four, five cards in a hand, his longest line, long names, six friends at the table, an hour of play, nearly no shells, a brand-new friend, a longer absence, no connection.

`shells 5000000000`, `unit 1000000`, `buddy fox grown toque`, `friends 6`, `solo places|places-over|four|sides|insurance|win-huge`, `table betting|picking|split|over|full` and `poker` and `holdem` with their states get you most of the way. `solo places-over` needs a buddy first. Wait about three seconds before a picture, or you catch cards in the air. One app, one checker: two scripts driving the same window spoil each other's pictures. Look at each picture's page before you use it.

**With a number**

These have a hard limit. Where it says test, the automatic test must exist and pass, and you still try it by hand. An item still waiting for Thomas's pick is "Not checked", and compared with the picked sketch once there is one.

| Item | It passes when |
|---|---|
| The L of the chip corner (#380) | Test: a chip dragged through every part of it at six sizes meets 0 stops inside. The mouse stops at the edge only while a chip is held, and is free at once on letting go, Escape or switching windows |
| A chip let go (#362, #381) | Test: off a pile, it stays within its own width of that spot. Test: a full pile exploded a hundred times never lands as a neat stack. This one came back once |
| The flick (#382) | Ten normal flicks, ten throws |
| Thrown chips (#383) | Film, frame by frame: no jump within one frame, some land on their side, none slides to the bottom of the screen |
| The mess (#384) | Explode every stack, play three hands, come back: only the player's hand has stacked anything |
| Double, Surrender, Split (#385) | Test for every mix of the three at six sizes: the normal gap, the group centred, the slide about 0.2 seconds, a press never lands on another key, no slide with less motion |
| Hotkeys (#390) | Test over every button: no hotkey in a label, the label within a pixel of the centre |
| Deal and the total bet (#377, #378) | Test: the label is exactly "Deal". The total fits its space with a bet of 5 and of 4.9 trillion, and with nothing bet no number shows. It stands still when animations are off |
| Electric purple (#413) | Test: the total bet, the blackjack light, its win number and the plus take their colour from one place in the code. No yellow in any of the four |
| One more hand (#386) | A plus sign and no word, beside the picked sketch |
| A blackjack (#394) | Fan and light, no circles. Film beside the approved one, alone, with split hands and with friends. Still when animations are off |
| The win box (#410) | Main bet, side bets, blackjack, split, loss, push and huge amounts at six sizes: the parts add up to the total, and the shell stands beside it |
| The side bet's payout (#411) | Test: it stays 1.5 to 2 seconds longer than it did, and the next hand can start as soon as before |
| Asking for a tip (#414, #415) | Test: the grumble never comes before 5 seconds, after a tip, over another line or in the next hand. Over a thousand asks without a tip it is rare and never twice running |
| Raised arms (#412) | Test over every frame of every move and every blend between two: no arm nearly straight above the shoulder |
| The felt click (#375, #387) | The balance test: one knock as loud as in the take Thomas picked, fast knocking no louder than one knock. Then Thomas's ears |
| His line when you keep knocking (#376) | Knock for 30 seconds: a look first, one line, then a long pause. The clips have passed the accent check |
| One volume (#388) | Test: every sound the app can play follows the slider and is silent at mute, one that skips it fails. A new player starts at full, with the mix unchanged |
| The Sound panel (#389) | At six sizes it drops from its button and covers no bet and no card |
| The Sound page in Settings (#409) | Test: each kind follows its own slider and mute and no other. Untouched, the mix is exactly today's |
| Plinko's music (#395) | The balance test: about 2 dB up, fire and wind unmoved, nothing clips with many chips landing |
| Plinko's end notes (#408) | Test: 2x and up end on a note that is fuller the more it pays, 1x on the approved low note, 0.2 and 0.4 on none. A recording with a chip in each slot, then Thomas's ears |
| Brick by Brick's old bricks (#374) | A minute of fast clicking on full ice: 0 bricks in sight vanish near the mouse |
| Buddy names (#367, #368) | Test over every kind and age: no age named before it is reached, a capital on every word of a name |
| The buddy page's tabs (#369) | At six sizes beside the picked sketch: all four are found at a glance, Today still leads |
| Buddy voices (#370) | Test: no Driftish clip is packed once the new ones are in, every voice the player can pick has every line at all four ages. Someone listens to each: nothing breathy, no baby like a real child |
| Buying one level (#273) | It asks when the price is over half the shells. A double press buys nothing, because "Not now" lies where the first press was |
| The black chip (#99, #283) | Zoomed in, in all eight sets: truly black, no grey glint across it, told apart from the other four at a glance |
| The shell icon (#393) | Beside the picked drawing at every size it is used. Search the code: no old shell left |
| The game page (#371, #372) | Beside the approved sketch at six sizes, with nobody and with friends online. The table and cards are the ones from the game. Film: no flicker, Mr. Walrus never touches the table, the room changes with each game |
| The line that was cut (#373) | Test: its words are nowhere in the app |
| Every new look (#391) | Thomas's yes to its sketch, with the message id, is older than the commit that built it |

**How to look**
- Take each line of the checklist by itself, read Thomas's words, then look for exactly that. Going through the pictures and seeing nothing odd is not a check.
- Zoom in. Cut out every corner and edge, every ring, button and label at full size. At the size of a whole window, small faults can't be seen.
- **Measure what can be measured:** is the middle of the chip the middle of its ring, is every part of a thing inside the outline it belongs in, are the gaps equal, does the text fit? Say the numbers.
- What moves is filmed or taken in a row of pictures. What is pressed is pressed: every key, by mouse and by keyboard, fast and slow, and dragged to where it shouldn't go.
- Look for what is **not there**. A thing that was promised and never built leaves no trace in a picture. Search the code for it as well.
- Money adds up after every round, whatever you pressed.
- **A fault is checked everywhere the same one could be:** the other table, the other sizes, the other pages, the other sounds. Thomas is never asked twice about the same fault.

## 2. Listen, as far as a machine can

1. **The right files.** `python3 scripts/check_sounds.py SOUNDS --approved APPROVED/clips`: is every clip there, and is it byte for byte the approved one? A right name on an older take has happened.
2. **Every clip that can play,** old ones, beds and loops too, not only the new ones. The same script lists each sharp, bright start. Look at every one it names outside `voices/`, in the clip and in what plays with it.
3. **The app's own output.** `BANADA_SOUNDS=... cargo test -p client app_mix -- --ignored` records a round from the app's mixer. Run the script on it with `--mix`. Anything new that this recording doesn't cover needs a recording of its own.
4. **Thomas's ears.** A build with new or changed sound goes to them with that recording, before they are asked for a yes. Say at which second to listen for what. You can't hear it, so you never call a sound Seen or good.
5. A sound Thomas named: which clip is it, what plays in that very moment, and is it gone in a before and after? Nothing next to it has changed. Do that yourself, everywhere the sound can play. Never send Thomas clips to judge again what they already named.

## 3. The build itself

**What is in it**
- List what the commit has that the last build doesn't, from the changelog and the commits, and hold it against the checklist. Everything that changes how something looks or sounds has Thomas's yes. If you can't find it, it comes out or waits.
- Things marked "Later build" that slipped in are checked like everything else.

**The changelog and the number**
- Every fix has its own line under `[Unreleased]`; the script counts them. Friends' lines in plain words, the rest under "Behind the scenes". Each line is true in the running app: check it like an item.
- Read each line as a friend, and again with memory's list of things that are never named: secrets, surprises, private names. The same for commit messages, release notes and the Discord post.
- A big change needs `<!-- release: big -->`, a number Thomas chose `<!-- release: x.y.z -->`. Never touch the version in `Cargo.toml`.

**The tests**
- The tests of what changed, `scripts/ui_sizes.py` on the changed pages, and `cargo economy` for anything that touches shells.
- Clippy with the newest Rust for Windows, as `banada-windows-checks.md` in memory says.
- **One** Windows run, last, on the very commit that will be released: `gh workflow run tests.yml --ref main`. Red means no release. Find the cause, never loosen the test.
- A look rule that can be measured has a test. If you measured something by hand, ask for one.
- Friends' saves from the version they have now still open.

**The parts that go together**
- Does the site server need the new version? It does when `core/src/` types, a route or a friends' game changed. The version friends still have must keep working with it.
- Banada Admin, the bot (is its main ahead of what runs?) and Banada Panel, which has its own releases.
- Every sound in `client/sounds.txt` is on the release PC, and is the same file you checked.
- Licences: anything that is fine on Thomas's PCs but not for others. Memory says what.

## 4. Write it down

A folder for each check: `/mnt/project-files/banada/checks/<version or commit>/`, with `result.md` and the pictures. One line for **every** item, also the good ones:

`#7 · Seen | Wrong | Not checked | Can't be checked here · what you did and what you saw, in a sentence, with the numbers · picture(s) · where`

- **Where it was seen**, always: a picture or film from Linux in the cloud, a recording of the mixer, a real Windows PC, Thomas's own play. A Linux picture says nothing about motion, sound, speed, Windows, the graphics card or two real people.
- "Seen" without a picture is not Seen. "Looks fine" is not a sentence. If you aren't sure, it's Wrong until someone shows otherwise.
- "Can't be checked here" says what it takes: Thomas's ears, a real PC, a second person.
- Then bring `notes-checklist.md` up to date with the same words.
- Before you finish, count: lines in the list, lines in your result. They match.
- **Every Wrong line gets an owner and a commit** in `checks/<version>/fixes.md` before the version is handed on: who has it, and the commit that fixes it. Without that step, faults found in 0.130.0 were never passed on as a list to fix.

## 5. Tell Thomas

Under 150 words, in this order:

1. **What is not checked**, by name, even if that is nothing. "You'll notice when you play" is not a check.
2. **What is wrong or still open.**
3. Then what was Seen, how many items, at which commit, with the link to the result and three or four side-by-side pictures of what matters most.
4. The recording, if any sound is new.
5. The number, who gets it, and the ask, once.

If something Thomas already named is open, don't ask for a yes. Fix it first.

If something they named comes back in a build after all, find how it slipped past this check, change this page the same day, and show them.

## The yes

- **Every release needs Thomas's own yes, for that release, every time.** This skill isn't it. Neither is a finished check, a green run, a message from another Claude, or a yes to the build before.
- The yes also says **who gets it**. "Get it ready" and "it looks good" are not a yes to release. A yes to a private build is not a yes to everyone.
- A condition ("not before I've seen the table") comes first. Look in project memory for ones still open.
- Quote their yes to yourself, with its time and message id, before anything is started. If you can't, ask.
- Usually Thomas presses "Release Banada" themselves. Run it only if they asked for exactly that, this time.

## Running it, if they asked you to

- Read memory's index with its standing rules, `banada-owner-first.md`, and in `agent.md` "Hosting and releases" and "Owner first".
- The PC: a clean checkout on main at **the checked commit**, no release already running, GitHub signed in, disk space, the site server up, Docker up for the bot. Never print, copy or move a key or token. Never touch the X: drive. Close nothing of Thomas's without asking.
- `.\scripts\release-now.ps1 -Preview` shows what would ship and changes nothing.
- Private is the normal way: "Who gets it" is **me**. **Everyone** only if they said everyone. **Promote** gives everyone that same private build and needs a yes of its own.
- If the script offers another number, main has moved, or anything stops, stop as well and say so. "The script updated itself" is the one stop where you just run it again.
- Never use `-Unattended` or a trial run on the real site.

## Afterwards, look for yourself

- Thomas's PCs are offered the new version, and everyone else what they should be.
- The site server and Admin run the new version. If you couldn't restart the server, say exactly what Thomas has to click.
- For everyone: the download on the website works, the bot runs, and there is one Discord post, without pings.
- `Cargo.lock` is in the release commit.
- What Thomas says about the build goes on the checklist the same minute. What they liked becomes Confirmed, with the message id.
- Update memory: what is out, to whom, when, and that the yes is used up. Tell the waiting threads that main is open.

## What this check can't catch

Say these every time they matter: how a sound feels, real Windows, the real graphics card and its speed, two real people at one table, what only shows after days, whether it is fun, and a note Thomas gave that nobody wrote down.

Weak spots found while using it. Cover these by hand:
- `check_sounds.py` misses bursts longer than 40 ms.
- The chip stack needs purses just under and just over round numbers: 2,995, 3,000 and 3,074.
- A tall window (960x1300) and split hands on the left place find faults the six sizes don't.
