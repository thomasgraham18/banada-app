# Changelog

All notable changes to this project are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (while the version is 0.y,
MINOR for features or breaking changes and PATCH for fixes).

## [Unreleased]

## [0.4.1] - 2026-12-19

### Changed
- **Faster installs.** Mod packs and Minecraft packs download up to six files at a time instead
  of one after another, so packs made of many small files no longer wait on each request in
  turn. Every file is still checked against the signed pack list before anything is installed.

## [0.4.0] - 2026-12-19

### Changed
- **A livelier look.** Banada draws its own title bar (the Windows frame is gone): the logo, and
  minimize, maximize and close buttons; drag it to move the window, double-click it to maximize,
  and resize from any edge. Closing still waits for running work, as before.
- Buttons, progress bars, the logo and the selected page use a violet-to-pink gradient; cards
  have soft shadows and lift on hover; the navigation has icons; Home opens with a greeting and
  shows each feature with its icon; hover and selection fade in.
- Long names and descriptions wrap beside their buttons instead of running under them, and the
  Mods table cuts long names with "…" and drops its Version, Size and Files columns when the
  window is narrow. The Mods table and pack panel show pack names instead of their ids.
- Scroll bars sit at the window's right edge and no longer cover the text.

## [0.3.0] - 2026-12-18

### Added
- **Signed pack lists.** The admin tool signs `catalog.json` and every manifest with the owner's
  content key; the app checks the signature before using them and refuses anything unsigned or
  changed, with a plain message. Apps up to 0.2.0 ignore the signatures.
- **Copy diagnostics** in Settings: version, Windows version, how Banada is installed, its
  folders, the last server checks and recent errors, without paths to your own files.
- The admin tool keeps a log (`%APPDATA%\banada-admin\logs\admin.log`); Publish opens its folder.
- **Close anyway** when closing during a task: tasks stop where it's safe, then Banada closes.
- **Minecraft packs through Prism Launcher.** A Minecraft page lists the owner's modpacks. Banada
  finds Prism Launcher (or you point it at your copy, or it downloads and runs Prism's official
  installer, checked against the release's SHA-256), installs each pack as its own Prism instance
  `Banada-<pack>`, and Launch opens it in Prism, joining the pack's server if it has one. Updates
  show on Home like mod packs. Your other Prism instances and Prism's settings are never touched;
  worlds and their backups, screenshots, logs, Distant Horizons data, map and waypoint data
  (JourneyMap, Xaero) and seen player names are never part of a pack, so updates and
  removal leave them alone. When an update would replace settings you changed (keybinds and video
  in `options.txt`, mod configs, the server list), you choose file by file which to keep; mods and
  everything else always update. A replaced setting is backed up and put back if you remove the
  pack. Installing and removing wait until Prism is closed.
- Admin: **Import Prism export** (GUI Minecraft page and `banada-admin import-prism`): shows what
  will ship and what never does, drops this PC's Java and play-time settings from `instance.cfg`,
  and stores the pack in `mock/minecraft/<id>/`. Importing a newer export publishes a new
  version. Name, description and server address are editable.

### Changed
- Uninstalling removes only the folders the install created (once empty); a folder you already
  had stays, even if empty. An update that drops files removes the folders it made for them.
- An update that reuses files says "Checking existing files" instead of "Downloading pack".
- Admin: "Publish all" leaves out packs with no files (listed as a warning); the public address
  light turns green right after publishing; the install-place settings have plain labels.
- **The admin tool looks like the app.** A left side bar leads to Mods, Downloads and Publish.
  Downloads is a simple list: name it, drop files in, publish. No games or install settings.
  Mod packs keep their game; where files install is under "Advanced options". Plain words
  throughout (no "slug", "resolver" or "kind").
- **One Publish button** shows what will change (new and updated packs, versions, size) and
  publishes everything at once, with progress.
- The public address light now tells "nothing published yet" from "can't be reached".
- Download packs move into their own folder (`mock/downloads/`) the first time the new admin
  tool opens a workspace. Their ids and published versions stay the same, so friends see no
  update.

## [0.2.0] - 2026-12-18

### Added
- **The app is now a hub.** A side bar leads to Home, Mods, Activity and Settings. Home greets
  you, shows a card per feature (Mods says how many packs are installed and offers "Check for
  updates") and the latest activity.
- **Activity page:** work in progress with a progress bar and Cancel, and a list of what
  finished, failed or was cancelled. A dot on Activity in the side bar means something new.
- **Settings page:** choose whether the app opens on Home or where you left off; shows the
  version and the data folder. Settings are kept in `settings.json` next to the install
  records; a damaged settings file is set aside and the defaults are used.
- Closing the window while something is installing is refused with a short explanation.
- The app now ships its own UI font (Inter), so text looks the same on every PC.
- The program is now `banada.exe`. A **portable copy** keeps its data in a `data` folder next
  to the exe when a `portable.txt` file sits beside it; otherwise data stays in
  `%LOCALAPPDATA%\BanadaMods` as before.
- A log file (`logs\banada.log` in the data folder, at most about 2 MB) records startup, tasks
  and errors. Settings has an "Open log folder" button and says whether the copy is installed
  or portable.
- **Banada updates itself.** It looks for a new version shortly after it opens and every 6 hours
  (this can be turned off in Settings, which also has "Check now"). A new version shows a bar at
  the top, a dot on Settings and the release notes. "Update" downloads the installer, checks it,
  and restarts Banada on the new version; a portable copy instead saves the new zip to Downloads.
  Updates must be signed with the owner's key, and every download is checked before it is used;
  if anything goes wrong nothing changes and a plain message says what happened (also on the
  next start, if an update didn't finish). Test versions are never offered to normal copies.
- A **Windows installer** (per user, no administrator rights): Start menu shortcut, optional
  desktop shortcut, and an entry in Windows' installed apps. Uninstalling keeps your mod
  records, so mods installed by Banada can still be removed later.
- **Downloads page:** packs of plain files (wallpapers, tools, documents) are saved straight to
  a folder, nothing installed. Download a whole pack or tick single files and folders; save to
  Downloads or a folder you choose (remembered). Nothing is ever overwritten: a second copy is
  saved as "Name (1)". Each download shows progress and has Cancel (which leaves nothing
  behind); several can run at once, also while mods install. A history lists the last 50 with
  "Show in folder". Home shows how many packs there are to download.
- Downloads that break off (network drop, closing the app mid-file) continue where they
  stopped next time instead of starting over; every file is still checked in full.
- Admin: each pack has a kind, `mods` (installed into a game) or `files` (plain downloads),
  set in `pack.json` (`experience`) or the builder's kind dropdown.
- **Banada notices new content.** Shortly after it opens, every 15 minutes (can be turned off
  in Settings) and on "Check now", it looks for new versions of packs. Home gets an
  "Updates" section with a button per pack and badges on the Mods and Downloads cards, and
  each new version is announced once. Nothing is updated until you press the button. If the
  server can't be reached, only the status line says so ("Server offline · last checked").
- Mods updates say what changes (files added, changed, removed) and how much there is to
  download, and only download what actually changed: unchanged files are reused from the game
  folder after being checked.
- Downloads says when a pack you downloaded has a new version; "Download new version" saves
  it as a new copy next to the old one.

### Changed
- A mod pack only shows "Update" when the server has a *newer* version; if the server goes
  back to an older one, nothing is offered.
- **Breaking (server format):** the pack list is now `catalog.json`, one entry per pack with
  its kind. Publishing writes it and leaves a `games.json` that tells older copies to update.
- The admin GUI now has the same look as the app (shared colours, Inter, the app's buttons).
- New look: dark, rounded cards, one accent colour, Segoe UI for text and JetBrains Mono for
  paths and versions (spec in `reference/DESIGN.md`, shared code in the new `banada-ui`
  crate). The Mods screens work exactly as before, in the new style.

### Fixed
- Uninstalling now also removes the folders it left empty (never the game or Documents folder
  itself, and never a folder that still holds anything else).
- The game folder line no longer says "Not found" right after installing another pack for the
  same game.
- Choosing "Keep it" when asked to uninstall no longer hides the installed-version line.

### Changed (breaking: manifests are now schema 3)
- **Free install locations replace fixed roots and install targets.** Every top-level folder
  of a pack is a *location* with any name. pack.json `locations` gives each one a kind:
  `game`, `steam_workshop`, `ask` (the player picks the folder), `custom` (`C:/Games/Foo` or
  `%USERPROFILE%/Foo`), or a standard folder: `documents`, `downloads`, `desktop`, `pictures`,
  `music`, `videos`, `home`, `app_data`, `local_app_data`, `program_data`, `saved_games`
  (optional `folder` = subfolder). A folder without settings gets its kind from its name
  (`DOWNLOADS` -> downloads, `GAME` -> game, ...); any other name is `ask`. Several locations may
  share a kind.
- Verify files are optional everywhere. For `game`/`ask` they are a soft check: a picked folder
  without the file gets "that folder doesn't contain ..." with **use it anyway**. For other
  kinds a missing verify file still stops the install before anything is downloaded.
- A game location needs nothing: with no Steam app id or folder name the player just picks it.
- Admin: problems are now errors (block publishing) or warnings (shown only). Empty packs,
  games without `game.json` (named after their folder) and games without detection publish.
- Client: asks for each `game`/`ask` folder in turn and remembers them in the receipt.
- Formats: manifests use `locations` + per-file `location` (schema 3; older clients show
  "update the app"). Schema 1-2 manifests, old receipts (`root`, `game_path`, `targets`,
  `workshop_path`) and old pack.json `targets` are still read and converted. Receipts now store
  the folder each location used (`locations`), and uninstall works from those alone. The first
  publish after this change bumps every pack's patch version.

### Fixed (from a safety review of the change above)
- Two locations that are the same folder (or one inside the other) can no longer write one file
  twice: the install stops before downloading ("Two parts of this mod would be put in the same
  place...").
- Uninstall deletes only the backups it put back, never the whole backup folder, so an original
  kept for a file the player edited survives a later move or uninstall.
- A location whose folder is missing or unreachable (e.g. an unplugged drive) is skipped without
  freeing its originals; the client says how many files weren't touched.
- The link check only treats "not found" as missing; staging files (`.banada-part`) that are
  links are refused; folders are checked again right before each file is moved into place; an
  old receipt that can't be converted shows as a damaged record (with Repair).
- The public server address is now `https://banadaapp.thomasg.ca` (client default, admin tool and CLI;
  the admin tool updates old saved settings). `HOSTING.md` explains the tunnel, port 8787 and caching.

### Added
- Built-in web server for the site folder, so the admin tool itself is what the Cloudflare Tunnel
  points at (no Caddy/Python needed). Library: `banada_admin::server` (`start`, `ServerOptions`,
  `ServerHandle`, `RequestLog`), built on `tiny_http`. Serves only `GET`/`HEAD` of `/games.json`,
  `/manifests/<id>.json` and `/blobs/<xx>/<sha256>` (everything else 404, other methods 405),
  never follows links inside the site, streams files with `Content-Length`, supports a single
  `Range` (206/416), and sends `Cache-Control` itself (`no-cache` for JSON, `immutable` for blobs).
  - CLI: `banada-admin serve --site <dir> [--port 8787] [--bind 127.0.0.1]` prints one line per
    request until Ctrl+C.
  - Admin GUI: starts serving `<workspace>\site` on `127.0.0.1:<serve_port>` (default 8787) at
    launch when `auto_serve` is on (default); the status bar shows `serving :8787 [ stop ]`,
    `not serving [ start ]` or the reason it couldn't start (e.g. port in use) in red, plus a
    request count and the last request. `[ start ]`/`[ stop ]` are remembered. Closing the window
    stops serving. New config fields `serve_port` and `auto_serve` (old config files still load).
- Steam Workshop install target. A target `{ "resolver": "steam_workshop", "app_id": "<steam app
  id>", "folder": "<workshop item id>" }` (app id required and numeric; folder and verify file
  optional) sends files under the new root `STEAM_WORKSHOP` to
  `<steam library>\steamapps\workshop\content\<app id>\<folder>`, in the library that holds the
  game. Missing folders below `steamapps` are created; if the game isn't in a Steam library the
  install stops before downloading anything ("Couldn't find the Steam Workshop folder for this
  game. Is it installed through Steam?"). Workshop-only packs never ask for a game folder; a pack
  with game and workshop files finds each on its own. Receipts record the folder used
  (`workshop_path`, optional; old receipts still load) so uninstall works without Steam.
  Manifests stay schema 2.
- Client: the summary/path line names it, e.g. `steam workshop\480\2934567891`.
- Admin: a `STEAMWORKSHOP` folder in a pack (any case; `sources` keys `STEAMWORKSHOP/...`);
  `check_targets` requires a numeric app id and a workshop target for those files.
- Admin GUI: "steam workshop" in the target dropdown (after "epic install") with "steam app id"
  and "workshop item folder (optional)"; the tree shows `<steam workshop>`, files there extract to
  `<workshop>\...`.

### Changed
- Admin: install locations are set **per pack** instead of per game. `pack.json` gains `targets`
  (steam/gog/epic install with app id, install folder name and verify file; documents, appdata,
  local appdata with an optional subfolder; one per location). Published manifests are schema 2
  with `targets`; `games.json` stays schema 1. A pack without targets uses the game's old
  `game.json` detection settings, so existing workspaces keep working. Publishing/building refuses
  a pack whose targets a client couldn't use (files in GAME without a game install, missing verify
  file, two targets for one location, non-numeric Steam id) and names the pack; drafts that are
  only listed are never refused.
- Admin GUI: the main screen's game section is just display name and slug (older game.json
  settings are kept when saving). The builder has `[ install targets ]`, a window to edit the
  pack's targets with inline checks; the tree shows only locations that have a target or files.
  New packs start with a game-install target.

### Added
- Pack-level install targets (manifest `schema_version` 2; v1 manifests still work). A target
  says where one root goes: the game install (`steam`/`gog`/`epic`, found by detection) or
  Documents/AppData/LocalAppData plus an optional subfolder (`folder`) and an optional
  `verify_file` that must exist there (else: "Couldn't find ... on this PC, so nothing was
  changed", before anything is downloaded).
- Packs with no files in the game folder no longer look for or ask for the game. The library's
  path line then reads `installs to appdata\Foo (no game folder needed)`; it now follows the
  selected pack.
- Steam detection falls back to `steamapps\common\<folder>` in every library (accepted only if the
  verify file is there) when there's no app id or appmanifest. GOG/Epic detection is still not
  implemented (the player picks the folder).
- Receipts record the pack's targets (optional field, old receipts still load) so uninstall
  rebuilds the same folders offline. An empty `game_path` means "no game folder".

### Changed
- Upgrading a pack whose targets moved (or that dropped its game files) first undoes the old
  install in its old folders, instead of leaving those files untracked.
- Fixed stray spaces in the "damaged record was set aside" message.

### Added
- `admin-gui/` (`banada-admin-gui`): visual editor for the mod server, matching
  `reference/admintoolmain.png` and `reference/admintoolbuilder.png`. Main screen: games list
  (live/draft), game settings (store, app id, verify file, detect order) and a packs table.
  Builder: a folder tree that mirrors the game install, drop or add files (copied into the
  workspace), rename/delete folders, preview the manifest, "build only" (to `build/`, not live)
  and "build & upload" (publishes to `site/`). Header fields autosave. First run asks for a
  workspace folder (settings in `%APPDATA%\banada-admin\config.json`).
- Library: draft packs, per-pack publishing (`PublishOptions::only`), `plan` (live / modified /
  draft / unpublished), a hash cache, and workspace/folder editing with path validation.
- Manifests may carry `requires` (pack ids; shown by tools, not enforced by the client yet).

### Added
- `admin/` crate (`banada-admin`): command line that turns a mock directory into the static site.
  `publish` (hashes files, writes blobs/manifests/games.json, bumps versions automatically when a
  pack's files change), `check` (verifies a site as a client would), `prune` (lists/deletes unused
  blobs). The logic is a library so a future visual editor can reuse it.
- `example-mock/` is the source the example server is generated from.
- Admin library groundwork for a visual editor: `workspace` module (list/save/rename/delete games
  and packs; read a pack's file tree; add/rename/delete folders; copy dropped files and folders in,
  validated and link-free, recording where each came from in `pack.json` `sources`); `plan()`
  (Draft / Live / Modified / Unpublished per pack, writes nothing); `HashCache` to skip re-hashing
  unchanged files; `PublishOptions::only` to publish some packs and keep the rest as published.
  `pack.json` gains `draft` (never published; an empty pack is allowed only as a draft), `requires`
  and `sources`; `game.json` gains editor-only `store`, `install_folder` and `detect`.
- Manifests may list `requires` (ids of packs this one needs; display only). Optional and omitted
  when empty, so no schema bump.

### Added
- Install page (`reference/ui visual reference - installing page.png`): clicking install/update opens
  a full-window page with the five steps (download pack, verify files, extract files, copy into
  game folder, done), a 48-character purple progress bar with the current file, a timestamped
  log and `[ esc ] cancel`. Esc or Enter returns to the library when it finishes.
- Progress is now reported per phase with the file being worked on (`Progress` in core).
- New client look matching `reference/UI visual reference.png`: dark monospace theme (JetBrains Mono,
  SIL OFL, embedded in the exe), top bar, games sidebar with filter, tabs (all/installed/updates),
  pack table, "selected" panel, footer. Keyboard: Up/Down select, Enter installs, `/` filters.
- Several packs per game. `games.json` entries may have `game_id` and `game_name` (default to the
  pack's `id`/`name`); manifests may have `description`. Both optional, so no schema bump.
- The game folder is shown with how it was found ([auto], [saved], [manual]) and can be changed.
- Uninstall now asks "Remove this mod?" first (Yes, remove / Keep it).
- "Needs repair" status with a Repair button when the install record is damaged. Repair
  renames the bad record to `<id>.json.damaged` (never deletes it) so the mod can be reinstalled.
- Tests for the HTTP client (local test server) and for setting aside a damaged record.

### Changed
- Installing is now two passes: files are verified from disk, then prepared next to their
  destinations ("extract"; originals are backed up here), then moved into place ("copy").
  The game is untouched until the copy step, and cancelling works until then.
- Cancelling a download shows a neutral grey message instead of a red error.

## [0.1.0] - 2026-11-11

First milestone: a working client that installs and uninstalls mods from a static server.

### Added
- Cargo workspace with `core` (package `banada-core`) and `client` crates.
- Manifest format (`schema_version` 1): `games.json`, per-game manifests, content-addressed blobs.
  `Sha256` and `RelPath` are validated while parsing; unknown newer schema versions give an
  "update the app" error.
- Path safety: lexical rules plus rejection of symlinks/junctions along the real path.
- Steam detection (registry, `libraryfolders.vdf`, `appmanifest_<appid>.acf`) with a small VDF parser.
- Install: verified downloads into a temp folder, backups of overwritten files, atomic placement,
  crash-safe receipts, upgrades that keep original backups, rollback on failure.
- Uninstall: only touches files that still match what was installed; keeps originals when it
  leaves a changed file behind.
- eframe client: game list with status, install/update/uninstall, progress bar with cancel,
  folder picker with re-prompt, plain-English errors, worker thread with channels.
- Release profile tuned for a small portable exe (static CRT, LTO, `opt-level = "z"`).
- Example server content in `example-server/` for local testing.

[Unreleased]: https://example.invalid/compare/v0.2.0...HEAD
[0.2.0]: https://example.invalid/compare/v0.1.0...v0.2.0
[0.1.0]: https://example.invalid/releases/tag/v0.1.0
