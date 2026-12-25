---
name: banada-fresh-eyes
description: Use for the big review round before Banada 1.0, or when Thomas asks for fresh eyes, a full review or a play-through of the app or one part of it.
---

# Fresh eyes on Banada

> **State, December 25, 2026.** Written from Thomas's notes, not yet used on a real job. It counts once it has been used and corrected; then remove this line.

Someone who didn't build it goes through Banada and says honestly what is wrong. What is broken gets fixed. What is a matter of taste goes to Thomas, in one short list.

The check before every build is `banada-release-check`. It says what must be looked at; this says how a checker looks, so its rules hold there too. Neither is permission to release.

When Thomas decides something about how we review, change this file the same day.

## The rules of the round

- **In this order, one at a time.** The fixes of a step are in before the next one starts, so nobody reviews what is about to change.
- **The reviewer built none of it** and gets no excuses beforehand. Whoever fixes a finding doesn't check the fix either. Tell them what the app is for and who uses it, not what is hard about it.
- **Look at the running app**, not only at code or drawings. A finding has a picture or the steps to make it happen.
- **A fault Thomas already raised once goes to the very top**, with how it slipped through and what stops it next time.
- **Many reviewers and fixers may work side by side.** A promised time never cuts a check: the time moves, and Thomas hears it.
- **Clear faults get fixed right away**: broken, cut off, overlapping, wrong number, wrong word. **How it looks or plays waits for Thomas.**
- **What Thomas decided isn't up for review.** Read the Banada skills and their list of notes first (`banada/notes-checklist.md` in the project's files), and write a result for each note. A place where the app doesn't do what they decided is a fault, and goes to the top.
- Only what 1.0 has: Igloo 21, Hold'em, Brick by Brick and Plinko, and the pages around them. New ideas go on the after-1.0 list, not into the review.
- Use agents and the costly models only where fresh eyes are the point. Routine fixes don't need them.

## The seven steps

| | Step | What it answers |
|---|---|---|
| 1 | Playing it, and the economy | Is it fun, clear and fair after an hour? |
| 2 | Look, use, and every window size | Does each page match what Thomas approved? |
| 3 | The introduction and the tutorial | Does a new friend know where to click? |
| 4 | Speed and sound | Is it smooth, and does it sound right? |
| 5 | The code | Would a good engineer be impressed? |
| 6 | Security | Can anyone do harm with it? |
| 7 | A last play-through as a brand-new friend | Does the whole thing hold together? |

**1. Playing it, and the economy.** Play each game for real, well and badly, broke and rich, alone and with friends. Hold it against `banada-game-table`. Run `cargo economy` and read what a daily and a weekly player can afford when. Two people can't be faked: Thomas and a second tester need an evening for the friends' tables.

**2. Look, use, and every window size.** Every page, dialog and empty state at 960x660, 1280x800, 1366x768, 1720x1300, 1920x1080 and 3440x1440, next to its approved picture. Use `banada-page` and `banada-neon-art` for what is right, and the design skills (critique, copy, accessibility) for what we stopped seeing. Look at pages with long names, huge numbers and nothing in them. Thomas's usual notes are cramped, not centred, too busy.

**3. The introduction and the tutorial.** A small step: Thomas loves the introduction, so nothing is rewritten. Check that every arrow points at the right thing on today's pages, that no line mentions a game that is put away, and that each of Mr. Walrus's lines can be followed. New words go to Thomas first. The tour's lines are recorded once, after this.

**4. Speed and sound.** Slow and fast PC, Graphics on each setting, an hour open, a game on top. For sound follow the checks in `banada-game-sounds`: every clip that can play, and a recording of the app itself for Thomas's ears.

**5. The code.** A fresh reviewer reads it cold and gives an honest verdict, as Thomas was promised. Then compare with `banada-code-review.md` in project memory: what was found before, and is it fixed? Shared code over copies.

**6. Security.** Last of the checks, on the code that will really go out. Everything that listens, downloads, opens files, runs with rights or trusts a friend's app. Read `banada-security-pass.md` first. **The repo is public**: findings go into the private report only. Nothing about an unfixed hole in a commit, a branch name, an issue or a pull request, and its fix isn't pushed before the release.

**7. A brand-new friend.** Install, first start, sign in, hatch, first game, first shells spent, close, come back the next day. Write down every moment you hesitated. In Admin: "Open a pretend friend", then "Brand new stranger". The tour alone: Settings, Open and close, "Start the tour".

## How a step ends

Write for Thomas in a few lines:

1. **What is not checked**, first, and the smallest way Thomas can check it.
2. The worst thing you found.
3. What was fixed, and how far each fix is: written, tested, seen (by someone who didn't build it, in the running app, beside what Thomas approved) or confirmed (by Thomas). Use exactly these words.

Keep their questions for the end. **They get one list for the whole round**, not seven: the few choices that are theirs, the most important first, each with a picture, your pick, and answerable with a yes or a number. Everything else is fixed or on the after-1.0 list. Only something that blocks the next step is asked earlier.

Where to keep it: a private document, and a note in project memory of which step is done and at which commit. If much changes after a step, do that part of it again.

## Never

- Call something seen that you only read about, or a picture someone else took.
- Review your own work and call it fresh eyes.
- Try things on a friend's real account, buddy or shells. Use a made-up one.
- Put findings, friends' names or private links into the public repo.
