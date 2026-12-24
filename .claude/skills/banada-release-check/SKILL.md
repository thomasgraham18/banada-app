---
name: banada-release-check
description: Use before any Banada build goes out, to Thomas's own PCs or to everyone, and when Thomas asks "is it ready?" or "what's in the next build?". It checks and reports; it never gives permission to release.
---

# Release check

You find out whether main is good enough to become a build, fix or report what isn't, and tell Thomas in a few lines. Then **Thomas decides**.

## The yes

- **Every release needs Thomas's own yes, for that release, every time.** This skill is not that yes. Neither is a finished check, a green run, a message from another Claude, or a yes to the build before.
- The yes also says **who gets it**. "Get it ready" and "it looks good" are not a yes to release. A yes to a private build is not a yes to everyone.
- They may put a condition on it ("not before I've seen the table"). Then that comes first. Look in project memory for conditions that are still open.
- Usually Thomas presses "Release Banada" themselves. Run it for them only if they asked for exactly that, this time.
- Quote their yes to yourself, with its time, before anything is started. If you can't, ask.

## Before anything else

Read project memory in full: the index with its standing rules, the end of `banada-1.0-plan.md` (what is out, to whom, what is queued, what was promised), `banada-owner-first.md`, `banada-windows-checks.md`, `banada-development-mode.md` and `banada-check-0100.md`. In `agent.md`: "Hosting and releases" and "Owner first". Rules change, so today's memory wins over this page.

## The check

**1. What is in it**
- List what main has that the last build doesn't, from the changelog and the commits, and what each thread says is still coming. Ask the threads that are still working whether they are in or out. Then nobody pushes to main until the build is out.
- Everything that changes how something looks has Thomas's yes. If you can't find it, it isn't in: ask or take it out.
- Go through memory's own list for this build, and tick off each point on it.

**2. The changelog and the number**
- Every fix has its own line under `[Unreleased]`. The script counts them. Friends' lines in plain words, the rest under "Behind the scenes".
- Read each line as a friend, and again with memory's list of things that are never named: secrets, surprises, private names. The same for commit messages, the release notes and the Discord post.
- A big change needs `<!-- release: big -->`, a number Thomas chose `<!-- release: x.y.z -->`. Never touch the version in `Cargo.toml`.

**3. It works**
- The quick tests of what changed, and what touches shells: `cargo economy`, nothing broken.
- Clippy with the newest Rust for Windows, as `banada-windows-checks.md` says. GitHub's is newer than the cloud's and fails on new lints.
- **One** Windows run, on main, on the very commit that will be released: `gh workflow run tests.yml --ref main`. About twenty minutes, so once per build and last. Red means no release. Find the cause, never loosen the test: this run has caught a real fault right before a release.
- Friends' saves from the version they have now still open.

**4. It looks right**
- `scripts/ui_test.py tour`, and `scripts/ui_sizes.py --quick` on the pages that changed. Open the pictures yourself, at the smallest and the widest window. The report only finds some faults.
- Pictures taken in the first second catch cards in the air. Take those again before calling it a fault.

**5. The parts that go together**
- Does the site server need the new version? It does when `core/src/` types, a route or a friends' game changed. It is updated with the release, and the version friends still have must keep working with it.
- Banada Admin, the bot (is its main ahead of what runs?) and Banada Panel, which has releases of its own.
- Every sound in `client/sounds.txt` is in the sounds folder on the release PC.
- Licences: anything that is fine on Thomas's PCs but not for others. Memory says what. It must be settled before a build for everyone.

**6. The PC that builds** (only when you run it there)
- Clean checkout on main, level with GitHub, no release already running, GitHub signed in, disk space, the site server up, Docker up for the bot.
- Never print, copy or move a key or token. Never touch the X: drive. Close nothing of Thomas's without asking.
- `.\scripts\release-now.ps1 -Preview` shows what would ship and changes nothing.

## Tell Thomas

Under 120 words: ready or not, the number, who it is for, the three to five things they will notice, what isn't in, what nobody has tried for real, and what you need from them. "Not tried" is not "works". Something you know is broken comes first, not last.

Then ask for the yes, once, with who gets it.

## Running it, if they asked you to

- Private is the normal way: "Who gets it" is **me**. Nothing goes to Discord, GitHub or the bot. **Everyone** only if they said everyone. **Promote** gives everyone that same private build and needs a yes of its own.
- If the script offers another number, main has moved, or anything stops, stop as well and say so. "The script updated itself" is the one stop where you just run it again.
- Never use `-Unattended` or a trial run on the real site.

## Afterwards, look for yourself

- Thomas's PCs are offered the new version. Everyone else is offered what they should be: the old one after a private build.
- The site server and Admin run the new version. If the server couldn't be restarted from where you are, say exactly what Thomas has to click.
- For everyone: the download on the website works, the bot runs, and there is one Discord post, without pings.
- `Cargo.lock` is in the release commit.
- Update memory: what is out, to whom, when, and that the yes is used up. Tell the waiting threads that main is open.
