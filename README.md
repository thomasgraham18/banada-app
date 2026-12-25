<p align="center">
  <img src="assets/brand/neon-cubes/banada-512.png" alt="Banada's icon: an igloo on a neon block" width="160">
</p>

<p align="center">
  <img src="assets/readme/banner.svg" alt="Banada: game mods for your friends, in one click" width="100%">
</p>

**Banada is a Windows app that puts your mod packs on your friends' PCs.** You publish a pack from
your own PC. Your friends open Banada, pick the game and press Install, and it stays up to date from
then on.

## Why it exists

Playing modded games together usually starts with an evening of tech support. Somebody has the wrong
version, somebody unzipped it into the wrong folder, and somebody gave up. Banada takes over that
part: one person looks after the packs, and everyone else just plays.

It is made for a group of friends, not for the whole internet. You run it from your own PC, you decide
who gets in, and there are no ads or trackers. And because it is a place your friends open
every day, it should be a nice place to be. That is why there is an igloo, and why something lives in it.

<p align="center">
  <img src="assets/readme/home.png" alt="Banada's Home: a neon igloo with your buddy beside it and your friends' buddies in a row" width="900">
</p>

## What it does

### For your friends

- **One-click installs.** Banada finds the game folder itself, Steam games included.
- **Minecraft packs through Prism Launcher.** It sets up Prism if it's missing and installs the whole
  instance. On an update, players choose which of their own changed settings to keep.
- **Clean updates and uninstalls.** Only what changed is downloaded, several files at once, and a
  download that was cut off goes on where it stopped. Overwritten files are backed up and put back on
  uninstall.
- **Help when something breaks.** **Repair** fixes a damaged install, **Check my PC** looks for the
  usual trouble, and **Send files** gets a log or a screenshot to you. With **Request help**, you can see and
  control their PC until either of you stops it. That part runs
  [RustDesk](https://github.com/rustdesk/rustdesk), a separate AGPL-3.0 program that Banada downloads
  when it is first needed.
- **Movies & shows.** If you run [Seerr](https://github.com/seerr-team/seerr) next to Plex, friends ask for
  things to watch from Banada's own page, and you approve them there.
- **WinUtil built in.** [Chris Titus Tech's Windows Utility](https://github.com/ChrisTitusTech/winutil) (MIT)
  with Banada's own page: install apps, tweak and fix Windows. A release of his that was checked for Banada, and nothing runs
  before the player has seen the whole list.
- **Tools and file packs too.** Plain downloads go straight to a folder they choose.

### For you

- **Banada Admin** builds packs visually, publishes them and serves them from your PC, for example
  through a Cloudflare Tunnel. It shows who uses what, whether installs worked, and what friends sent you.
- **Signed and checked.** App updates and pack lists are signed by you, and every file is checked
  against its SHA-256 before it touches a game.
- **Your Minecraft server.** Start, stop and watch it, use its console, update its mods from
  Modrinth, manage players, change settings and back up the world.
- **Banada Panel** is that server page as its own small app, for anyone with a Minecraft server. It
  needs no Banada site or account: [download it here](https://github.com/thomasgraham18/banada-panel/releases).

## Buddies

The first time Banada opens, a block of ice waits at the door. Four odd questions and three taps, and your
buddy hatches: one of twelve arctic animals, with its own two colours, its own temper and an aura nobody
else has. Your answers have a say in all of it. Its mood tells you how things are.
It turns up with a parcel when there is an update, holds a lantern while the server sleeps, and sleeps
itself when nothing needs you.

It grows up slowly, over months, and a little faster when you play, update and use the tools. There
are achievements and hats to earn, and your friends' buddies lined up on Home.

There are three games to play with it: Snow Run, Polar Pulse (a ride over the ice where everything is on the beat)
and Igloo 21 (blackjack against an old walrus). They bring shells for treats and for the Snow Market. Shells are play
money: they can't be bought, cashed in or given away, and they stay on your PC.

<p align="center">
  <img src="assets/readme/buddy.png" alt="The buddy page: traits, numbers and how far it has grown" width="49%">
  <img src="assets/readme/snow-run.png" alt="Snow Run, the mini-game: a narwhal jumping between ice spikes and icicles" width="49%">
</p>

## The look: Line Igloo

An igloo lit by neon on an arctic night. Thin glowing lines on near-black navy, and nothing else.

<p align="center">
  <img src="assets/readme/colours.svg" alt="The colours: ground, cyan, coral, mint, amber, violet and warm white" width="100%">
</p>

- **Everything is an outline.** One or two pixels wide, with square corners and no filled cards. Glow is the
  only depth.
- **One coral thing per screen:** the button that matters most.
- **Colours mean something.** Mint is done, amber is waiting, pink-red has failed.
- **Three typefaces.** Yellowtail for the logo and titles, DM Mono for labels and buttons, DM Sans for reading.
- **Plain words.** The app says what happened and what to do next, without jargon.

Banada Admin wears the same look in black and violet. Banada and Banada Panel can too: there is a switch
for it, and the arctic night stays the default. The full rules
are in [reference/DESIGN.md](reference/DESIGN.md), and the code is in `ui/`.

## How it's built

The project is a Rust workspace:

| Folder | What it is |
|---|---|
| `client/` | The Banada app friends run (egui). Updates itself. |
| `core/` | Shared library: pack formats, game detection, downloading, installing, uninstalling. |
| `admin/` | `banada-admin`, the owner's command-line tool: publish packs, serve the site, sign releases. |
| `admin-gui/` | The owner's visual tool for building and publishing packs. |
| `mccp-core/` | The Minecraft server tools: the server folder, its process and console, mods, Modrinth, backups, players. |
| `mccp-panel/` | The Server panel (egui), shared by the admin tool and Banada Panel. |
| `banada-panel/` | Banada Panel, the standalone Minecraft server app. Updates itself. |
| `ui/` | The shared look (colours, buttons, cards). |
| `installer/` | The Inno Setup scripts for the Windows installers. |
| `scripts/release.ps1` | Builds a release: installer, portable zip and signed update feed. |
| `scripts/release-panel.ps1` | The same for Banada Panel. |
| `example-mock/`, `example-server/` | Example packs and an example published site, for testing. |

## What you need

- Windows 10 or 11
- [Rust](https://rustup.rs) (stable, with the MSVC toolchain)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer. `release.ps1` installs it
  with winget if it's missing.

## Build and run

```powershell
cargo build --release -p client -p banada-admin -p banada-admin-gui
.\target\release\banada.exe
```

The app connects to the server its build was made for. To build one that talks to your own
server, set `BANADA_SERVER_URL` before building:

```powershell
$env:BANADA_SERVER_URL = "https://your-site.example.com"
cargo build --release -p client
```

## Make a release

Releases and pack lists are signed, and the app only trusts the public keys built into it. To
release your own build, make your own two keys once. Keep the private keys safe and never
commit them.

```powershell
cargo build --release -p banada-admin
.\target\release\banada-admin.exe keygen --out "$env:USERPROFILE\.banada\release-key"
.\target\release\banada-admin.exe keygen --out "$env:USERPROFILE\.banada\content-key"
```

Each `keygen` prints a public key. Put the release key's public key in
`client\release_pubkey.txt` and the content key's in `client\content_pubkey.txt`.

Then set the version in the root `Cargo.toml`, write the release notes in a text file, and run:

```powershell
.\scripts\release.ps1 -Site C:\path\to\your\site -Notes .\notes.txt
```

It builds everything into `target\release-artifacts\<version>\` (installer, portable zip, and
the signed `latest.json` feed), copies them into `<site>\app\`, and rebuilds the admin GUI.

To try the release and self-update steps on your own PC without your real key, add
`-ServerUrl`. That builds a test app signed with a separate test key (made the first time) and
publishes it into the example site. The example packs aren't signed, so this test is for the
update feed only:

```powershell
.\scripts\release.ps1 -Site .\example-server -Notes .\notes.txt -ServerUrl http://localhost:8000
.\target\release\banada-admin.exe serve --site example-server --port 8000
```

How to put a site online (built-in server and a Cloudflare Tunnel) is in `HOSTING.md`.

### Banada Panel

Banada Panel has its own version (`banada-panel\Cargo.toml`), signing key and update feed: its
releases on GitHub. Make its key once and put the public key in `banada-panel\release_pubkey.txt`:

```powershell
.\target\release\banada-admin.exe keygen --out "$env:USERPROFILE\.banada\banada-panel-release-key"
```

Then run:

```powershell
.\scripts\release-panel.ps1 -Feed C:\path\to\panel-feed -Notes .\notes.txt
```

and upload the four files in `<feed>\app\` (`latest.json`, `latest.json.sig`, the installer and
the portable zip) to a new GitHub release tagged `v<version>`. The app looks for updates at
`https://github.com/thomasgraham18/banada-panel/releases/latest/download`; build with
`-UpdateUrl` to use another place.

## Privacy

**Banada** talks only to the site of the friend who runs it (and, when you ask it to set up
Prism Launcher, to GitHub for Prism's official installer). With each request it sends a random
code made on your PC and the app's version. The code says nothing about you; the owner uses it
to let your PC get packs, and to see which friends use Banada and whether installs worked.
Banada also sends the owner its activity log every couple of minutes: what it did, how long it
took, what was slow and what broke (paths, the names of files you send, messages and passwords are
left out). The owner can switch that off for everyone. Settings has a switch that stops it and asks
the site not to log what you download. Like any website, the site also notes the internet address each request comes
from and, through Cloudflare, its country. The **Send to** card in Settings sends a message and
diagnostics only when you press it; paths outside Banada's own folders are left out. A report, a failed
install and **Request help** also say what kind of PC it is and how it is doing: Windows
version and its waiting updates, processor, memory, graphics card and driver, drives (free space,
health, temperature), screens' refresh rates, antivirus, Java, and how often the PC crashed lately. For a pack with a Minecraft server, Banada asks that server
whether it is online and how many are playing, as Minecraft's own server list does. **Send files** sends
only the files you choose. All of this stays on the owner's PC, and there are no ads or trackers. Banada also keeps a
count of your year (days opened, time played and the like) on this PC only, and sends none of it.

Some things are shared among the friends on the same site: your buddy and how far it has grown, your Snow Run
and Polar Pulse scores, the first name the owner gave you, and whether you have Banada open. If the owner linked their Discord
bot, it also tells their channel when a buddy hatches, grows up or earns an achievement. Turning off the usage
switch in Settings stops all of that. While Discord is open on your PC, your own Discord profile can show the pack you're playing;
that has its own switch.

**Signing in with Discord** is only needed for what friends share: your buddy, the friends' buddies, Request help
and Send files. Banada asks Discord for your name, picture and account number, and nothing else: no e-mail,
servers or messages. The owner's PC keeps those, which of your PCs are yours, and your buddy's progress. It never
sees your password, and doesn't keep Discord's own token.
If the owner linked their Discord bot, it also checks whether you are in their Discord server and which roles you have there. **Sign out** is in Settings.

**Movies & shows** is only used if you open it. Signing in with Plex happens on Plex's own page in your browser. The
Plex sign-in that comes back is a key to your whole Plex account: Banada hands it to the owner's request server
(Seerr), which keeps it, and does not save it itself. Banada keeps Seerr's session, encrypted on your PC. What you
search for and ask for goes to Seerr only, and posters are loaded from TMDB, which sees your internet address.

**Banada Panel** sends nothing about you to anyone. It talks to Modrinth when you check for or
search mods, and to GitHub to check for its own updates.

## Security

How to report a problem, and how the apps protect you: [SECURITY.md](SECURITY.md).

## Licence

All rights reserved: see [LICENSE](LICENSE). Third-party parts keep their own licences.
