# 🍌 Banada

**Game mods for your friends, in one click.** Banada is a Windows desktop app for people who
just want to play. You publish mod packs from your own PC; your friends open Banada, pick a game
and press Install. Banada does the fiddly parts for them.

## ✨ Features

- 🎮 **One-click installs.** Banada finds the game folder itself (Steam games included), so
  nobody has to dig through `Program Files`.
- ⛏️ **Minecraft packs via Prism Launcher.** It sets up Prism if it's missing and installs the
  whole instance. On an update, players choose which of their changed settings to keep.
- 🔒 **Signed and checked.** Pack lists are signed, and every file is checked against its
  SHA-256 before anything touches the game.
- ♻️ **Clean updates and uninstalls.** Updates download only what changed, files that were
  overwritten are backed up and put back on uninstall, and a damaged install can be repaired.
- ⚡ **Fast downloads.** Several files download at once, and interrupted downloads resume.
- 📦 **Plain downloads too.** Tools and file packs go straight to a folder you choose.
- 🛟 **Help from the owner.** A friend presses **Request help**, and the owner can see and control
  their PC until either of them stops it. Nothing to install or set up. It runs
  [RustDesk](https://github.com/rustdesk/rustdesk), a separate AGPL-3.0 program that Banada downloads
  when it is first needed.
- 🔄 **Updates itself.** Friends get new versions of Banada automatically, signed by you.
- 🛠️ **An admin tool for the owner.** Build packs visually, publish them, and serve them from
  your PC (through a Cloudflare Tunnel, for example).
- 🧊 **Banada Panel, for anyone with a Minecraft server.** The admin tool's Server page as its own
  small app: start, stop and watch your server, use its console, update mods from Modrinth, manage
  players, edit settings and back up the world. It needs no Banada site or account. Downloads are
  on [its releases page](https://github.com/thomasgraham18/banada-panel/releases).

## 🧱 How it's built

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

## 🔐 Privacy

**Banada** talks only to the site of the friend who runs it (and, when you ask it to set up
Prism Launcher, to GitHub for Prism's official installer). With each request it sends a random
code made on your PC and the app's version. The code says nothing about you; the owner uses it
to let your PC get packs, and to see which friends use Banada and whether installs worked.
Settings has a switch that asks the site not to log what you download. Like any website, the site also notes the internet address each request comes
from and, through Cloudflare, its country. **Send to <owner>** in Settings sends a message and
diagnostics only when you press it; paths outside Banada's own folders are left out. A report, a failed
install and **Request help** also say what kind of PC it is and how it is doing: Windows
version and its waiting updates, processor, memory, graphics card and driver, drives (free space,
health, temperature), screens' refresh rates, antivirus, Java, and how often the PC crashed lately. For a pack with a Minecraft server, Banada asks that server
whether it is online and how many are playing, as Minecraft's own server list does. All of
this stays on the owner's PC: nothing goes to anyone else, and there are no ads or trackers.

**Banada Panel** sends nothing about you to anyone. It talks to Modrinth when you check for or
search mods, and to GitHub to check for its own updates.

## Security

How to report a problem, and how the apps protect you: [SECURITY.md](SECURITY.md).

## Licence

MIT: see [LICENSE](LICENSE).
