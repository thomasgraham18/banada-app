# Progress

Last updated: 2026-12-18. Version **0.3.0** (phases 1-6, including 4 Minecraft; tagged `v0.3.0`).
Read `agent.md` first for conventions and rules.

## Roadmap (agreed direction, 2026-12-17)
From `BANADA_VISION.md`. Full write-up with architecture and trade-offs:
https://claude.ai/artifact/DwBrrd2ucrkpTrz1sPbSv6
0. Baseline: commit the schema 3 work, reconcile agent instructions (done 2026-12-17),
   GitHub repository, manual end-to-end test of today's client.
1. Hub shell: split `client/src/app.rs`; static `Feature` trait + registry; background task
   service; notifications; settings; Home and Activity; today's screens become the Mods
   feature unchanged; new theme in a shared `banada-ui` crate (also used by admin-gui).
2. Installer and app updates: log file + one `AppDirs` for installed vs portable; Inno Setup
   per-user installer; portable zip; ed25519-signed `latest.json` served from the owner's
   site under `/app/` (the repo stays private; GitHub Releases later, same files, one URL
   to change); update banner + explicit Update.
3. Catalog and Downloads: `catalog.json` replaces `games.json` (no compatibility period
   needed: one friend installed once); `experience` field (`mods` | `files` | `minecraft`);
   Downloads feature; resumable downloads via `Range`.
4. Minecraft (**postponed, 2026-12-17**: a later standalone effort after phases 5 and 6, so
   everything else gets finished and polished first). Designs must stay Minecraft-ready
   without building it: the catalog's `minecraft` experience, a `seed` file action, the
   journaled installer's safety rules, and a feature-module slot. Plan when it starts:
   use the friend's Prism if found, else offer the official installer; the pack is
   the owner's Prism instance export zip, unpacked by the admin tool and published file by
   file into an `INSTANCE` location; installs/updates go through the existing journaled
   installer into a Banada-owned instance folder; `seed` file action for `options.txt` etc.;
   launch with `prismlauncher -l <instance> -s <server>`.
5. Content updates everywhere (badges, explicit Update). 6. Polish, diagnostics, security.
   Owner's notes for Minecraft (2026-12-17; no build work now): the pack ships and manages
   everything in the owner's Prism export zip, including `options.txt`, keybinds and video settings
   (not seed-only). Never shipped or touched: worlds (`saves/`), Distant Horizons data,
   screenshots, logs, crash reports. Open point to decide with the owner when Minecraft
   starts: today's installer keeps a managed file the player edited on update, so a friend
   who changed a shipped setting keeps theirs.
Order now: 6 (next), then 4 (Minecraft). Phases 0-3 and 5 are done.

**Status (2026-12-17):** Phase 0 done: repo pushed to GitHub
(private then; public as `banada-app` since 2026-12-20), GUI smoke test passed (three small UI bugs found). **Phase 1 done on branch
`phase-1-hub`** (pushed, no PR yet): `banada-ui` crate + new `reference/DESIGN.md`; hub shell
(nav, Home, Activity, Settings); static `Feature` registry; task, notification and settings
services; Mods moved into `client/src/features/mods/` and restyled with no behaviour change;
the three smoke-test bugs fixed (uninstall removes folders it left empty; game header said
"Not found" after an install; "Keep it" hid the installed-version line). Inter was not
bundled (downloading needs the owner's OK); the UI sans is Segoe UI from Windows, with
egui's font as fallback. Next: owner reviews/merges `phase-1-hub`, then Phase 2.

**Phase 2 (2026-12-17), on branch `claude/project-thread-coo6b0`** (built on `phase-1-hub`,
pushed, no PR): Inter bundled as the UI font; the exe is `banada.exe`; `AppDirs`
(installed vs portable via `portable.txt`) and a size-capped log file with "Open log folder";
the signed app-update feed (`core/src/update.rs`), `banada-admin keygen` / `release`, `/app/`
URLs on the built-in server; the update check/banner/Update in the client; the Inno Setup
installer and `scripts/release.ps1`. The owner's release key was generated at
`%USERPROFILE%\.banada\release-key` (back it up; never commit it). See the end-to-end and
review notes below. End-to-end test passed on this PC (installed 0.2.0-test.1 with the
installer, published 0.2.0-test.2 locally, Update relaunched it as test.2 with settings and
receipts intact; a tampered `latest.json` was refused with a plain message; the portable copy
saved the verified zip to Downloads). Merged into `main` 2026-12-17.

**Phase 3 (2026-12-17), merged into `main`:** `catalog.json` replaces `games.json` (one entry
per pack with `experience` `mods` | `files`; the server keeps a `games.json` stub with schema
999 so old copies say "update the app"); `pack.json` `experience`, checked by
`check_experience` (a files pack keeps all its files in one `downloads` location); resumable blob downloads (`core/src/fetch.rs`, `Range` on the
server and in `Server::open_from`); the Downloads feature (whole pack or picked files/folders,
save folder in settings, never overwrites, Cancel, parallel downloads, history with "Show in
folder"); admin-gui moved onto `banada-ui` with a kind dropdown in the builder; example
files pack `example-mock/downloads/example-toolkit`. Checked by hand on this PC with a
portable test copy and a scratch admin config/workspace (screenshots were in
`target/phase3-screens/`).

**Phase 5 (2026-12-18), branch `phase-5-content-updates`:** background content checks
(`client/src/services/content.rs`; startup, every 15 min, "Check now"; quiet when offline);
`ContentUpdate` + `Feature::catalog_changed` / `updates` / `start_update`; Home "Updates"
section with a count badge, one notification per pack version (`announced_updates`);
Mods shows what an update changes (files added/changed/removed, bytes to download) and
updates reuse unchanged installed files; Downloads records the pack id in history and
offers "Download new version" as a new copy. Opus review: two real bugs (a failed manifest
fetch during a quiet re-load replaced good rows; reusing a big file couldn't be cancelled)
and three small ones, all fixed with tests. Checked by hand with a portable test copy and a
scratch admin config on port 8790: publish v1, install/download, publish v2, one notice
each, update both, server off (screenshots in `target/phase5-screens/`, not committed).

## Phase 4: Minecraft via Prism (2026-12-18, merged into main)
Plan: project file `banada/minecraft-plan.md`. Done:
- Core: `minecraft.rs` (manifest `minecraft` block, never-shipped rules, `check_manifest`,
  `RUNS_COMMANDS`), `LocationKind::PrismInstance` (folder `Banada-<id>` below Prism's instances
  folder, link-checked), `detect/prism.rs`, `prism_setup.rs` (official installer, SHA-256 digest).
- Admin: `import-prism` / GUI Minecraft page: preview, import into `mock/minecraft/<id>/INSTANCE/`,
  this PC's Java/play-time keys and every command key dropped from `instance.cfg`; re-import bumps.
- Client: Minecraft page: find/locate/get Prism, install/update/remove `Banada-<id>` as tasks
  (refused while Prism runs or the game holds the pack's files), Launch `-l <folder> [-s <server>]`,
  updates on Home. `example-mock/Example Pack (Prism export).zip` for testing.
- Update rule (owner, 2026-12-18): mods and other files always take the pack's version; for
  settings the player changed (`options*.txt`, `servers.dat`, `config/`, `defaultconfigs/`,
  `journeymap/config/`) the update asks, file by file, whether to keep theirs. A replaced one is
  backed up and restored on Remove.
- Opus review: commands in `instance.cfg` would have run on friends' PCs; files held open by a
  running game; a moved instances folder orphaned worlds; Remove left a husk; Launch during an
  install; Home's Update could do nothing. All fixed with tests. Left as known limits: a failed
  apply step undoes the whole install rather than returning to the old version (also Mods;
  the in-use check makes it rare); mods disabled in Prism (`.jar.disabled`) come back on update;
  the Prism installer wait can't be cancelled. Owner decided: also never ship backups, map/waypoint
  data (JourneyMap, Xaero), `usercache.json`, `usernamecache.json`, `command_history.txt`.
- Scratch setup ready in `target/mc-e2e/` (test key, workspace, site, portable Prism copy,
  portable client built for port 8790). On-screen check still to do.

## Phase 6, part 1: admin tool cleanup (branch `phase-6-admin-cleanup`, unmerged)
The admin GUI now looks and reads like the app: a left nav with Mods, Downloads and Publish.
Downloads is a flat list (no games, no install settings); download packs live in
`mock/downloads/` and are moved there automatically, one rename each, with clashes skipped,
inherited settings pinned into pack.json first, and no new versions published (publish ignores
`game_id` for files packs; the catalog is sorted by id). Mods: a game is just a name; packs show
version, files, size and a status badge; install places and their settings sit under "Advanced
options". Publish shows what will change and publishes all of it with one button; the tunnel
light says online / nothing published yet / can't be reached. Opus review: the move is safe;
five smaller issues fixed with tests. Clicked through on screen; merged into main.

## Phase 6, part 2: polish, diagnostics, security (branch `phase-6-polish`, unmerged)
- Admin: tunnel light rechecked right after a publish; "Publish all" skips packs with no files
  (warning; naming one still publishes it); install-place settings restyled.
- Signed content: `core/src/signed.rs`; `Server::verified` checks `<url>.sig` before parsing;
  the client builds every server through `services::server()` with `client/content_pubkey.txt`;
  `banada_admin::sign_site` (GUI after publish/unpublish, CLI `publish` and `sign`). Content key
  at `%USERPROFILE%\.banada\content-key`, made 2026-12-18; back it up.
- Receipts list `created_dirs`; uninstall and upgrades remove only those, once empty.
- Settings "Copy diagnostics" (`services/diagnostics.rs`, paths outside Banada's folders
  redacted); admin log in `<config>\logs\admin.log`.
- "Close anyway" (cancels tasks, closes when idle); "Checking existing files" when reusing.
- Phase 5 review notes 6-10 weren't written down anywhere, so they weren't picked up.
- Opus review: signing could have signed files changed on the server by someone without the key
  (now only files the admin just wrote are signed; others must already verify), an old signed
  manifest could be replayed (manifest version must equal the catalog's), and three small ones.
  All fixed with tests.
- On-screen check (scratch config, port 8790, screenshots in `target/phase6-screens/`): unsigned
  site refused with the plain message; found and fixed the built-in server not serving `.sig`
  files, and Home saying "Offline" for a refused list (now "Not signed"); signed site loads;
  Copy diagnostics; install-place panel. "Close anyway" not clicked on screen (every scratch pack
  installs into a real folder).
Next: merge, publish once with the new admin (adds signatures), then release 0.3.0.
Owner decisions so far: old formats need no compatibility; mod jars are hosted on the site
(inside the export); replace the terminal design; releases only to the owner's own GitHub
repository; bundle Inter; keep the repo private and host app updates on the site for now
(GitHub Releases later); Minecraft postponed to the end. Open: access control, final name.

## Latest: free locations (unreleased, 2026-12-04)
Fixed roots and pack-level targets were replaced by free, named *locations* (schema 3). See the
`[Unreleased]` entry in `CHANGELOG.md` and the design rules in `agent.md`. Core, admin library,
CLI and client are done and tested; the admin GUI builder was reworked for locations (a list of
locations with kind + settings instead of the install-targets window). Nothing here has been
run by a human through the GUIs yet. The sections below that mention roots, targets,
`RootMap` or `check_targets` describe the earlier design.

## Where we are
Milestone 1 from `PROMPT.MD` is implemented and tested, but **has not yet been run by a human
through the GUI end to end**. Everything below builds, `cargo clippy --workspace
--all-targets` is clean, and `cargo test --workspace` passes (23 tests, 1 ignored smoke test).
The release exe is ~7.7 MB.

### Done
| Area | Where | Notes |
|---|---|---|
| Workspace, release profile, static CRT | `Cargo.toml`, `.cargo/config.toml` | `opt-level="z"`, LTO, strip, `+crt-static` |
| Manifest types + parsing | `core/src/manifest.rs` | `schema_version` gate, `Sha256`/`RelPath` newtypes, `FileAction` (only `Replace`), `game_id` separate from `id` |
| Errors | `core/src/error.rs` | One enum; `user_message()` plain English; separate `PermissionDenied`, `FileInUse` |
| Path safety | `core/src/paths.rs` | `RootMap::resolve`, rejects symlinks/junctions via reparse tag |
| Steam detection | `core/src/detect/` | registry, `libraryfolders.vdf`, appmanifest; own VDF parser; `validate_game_dir` |
| Install / receipts / uninstall | `core/src/install.rs`, `receipt.rs`, `uninstall.rs` | see design rules in `agent.md` |
| HTTP | `core/src/net.rs` | `Server` fetches games, manifests, streams blobs |
| Client | `client/src/features/mods/` (was `app.rs`, `worker.rs`) | list + status, install/update/uninstall, progress+cancel, folder picker, worker thread |
| Example server | `example-server/` | `catalog.json` (+ `games.json` stub), example manifests and blobs with real hashes |

### Reviews already done (don't repeat; the fixes are already in the code)
1. Fable design review of the core types (before approval) led to: schema versioning, newtypes,
   journaled receipts, `InstallContext`, `FileAction`, `game_id`.
2. Opus review of path-safety/install/backup/uninstall led to fixes for: upgrade losing
   originals, uninstall deleting originals for kept files, upgrades overwriting user edits,
   game-folder-moved handling, backup verification, TOCTOU re-resolve, reparse-tag check.
3. Opus review of the UI/worker threading led to fixes for: prompt buttons enabled while busy,
   first load not counted as busy, stale row after failed install, close-while-installing,
   Cancel feedback, dead-worker detection.
4. Opus review of the Phase 1 task service, Mods task adapter, settings and empty-folder
   cleanup (2026-12-17) led to fixes for: stale cancel flag between installs, Cancel from
   Activity being overwritten by progress, lenient settings fields, unique `.damaged` names
   and never saving over an unreadable settings file, fsync before rename, cleanup never
   removing any location's base and refusing a path with a link above it. Left as is: folders
   that were already empty before install are removed if our files were the only thing in
   them (no "created folders" list in receipts yet); close stays refused while a task runs;
   the folder pickers still block the UI thread (modal, idle-only).
5. Opus security review of the Phase 2 updater, signing, server allowlist and installer
   (2026-12-17): no signature bypass found. Fixed: stable copies ignore pre-release versions
   and test builds use a separate test key; an unfinished update is reported on next launch
   (marker file + installer log); a bare exe is a "loose" copy, not "installed"; the installer
   is re-hashed and held open right before it runs; update downloads cleaned once at startup;
   a rejected feed is retried once; portable zip saved atomically; release refuses oversized
   notes and non-newer versions. Accepted: a server operator could keep serving an older
   signed feed (no expiry; downgrades are still refused).

## Where to pick up
1. **Manual smoke test of the GUI** (the owner or you, if a display is available):
   follow the "Run the GUI against the local example server" steps in `agent.md`. Create an
   empty `ExampleGame.exe` in a scratch folder, install, check files in the game folder and
   in `Documents\My Games\Example Game\`, uninstall, try a wrong folder, try cancel.
   Also confirm the release exe opens with **no console window**.
2. Fix whatever the smoke test turns up. Add a CHANGELOG entry and bump PATCH (`0.1.1`).
3. ~~UI mockup~~ **Done (unreleased):** client now follows `reference/UI visual reference.png`
   (see `client/src/app.rs`). Colours were sampled from the PNG. Owner still to review it.
   Install page also done (unreleased): see `draw_install_page` in `client/src/app.rs`.
   `requires` between packs is not modelled (write it in `description`); `mods` = file count.
4. Decide with the owner on the **optional polish items** below.

## What's left
### Small polish
Done (in `[Unreleased]`, not yet released or GUI-tested): Uninstall confirmation, "Needs repair"
status + Repair button (sets a damaged receipt aside as `.json.damaged`), neutral cancel message,
`net.rs` tests (local `TcpListener` server). Still open:
- Clean up leftover `<target>.banada-part` staging files after a hard kill (a startup sweep of
  files listed in an InProgress receipt would do it).
- Tests for the worker/UI event flow.
- A README for the owner's friends (hosting is in `HOSTING.md`).

### Admin tool: CLI + GUI done (unreleased)
`admin-gui/` is the visual editor (main screen + builder), built against the mockups in
`reference/`. Known gaps: drag-and-drop of files from Explorer is wired (egui dropped files) but
only tested via the file dialog; `requires` is stored/shown but not enforced; the tunnel
indicator only checks that the public catalog.json answers.
Install targets are per pack (`pack.json` `targets`, edited in the builder's `[ install targets ]`
window; validation in `banada_admin::check_targets`). `game.json` `detection`/`store`/
`install_folder` are legacy: only used as the game-install target of packs without targets.
`detect` (steam libraries / common paths) is no longer shown or used. Manifests are schema 2,
`games.json` stays schema 1 (`GAMES_SCHEMA_VERSION`). The first publish after this change bumps
every pack's patch version (the manifest now has `targets` instead of `detection`).

Earlier plan (kept for context):
`admin/` has `publish`, `check`, `prune` (8 tests incl. a publish-then-install round trip).
Owner wants a **visual editor** next: recreate folders and drop files into them, then the app
packages and publishes. Plan: it edits the mock directory on disk (no separate project format)
and calls the `banada_admin` library. Note packs are per-file blobs, not zips (dedupes and gives
incremental updates); revisit only if download count becomes a problem.

Original spec for reference:
Scans a "mock directory" (a folder laid out as it should appear under each root) and generates
`manifests/<id>.json` and `blobs/<xx>/<sha256>`, and updates `games.json`. Needs: root-token
mapping from folder names, hashing (reuse `banada_core::install::hash_file`), writing
manifests that round-trip through `Manifest::parse`, bumping `version`. Reuse the types in
`core`; do not duplicate them. Add it to the workspace `members`.

### Pack-level targets (unreleased, core + client done)
Manifest `targets` (schema 2) are used by install/uninstall/client: `RootMap::for_targets`,
receipts store targets, verify files for non-game targets, no game prompt for packs without GAME
files, Steam `steamapps\common\<folder>` fallback (`detect::detect_target`). Not GUI-tested yet.
Steam Workshop target (unreleased): resolver `steam_workshop` / root `STEAM_WORKSHOP` (mock folder
`STEAMWORKSHOP`) -> `<library>\steamapps\workshop\content\<app id>\<folder>`. Core, client summary,
admin library and admin GUI done and tested with fake Steam libraries; the admin GUI was checked
on screen. Not yet tried against a real Workshop install.

### Built-in site server (unreleased)
`admin/src/server.rs` (tiny_http): the admin GUI serves `<workspace>\site` on
`127.0.0.1:<serve_port>` (default 8787, `auto_serve` on) and shows state in the status bar;
`banada-admin serve` is the headless version. Strict URL allowlist, no link following, Range,
own Cache-Control. 12 socket-level tests in `admin/tests/server.rs`; checked on screen and with
curl. Not yet run behind the real Cloudflare Tunnel. Known gaps: tiny_http has no request
header size limit or read/write timeouts (Cloudflare's own limits protect the tunnel path; a
stalled client keeps one response thread until it disconnects); no port setting in the GUI
(edit `serve_port` in config.json).

### Out of scope so far (the design is open to them)
- **GOG and Epic detection**: add branches in `core/src/detect/mod.rs::detect_target` (they
  return `None` today, so the player picks the folder); targets already carry `app_id`.
- **Elevated relaunch for Program Files**: `Error::PermissionDenied` is already distinct.
  Note receipts live in per-user `%LOCALAPPDATA%`, which an elevated process under a different
  account would not see; solve that before elevating. `InstallContext` was shaped so the same
  code can run in a helper process.
- **Client self-update via `version.json`**: schema-version gate already tells old clients to
  update; the app version is `CARGO_PKG_VERSION`.
- **Signed manifests (ed25519)**: `Server::fetch_manifest` returns the manifest plus the hash
  of the exact bytes received, so a detached signature over the raw bytes can be verified
  before `Manifest::parse`. Receipts store `manifest_sha256`. Never re-serialize a manifest.
- **Merging into shared files (plugins.txt)**: add variants to `FileAction` (unknown actions
  already hard-fail old clients). `ReceiptFile` has no action field yet and undo assumes
  whole-file replace; both need extending together.

## Known limitations (accepted for now)
- Cancel is only checked between reads. A stalled connection can ignore it until the
  request times out (blobs: 30 minutes total per request; this is also a ceiling on very
  slow connections for one big file). Fixing it properly means an idle/read timeout, which
  the blocking reqwest client lacks (would need async or a watchdog thread).
- A crash between replacing an upgraded file and saving its receipt entry makes uninstall
  keep that file ("changed since install"): safe, but manual cleanup.
- If the player moves the game folder and the old one no longer exists, non-game files
  (Documents etc.) from the old install are no longer tracked (if it still exists, the old
  install is fully undone first).
- No cross-process lock: two installer windows at once is unsupported. No `fsync` of receipts.
- `manifest_url` values in `catalog.json` are not restricted to the mod server's host. Fine while
  you control the server; revisit with signed manifests.
- Window title/app name is the placeholder "Mod Installer"; data folder is `BanadaMods`.
  Pick final names before real friends install it (renaming the data folder orphans installs).

## Open questions for the owner
- Final app name (affects window title, exe name, `APP_NAME` data folder).
- Whether to ship the first real game manifest next (which game? appid and `validation_exe`).
- UI mockup, if any.
