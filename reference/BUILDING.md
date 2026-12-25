# Building and releasing

The maintainer's own notes, moved here from the README. They are not an offer to copy or build Banada:
see [LICENSE](../LICENSE).

## What's where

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

How to put a site online (built-in server and a Cloudflare Tunnel) is in [HOSTING.md](../HOSTING.md).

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
