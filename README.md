# Banada

Banada is a Windows desktop app that makes installing game mods easy for people who aren't
technical. One person (the owner) publishes mod packs from their own PC; their friends open
Banada, pick a game and click Install. Banada finds the game folder, downloads the files,
checks every one against a signed pack list, and can update or cleanly uninstall them later.
It also installs Minecraft packs through Prism Launcher and handles plain file downloads.

The project is a Rust workspace:

| Folder | What it is |
|---|---|
| `client/` | The Banada app friends run (egui). Updates itself. |
| `core/` | Shared library: pack formats, game detection, downloading, installing, uninstalling. |
| `admin/` | `banada-admin`, the owner's command-line tool: publish packs, serve the site, sign releases. |
| `admin-gui/` | The owner's visual tool for building and publishing packs. |
| `ui/` | The shared look (colours, buttons, cards). |
| `installer/` | The Inno Setup script for the Windows installer. |
| `scripts/release.ps1` | Builds a release: installer, portable zip and signed update feed. |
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
