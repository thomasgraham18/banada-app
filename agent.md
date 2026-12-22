# agent.md: read this first

The one orientation file. Read it instead of exploring the repo. `progress.md` has the status
and what's left, `CHANGELOG.md` the history. Instructions live here only: `CLAUDE.md` just
points here. (The vision doc and the first brief stayed private, in the owner's archive.)

## 1. Vision
Banada is a Windows desktop hub that lets the owner's non-technical friends get things in one
click. Each kind of thing is an *experience*, which the app shows as a *feature*:
- **Mods:** install mod packs into games, safely and reversibly.
- **Downloads:** plain files saved to a folder.
- **Minecraft:** a modpack installed into Prism Launcher, with Play from Home.
- **WinUtil:** Chris Titus Tech's Windows Utility (apps, tweaks, fixes) with Banada's own page.

The owner (Thomas) publishes packs with the admin tool on his home PC. The site is served
statically through a Cloudflare Tunnel. Banada keeps itself up to date from a signed feed and
offers content updates (it never applies them by itself).

## 2. Architecture map
Rust workspace, eframe/egui 0.37, blocking reqwest + rustls, no async. One version for all
crates (`[workspace.package]` in the root `Cargo.toml`), except the standalone server app
`banada-panel`, which has its own (`banada-panel/Cargo.toml`).

**`core/` (`banada_core`, no UI)**
- `manifest.rs`: `Manifest`, schema 3, `SUPPORTED_SCHEMA_VERSION`; `Location`, `LocationKind`; `RelPath`; `Sha256`.
- `quiz.rs`: the four questions before the hatch: `Answers` (`buddy(id)`, `aura(id)`, `traits()`, `how_we_met()`). The answers only tilt the weights, the id makes the roll. `aura.rs`: `Aura` (motion, colours, shape, charm and small numbers; `Aura::of(id)` for who skips). Every buddy has one and none is rarer: keep it so (the owner's wish).
- `catalog.rs`: `catalog.json` (`Catalog`, `CatalogEntry`, `Experience` = mods | files | minecraft); `CATALOG_SCHEMA_VERSION`. Optional: entry `notes` (what's new in that version), catalog `message` (shown on Home), `owner` ("Thomas") and `buddies` (hand-picked buddies).
- A new buddy's things open as it grows (`client/src/shell/buddy/unlocks.rs`: `Opened`; `BuddySave::gradual`, which goes with the account). A buddy from before keeps everything. Anything that links to a game or shop asks `Opened::of`.
- `buddy.rs`: the buddies: `Buddy::of(install id)` (species, glow, accent, temper; pinned by tests, changing it swaps everybody's buddy, so it only picks among the first eight, `Species::FIRST`; a new hatch rolls among all twelve, `of_among` or the quiz, and is saved), `growth(days, extra)` in points (10 a day, plus at most `EXTRA_A_DAY` for what the player does), `Stage` by points (0/200/900/2500), `Feat` (the achievements; four bring a hat), `Picks` (the owner's hand-picks, by `pick_key`, a hash, because an install id works like a password). `Card` / `CardPost` / `Friend`: the lineup (`POST /buddies`), unsigned, so only ever shown; `Card::honest` cuts it down to what is possible by now.
- `blackjack.rs`: Igloo 21's rules, over a `Bank` (a table and the purse beside it): the app's igloo for solo, `hands::Seat` for the hands of the day. A shoe is a seed and how many cards are gone, so a table saved goes on as it was (`igloo.json` holds solo's: keep its shape).
- `hands.rs`: the hands of the day (`POST /hands`): the same ten hands for every friend each day, play chips only, one try. The site deals; the app sends an `Ask` (day, step, one `Play`) and draws the `Answer`. **Never in an answer:** a seed, a card not yet drawn, the Walrus's hidden card before the round is over, or others' scores before one's own run is finished.
- `pc_card.rs`: what a friend may show of their PC and packs, **both opt-in and off by default** (`Settings::share_pc_card`, `share_pack_activity`), sent only on the card post: `PcCard` (processor, graphics, memory GB, SSD/hard disk; `score()` 0-1000 worked out by whoever shows it, graphics 40 %, processor 30 %, memory 20 %, storage 10 %; `tier()`) and `PackNews` (a pack's name on screen and version, shown 7 days). **Never shared:** the drives and their sizes, temperatures, errors, antivirus, Windows, its updates. A name the score can't read counts a little under the middle: add new hardware there.
- `doorbell.rs`: the doorbell, shared: `GET /wait?had=<Stamp>` is held by the site up to `HOLD_SECS` (75, under Cloudflare's 100 s) and answered as soon as the pack list, the app feed or the friend's waiting gifts or visits change (`Ring`). It only says *that* something changed; the app then fetches the usual (signed) way.
- `paths.rs`: `Places` resolves locations to folders; checks for links; `recheck` before each write.
- `detect/`: Steam detection (`steam.rs`, `vdf.rs`); which installed Steam or Epic game is running (`running.rs`, for Discord); finding Prism Launcher (`prism.rs`: the player's pick, registry, default folder, PATH; data folder; `InstanceDir`).
- `minecraft.rs`: Minecraft packs: `MinecraftInfo` (manifest `minecraft` block), `read_pack_file` (mmc-pack.json), `never_shipped`, `check_manifest`, `is_server_address`, `instance_folder_name` = `Banada-<id>`. `with_memory` carries the player's memory lines in `instance.cfg` over an update and suggests an amount when they have none.
- `prism_setup.rs`: Prism's official Windows installer from the GitHub API, checked against the release's SHA-256 digest.
- `winutil.rs`: Chris Titus's WinUtil: one release from its GitHub, the one checked for this Banada (`checked()`: version, size and SHA-256 of its `winutil.ps1`, saved in `<data>\winutil` and hashed again on every read; a saved copy of another release is not used) and the `Lists` embedded in it. `is_on` reads a preference's state without changing it.
- `install.rs`: journaled install; downloads (`DOWNLOAD_WORKERS` files at once) and verifies into a temp folder first; `reuse_installed` copies unchanged files on update.
- `receipt.rs`: install record, a journal (`InProgress` before the first change).
- `uninstall.rs`: undo; removes folders left empty.
- `net.rs`: `Server` (catalog, manifests, ranged blobs, `post_json`). `saving_to(dir)` keeps every verified catalog/manifest with its `.sig`; `or_saved()` answers lists from those (re-verified) when the site is off (no connection, timeout, 5xx), never on a 404 or a bad signature.
- `fetch.rs`: resumable `.part` download, then a size + SHA-256 check.
- `update.rs`: the signed app feed (verify, compare versions, verified download).
- `appdirs.rs`: `AppDirs`, `Mode` = Installed | Portable | Loose.
- `upload.rs`: "Send files", shared by both sides: the requests' shapes and limits, `clean_file_name`, `is_refused_kind` (shortcuts, `desktop.ini` and the like), and `Sender`. A file goes in 8 MB pieces (Cloudflare refuses bodies over 100 MB): `POST /upload/start` answers how much is there already, `/upload/<id>/<offset>` adds a piece, `/upload/<id>/done` checks the SHA-256, `/upload/<id>/cancel` drops it. Repeating any of them is harmless, which is how a cut-off sending resumes.
- `remote_help.rs`: "Request help" (remote control through RustDesk), shared by both sides: the pinned RustDesk portable exe (`VERSION`, `URL`, `SIZE`, `SHA256`; `ensure` downloads it and checks the hash before every use, and puts its AGPL licence and a source link beside it), `RELAY` (the one place to switch from RustDesk's free public servers to an own one), `HelpPost` (the `POST /help` body: ask, alive, end), `HelpSession` / `HelpHistory` (a finished session, with no place for the password, and the `POST /help/history` answer; `parse_history` cleans it) and the timings. RustDesk is always an unmodified, separate program: never link it or copy its code (AGPL).
- `pc.rs`: `PcInfo` (facts are optional: older apps don't send them all, and what isn't known isn't judged; what a friend's PC looks like; sent with failures, reports and help requests, `cleaned` by the server) and `check` (the findings and advice on Check my PC and in the Inbox).
- `verify.rs`: an installed pack's files against its receipt (`Drift`: missing, changed), for Repair.
- `account.rs`: "Sign in with Discord", shared: `APPLICATION` and `REDIRECT` (`http://127.0.0.1:53134/callback`, registered at Discord port and all), PKCE and `state`, reading the browser's callback, `Me` (the player as the site knows them), `Keep` (what of a buddy goes with the account; `merge`: numbers only go up, the newest name and hat win), `public_key` (a hash of the Discord id for the lineup), `fetch_avatar` (only from Discord's picture server).
- `identity.rs`: `ClientId`: the random install id and version the app sends as `X-Banada-Id` / `X-Banada-Version` to Banada's own site only (never GitHub). The id is always sent (it is what access control approves); Settings' switch (`skip_usage_id`) only adds `X-Banada-No-Usage: 1`, and the server then logs nothing but refusals. The id is never shown: Settings' "This PC's code" is `public_code` (12 hex digits from a hash), which Admin resolves against the PCs the site has seen. A 403 from the site is `Error::NotApproved`.
- `error.rs`: `Error`; `user_message()` gives plain English.

**`ui/` (`banada_ui`):** the "Line Igloo" look, in five themes (`Theme`): `Igloo` (default), `Dark` (Admin, always), `Hearth`, `Aurora` and the light `Daylight`; `switch_theme` changes it live. Every screen asks `look()` / `accent()` / `pal::*`, never a colour constant; drawings are written in Igloo's colours and `sprite::themed` inks them for Daylight. `tokens.rs` (Line Igloo colours `GROUND`/`CYAN`/`CORAL`/`MINT`/`AMBER`/`VIOLET`, older names kept as aliases, space, `NAV_WIDTH`, `TITLE_BAR_HEIGHT`), `fonts.rs` (DM Sans, DM Mono, Yellowtail script, embedded), `widgets.rs` (outline card, coral primary / cyan secondary buttons, tags, `segmented`, progress lines, `nav_entry`, `logo`, `page_header_with`, `page_scroll`, `split_row`, `on_air_sign`), `paint.rs` (neon lines and glow text, the `igloo` drawing, line `Icon`s, `text_elided`), `buddy_art.rs` + `buddy.rs` (the buddies, hats, ice, props and Snow Run scenery, the approved boards' SVG word for word; also the Sleepy Bear igloo on Home, `paint_igloo(.., awake)`, the aurora and the friends' little igloos), `aura.rs` (auras, drawn as lines each frame), `quiz_art.rs` + `notch.rs` (the questions' drawings, the notched slider), `igloo_art.rs` + `item.rs` (the games' drawings and what the Snow Market sells; of the sets of dome lights, `Item::is_dome_light`, only one is out), `brick_art.rs` (Brick by Brick's icons, village and snow globes), `sprite.rs` (draws SVG with resvg into cached textures; animate with `Pose`, never by changing the SVG per frame), `wheel.rs` (`Wheel`, the endless picker wheel), `window.rs` (the frameless window's title bar and resize edges), `zoom.rs` (Ctrl +/-/0 for all three apps: the kept `Zoom`, never leaving less than `ROOM` to lay out in; below `NARROW` the sidebars shrink. Use it, not egui's own keyboard zoom), `format.rs` (`plural`, `human_size`). Spec: `reference/DESIGN.md`.

**`client/` (the `banada` exe)**
- `client/src/games/`: the rules of the buddy's games, without a window. `save.rs`: `Igloo` keeps `data\igloo.json`, sealed with `banada_core::seal` (an HMAC with this install's id: it only shows careless edits, it is no security). `economy.rs`: every source of shells and treats with its cap, all by Banada's own day counter (`BuddySave::days`), never the clock; five treats a week = one bonus day. `market.rs`: prices and the weekly stall (every fourth thing of a tab rests), and the monthly things: `Item::arrives` (in `ui/src/item.rs`; new items go at the end of the enum), nothing exists for the player before its month (`released`; the owner's gift may give anything), this month's has its own card and never rests, and three things at most stand on the ground (`ground_places`; Home draws them in `shell/buddy/corner.rs`). Item words travel as strings (`Purse`, `Gift`), and an app that doesn't know one leaves it out. `bricks.rs` (tests in `bricks/tests.rs`): Brick by Brick, the idle game: crew, tools, the village, away hauls, the Thaw and its memories; whole numbers, saturating, and no clock of its own. Bricks only become shells through `economy` (a day's first +15, today's order +25, landmarks once ever, the first Thaw +200; a sardine from the fishing hut, 3 a week). There is no brick leaderboard, and shells never buy bricks. A live buddy visit, once Banada has them, is counted in `visiting_now`. `blackjack.rs`: the igloo's side of `core`'s blackjack (its shells and treats); the seeded shoe and the hand are saved before a card is shown, so quitting takes nothing back. `pulse/`: `nights.rs`/`level.rs` (six Nights as text, with their tunes), `world.rs` (fixed ticks, no floats from the clock; a run is its key presses and can be replayed), `synth.rs` (the music and sounds). Shells never go on a leaderboard or to other friends, and nothing may ever sell them. `gift.rs`: the owner's gifts from Banada Admin's Buddies page (also the testing editor's `Gift::edit`, `admin-gui/src/buddy_editor.rs`: the buddy half is `BuddySave::edit`; what it or the one reroll changed is `Made`, which beats every other source of the buddy; `Keep::reroll` holds the offered animal until chosen) (`apply`, once per `Gift::id`, never below nothing; a note only for what was given) and `purse`, what the owner sees of the igloo (sent with the card as `CardPost::purse`, kept by the site, never in the lineup).
- `shell/`:
  - `mod.rs`: nav (`nav_full`, or `nav_folded` with `sidebar_folded` in the settings), routing, close-while-busy guard; runs content checks and announces updates.
  - `buddy/`: the player's buddy: `mod.rs` (`Mood` from `Facts`, the Home scene, sidebar footer, menu and hats), `growth.rs` (ages are named per animal: `Stage::name(species)`; `label` is only the word in saved memories; points for `services::deeds::Deed`s, once a day each; achievements), `page.rs` (its own page; stages after the next are hidden by `ui/src/sealed.rs`, keep them unreadable), `quiz.rs` (the four questions, before the hatch and once for a buddy from before them), `met.rs` ("How we met", and the page it comes out on), `hatch.rs` (the first meeting, shown instead of every page until it has a name), `lines.rs` (what it says when something is going on, by temper), `talk.rs` (small talk: when it speaks up and how it picks; `Scene` is what it can be about), `smalltalk.rs` (its lines, by topic and condition; read the rules at its top before adding any), `jokes.rs` (running jokes, a step every few days; never remove a step), `unhinged.rs` (the owner's rare rude/crude lines, blurted instead of a remark: `CHANCE`, `PER_DAY`, off with `Settings::skip_unhinged`; the owner edits it himself, keep its how-to at the top), `jam.rs` (dancing while music plays: when, how, and when it says something about the song), `names.rs` (the names it can have and the picker; the first meeting's suggestions in `core/src/buddy.rs` must be among them). Saved in `settings.json` under `buddy`; what it remembers of the player is `services/memories.rs` (`buddy.memories`, never sent anywhere: not in `BuddySave::keep` either). `snow_run.rs`: the mini-game (`World` is the game without a window). `buddy/tricks.rs`: the tricks a full treat jar teaches, as movement. Up to date it is awake and potters (`buddy/potter.rs`: a habit every 11 s, 7 on its first day, as movement and painter lines; between them nothing repaints). `BuddyUi::asleep` is the one place that decides on sleep: late at night (not on its first day, not for night owls), or no input in the window for 10 minutes (Sleepy 4, first day 20; the tray counts from when it went). Only Home's scene and the page's big buddy potter. A visitor over keeps it awake, and to the habits that stay where it stands (`potter::with_room`). Moments between stages (`Moment` in `core/src/buddy.rs`, by growth points; `growth::next_moment` tells one a day, `BuddySave::moments_told`) bring habits 6 to 9, small talk (`When::Points`), keepsakes (`igloo_art::paint_moment`) and marks on the growing-up line. `games/`: the pages of the buddy's games and things (`Games` owns the shells and all four; `Desk` is what a page gets): `pantry.rs`, `market.rs`, `cards.rs` (Igloo 21: lays cards one by one, only once the hand is on disk; `Felt` is the table as solo and the hands of the day both draw it), `daily.rs` (the hands of the day: intro, table, board and yesterday; it pays the day's shells through `economy::hands` and draws only what the site has said), `pulse.rs` (Polar Pulse: time from the music, one key change per tick) and `pulse_view.rs` (its picture), `bricks.rs` (Brick by Brick, and its crew's clock: it ticks while the window is shown, every second on its page and every ten elsewhere; closed or in the tray is "away", paid on return). `lineup.rs`: the friends' lineup on Home and the rows of Snow Run's Igloo board, from `services/friends.rs`; a friend's fresh pack news is a line under them, and a click on a buddy opens their card (news, PC and score, if shared; "You" shows exactly what friends get; a friend's card also has the button that sends the player's buddy over).
  - `sign_in.rs`: the door (first run: sign in or "Not now"), Home's card or nudge, and the account in Settings. Without a buddy to show (`buddy::has_buddy`) there is no sidebar footer, lineup, Snow Run or buddy on Discord.
  - `wrapped/`: Banada Wrapped (2026, "The First Winter"): `mod.rs` (`edition(date)`: when it shows; `cards`: what has something to say; `Wrapped`: the open page, the year files read now and then, the shelf), `view.rs` (the full-window cards and the postcard page), `postcard.rs` (one fixed-size SVG; `Data` is all that can be on it, with no place for shells; names are tidied, fitted and escaped; the same pixels for preview, Copy and Save). Numbers come only from `services/year.rs`; nothing is sent. Text in `ui/src/sprite.rs` uses only the embedded fonts.
  - `optins_page.rs`: the sharing choices, instead of every page while `services::optins::unseen` has any (after the door and the first meeting), nothing ticked.
  - `home.rs`: the buddy's scene, owner's message, Play (or the first-run guide), cards, Updates. `activity.rs` (work, notifications, "Help from <owner>"), `check_page.rs` (Check my PC), `settings_page.rs` (incl. "Send to <owner>", also shown on Check my PC; "What friends can see" holds every sharing switch).
  - `help_bar.rs`: Request help's sidebar button, the top bar with Stop, and the small always-on-top bar while the owner is connected. Debug builds: `BANADA_HELP_PREVIEW=download|preparing|waiting|connected|failed|finished` shows a state without a session.
  - The shell never matches on feature ids.
- `features/mod.rs`:
  - `Feature` trait: `card`, `ui`, `catalog_changed`, `updates`, `start_update`, `playables`/`play` (Home's Play rows), `guide` (first-run steps).
  - `Cx` (the services handed to features), `ContentUpdate`, `is_newer`, `merge_fresh`, registry `all()`.
- `features/mods/`:
  - `mod.rs`: state and task adapter, `busy`.
  - `worker.rs`: the one worker thread, commands and events (`Refresh { quiet }`, `changes()`).
  - `view.rs`, `install_page.rs`, `theme.rs`.
- `features/send/`: the Send files page and its task; `outbox.rs` keeps the list (waiting and sent) in `<data>\sent.json`, with each file's upload id so it resumes after a restart.
- `features/downloads/`:
  - `mod.rs`: page and state.
  - `tree.rs`: picks.
  - `job.rs`: one download; claims names, never overwrites.
  - `history.rs`: `downloads.json`, last 50, `pack_id`/version.
- `features/minecraft/`:
  - `mod.rs`: page and state; install/update/repair/remove of `Banada-<id>` as tasks; get Prism. Repair leaves changed settings alone (`minecraft::is_normal_change`, `leaving`) unless the player resets them, and names mods that aren't the pack's.
  - `servers.rs`: asks the packs' servers for their status every minute (`mccp_core::mcping`).
  - `playing.rs`: is a pack being played: a Java whose command line names `<instance>/natives` (looked for every 10 s, only while Discord shows it).
  - `prism.rs`: is Prism running, launch (`-l <folder> [-s <server>]`), run its installer.
- `features/winutil/`:
  - `mod.rs`, `view.rs`, `icons.rs`: the page and what is picked. Choosing changes nothing.
  - `plan.rs`: every change becomes a `Plan`, shown for a last look; only its button starts it. A restore point is ticked by default for changes to Windows, and if it fails nothing else runs.
  - `run.rs` + `runner.ps1`: does the steps, elevated (Windows asks). The elevated command carries the hashes of the runner and the request, and the request WinUtil's, so a swapped file is refused. The runner takes only functions and lists out of `winutil.ps1` (never its start-up code or window) and calls what WinUtil's own buttons call; a release that lost one of those functions is refused before anything runs. Progress is one JSON object per line; the last 10 runs, with WinUtil's log, stay in `<data>\winutil\runs`.
  - Moving to a newer WinUtil: (1) compare the new release's `winutil.ps1` with the project's source at that tag; (2) read what changed since the last checked release; (3) change `CHECKED_VERSION`, `CHECKED_SIZE` and `CHECKED_SHA256` in `core/src/winutil.rs` (`cargo test -p banada-core winutil -- --ignored` reads the real one); (4) run the real-changes workflow (next line).
  - Never run its changes on the owner's PC to test. `cargo test -p client the_runner -- --ignored` changes nothing; real changes run on GitHub's throwaway machines (`.github/workflows/winutil.yml`: push a branch named `winutil-real-test...`). `BANADA_WINUTIL_PART=tweaks|features|builtin|updates|review` picks what a debug build shows first.
- `services/` (`pc.rs` gathers the `PcInfo`, `health.rs` its slower half from Windows: updates, event log, WMI, temperatures; each part on its own thread with one time limit. The processor's temperature needs an administrator driver, so it is left out):
  - `tasks.rs`: id, progress, cancel, exactly one `Ended`.
  - `notify.rs`, `settings.rs` (`settings.json`, lenient, atomic). Whatever comes up by itself (pop-ups, the buddy speaking up, a visitor) asks `Settings::may_disturb` first: the one check for Do Not Disturb.
  - `background.rs`: the tray icon and menu, Windows pop-ups (`pop_up`, silent with Do Not Disturb; `APP_ID` = the installer shortcut's AppUserModelID), one Banada at a time (a named event; a second start shows the first), start with Windows (`HKCU\...\Run`, `--tray` starts hidden). Closing the window hides it unless `quit_on_close`; the shell's `logic` does all background work, so it runs while hidden; `quitting` lets an update, the tray's Quit or "Close anyway" really close.
  - `dirs.rs`: the only way to the data folder. `log.rs`.
  - `updates.rs`: app updates, `feed_url()`.
  - `sound.rs`: `Player` (waveOut, says how far the music is) and `play_once`; no sound output is fine.
  - `year.rs`: the count of each year for Banada Wrapped, `data\years\<who>\<year>.json` (`<who>` = `buddy_of`, or `local` until the first sign-in takes it over). **On this PC only:** never send it or put it in diagnostics, reports, `Keep`, the card or the log. Hooks queue an `Event` (`SettingsStore::note`, `Igloo::take_notes`) and `App::record_year` drains them into the `Recorder`; add a new stat that way. Opened days are a set of dates; an event goes to the year of its own date; a newer `schema` is never written over. `first_winter` in `2026.json` is the lifetime totals copied during 2026 (or once in January 2027); they only go up, and stay as they are once a later year has a file (a clock set back). The Wrapped pages read `Year::load`, `years` and `founding_friend`.
  - `hands.rs`: `Hands`: the app's side of the hands of the day (`POST /hands`), one request at a time on its own thread; `read_answer` turns the status into what the page says. The crown is `friends.rs`'s (`crowned`, in memory only) and `ui/src/buddy.rs` draws it (`Dressed::crown`; the ignored test `crown_sheet` with `BANADA_CROWN_SHEET=<file>` draws it on every animal). `fake` is a made-up site for previews and tests.
  - `deeds.rs`: `Deed`: what helps the buddy grow. A task that is one says so with `Tasks::counts_as`.
  - `media.rs`: what plays on this PC, from Windows' own list (`Media_Control`), read every 2 s by its own thread, only while the window is open and `skip_buddy_dance` or `skip_player` is off. It also carries the music player's presses (`shell/player.rs`, a strip at the bottom, not on the games' pages) to that player. The list has no volume: the knob turns the player's line in Windows' mixer (Core Audio), found by the program names that go with its app id (`plays_for`). Never save, log or send any of it. Preview: `BANADA_BUDDY_PREVIEW="music"`, `music-paused`, `music-bare`.
  - `friends.rs`: `Friends`: sends the buddy's card once a minute while Banada runs (also in the tray) and keeps the lineup; no card goes out when usage is off. With the card goes what the PC is busy with (`Doing`, from `shell::doing`: a task says so with `Tasks::shows_as`) or `appear_offline`, never both; a change of either goes out at once. Only if opted in (`friends::share`, off by default) the card goes with `pc` (`services::pc::card`: gathered once, without the slow health half) and `news` (`Settings::pack_news`, the newest finished install or update, noted by the shell from `Tasks::announces`; kept back while appearing offline); switching either off also goes out at once.
  - `content.rs`: `ContentChecks` (startup, every 15 min, or every 3 hours while the doorbell works; Check now; `check_soon` when it rang; keeps the catalog's message and owner).
  - `doorbell.rs`: `Doorbell`, one thread from start to quit (also in the tray) that always has a `/wait` out; `rings()` for the shell's `listen`: pack list → `content.check_soon`, app → `updates.check_soon`, gifts and visits → `friends.ask_now`. A gift, or a new Banada, found while hidden is a Windows pop-up. Off or old sites: it backs off and the timers do the work.
  - `help/`: a "Request help" session. `mod.rs`: the worker (check the site, get RustDesk, start it, post `/help`, watch until either side ends it) and `State`. `rustdesk.rs`: runs RustDesk from outside: edits its settings files (`%APPDATA%\RustDesk\config`; the friend's own values are saved in `<data>\remote-help\` and put back at the end, or when Banada next starts after a crash), runs `--server` in a job object that dies with Banada, and reads its log to know when the owner is connected. The password is new for each session and never logged. `history.rs`: the player's own past sessions for Activity's "Help from <owner>" list (asked for only while that page is open, at most every 5 minutes and after a session; 404 from an older site shows nothing).
  - `account.rs`: "Sign in with Discord" on this PC: the browser, the one-time listener on 127.0.0.1, and the session token in `signin.dat` (DPAPI; never in `settings.json` or the log). Posts for what friends share use `social_server()` and give the status to `heard`: only a 401 signs out, and only the session it was about. `Settings` keeps who it is (`account`), whose the buddy is (`buddy_of`), `sign_in_needed` and `door_later`. `sign_in_ready` is the last answer to `GET /auth/discord` (asked every 5 minutes; default no): until the site has a client secret nothing of signing in shows (`shell/sign_in.rs::offered`, `door`) and buddies go by install id.
  - `discord.rs`: Rich Presence: tells the Discord app on this PC (its named pipe) what the profile shows. `APPLICATION` is the owner's Discord application "Banada" (public id); `PICTURE` is fetched by Discord from this public repo. What to show: `shell::discord_activity` (the pack being played, from `Feature::playing`; else, opted in with `discord_show_game`, a Steam or Epic game from `games_running`; else "In the app", which isn't said from the tray). `App::buddy_for_discord` adds the buddy in the corner: its picture comes from `assets/buddies/` (made by the ignored test `write_buddy_pictures` in `ui/src/buddy.rs`; run it again after changing how buddies look, and push before releasing). Off with `hide_from_discord`.
  - `optins.rs`: the registry of sharing choices (`ALL`). Every new sharing is an opt-in there, off by default; a new entry shows the choices screen again.
  - `games_running.rs`: the game running on this PC, looked for every 15 s by its own thread, only while the opt-in is on and Discord shows Banada. Its name goes to Discord only: never to the site, reports or the log. The Mods page keeps its own watch (`watch_packs`) for the games its installed packs are in (`Feature::played`); that only counts towards the buddy's growth.
  - `processes.rs`: is a program running; `list` reads command lines and start times, `paths` the programs' full paths. `pc.rs`: reads this PC's `PcInfo` from Windows.
  - `report.rs`: outcome lines after install/update/remove/download (`POST /event`, only with the usage id on) and "Send to <owner>" (`POST /report`).
  - `mod.rs`: `server()` (live; saves verified lists in `<data>\saved\`) and `server_for_lists()` (falls back to the saved lists when offline). Installs always use `server()`.

**`admin/` (`banada_admin` lib + `banada-admin` CLI)**
- `scan.rs`: reads `mock/`; `PackConfig`/`GameConfig`; legacy `targets` are upgraded on read; `Problem` (error or warning).
- `publish.rs`: `plan`, `publish_with`, `unpublish`, `prune`, `check`; versions are bumped automatically.
- `workspace.rs`: editor operations on `mock/` (games, packs, locations, `add_paths`, `read_tree`).
- `server.rs`: the built-in HTTP server with a strict allowlist and ranges. The dispatcher never waits for a client; one address (IPv6: /64) gets `DEFAULT_PER_ADDRESS` of the `DEFAULT_THREADS`; sockets time out after 30 s without progress. That last part, and one request per connection, are our patch to tiny_http in `vendor/tiny_http` (changes marked `Banada:`).
- `server.rs` also holds the doorbells (`answer_wait`, at most `MAX_WAITING` at once, each looking every 0.5 s at `catalog.json`'s and `app/latest.json`'s change time and `Lineup::waiting_gifts` / `waiting_visits`); stopping lets them go at once.
- `bin_server.rs`: `banada-server`, the same server as a windowless background program (log file, one-step rotation, refuses a folder without `catalog.json`). `scripts/install-server.ps1` installs it as scheduled task `BanadaServer` in `%LOCALAPPDATA%\BanadaServer`; `release.ps1` restarts it. Per-request hook = `on_request` in `main`.
- `inbox.rs`: checks and stores the app's `POST /event` (outcome lines in `usage\outcomes-YYYY-MM.jsonl`, same shape as usage lines) and `POST /report` (`usage\reports\`). Both need a valid install id; with access control on, `/event` needs an approved one (a report may ask to be let in). Size caps, field checks, 10 MB per monthly file.
- `accounts.rs`: who signed in with Discord: `usage\accounts.json` (by Discord id: names, picture, `approved`, `approved_by`, `denied`, `checked`, `blocked`, `member`, their PCs' install ids, `buddy_seed`; sessions by the token's SHA-256, one per PC, 90 days from last use). `authorize` decides who may use what friends share (`/buddies`, `/help`, `/upload/*`): a session on its own PC and an approved account, or **for now (the grace)** an approved install id without a token that no account has (once a PC belongs to one, the id alone only clears what that PC shares, `server::clear_shares`), until `required` in `<workspace>\discord-signin.json` (`SignInSettings`, with the client secret; never served) is on and the client secret is saved (`must_sign_in`). TODO in the code: the release after sign-in makes that the default. Signing in links the PC and its buddy; the owner's name for it goes along once the account is approved, an approval never does. Who has the role the owner chose (`SignInSettings::role`, a `ChosenRole`; matched by id) is approved by `ApprovedBy::Role`, checked about daily by `server::recheck` (and a few seconds apart after another role is chosen, `checked_role`), and it ends when they lose the role or leave the server; only a definite answer counts (`Heard`: an older bot or a deleted role is "can't tell"). `ApprovedBy::Membership` is only left on accounts approved for being a member, under the earlier rule. `Account::may_play`: approved by role or by the owner (`minecraft` is kept for the Minecraft link). A PC's buddy moves into its account once that is approved. `approve` is the owner's (`Owner`, stays), `unapprove` sets `denied` and takes their PCs out of `approved.json`. A PC with another account's live session refuses a new sign-in (409). An approved account's PCs are put in `approved.json` too (packs still go by install id). Everything that writes `accounts.json`, `approved.json`, `blocked.json` or `labels.json` takes `accounts::lock` first (never twice). A name the holder chose (no owner's name) that looks like another account's, PC's or the owner's (`plain`, `same_names`) reaches other friends as "Name (@username)" (`People::name`), and Admin marks it.
- `discord_login.rs`: the site server's questions to Discord: code + secret + PKCE verifier for the profile (Discord's token is dropped), and `check_secret` for the Health page. Tests give `ServerOptions::discord_api` a stand-in.
- `buddies.rs`: the friends' lineup (`POST /buddies`): takes an app's buddy card, answers with those of all approved friends (first names, a hash instead of the id, who is here now and busy with what: `State::sees`, per PC, only remembered; one PC that appears offline hides the friend; for visits it also counts after they leave, `State::stays_home`); kept in `usage\buddies.json`, by Discord id, or by install id for a PC nobody signed in on. An account's answer also has `me`, with its `Keep` merged from all its PCs; `move_in` moves a PC's buddy into the account (the older of two stays). It also keeps each igloo's `Purse` and the gift ids the app `got`; each friend's opt-in PC card and pack news as their last post had them (one without takes them away; off by default in the apps, four PC facts and a pack's name and version, nothing else; news of someone appearing offline isn't passed on); the owner's gifts (`send_gift`, `cancel_gift`, `rows`) are in `usage\buddy-gifts.json`, written only by Banada Admin and handed out with the answer (`gifts`) until the app says it got them. A new one, a stage reached and achievements go to the Discord bot once each (`news`, `discord::welcome`), tried again for a week if the bot was off.
- Buddy wipe (the owner's, Buddies page; never run it on real data yourself): `buddies::wipe` writes `usage\buddy-wipe.json` (`core` `Wipe`) and copies `buddies.json` aside. The lineup answer carries `wipe`; an app posts the number it has been through (`CardPost::wipe`, `Settings::buddy_wipe`) and until it matches, the site takes nothing of its buddy. The app keeps a copy in `data\before-wipe-<n>\`, then `shell::buddy::wipe` and `Games::wipe` (`everything`: the igloo too). The hatch roll's seed gets `#<n>`. Wrapped's year files are never touched.
- `visits.rs`: buddy visits (`POST /visit`, and the self-started wander inside `Lineup::post`): the site picks the surprise and enforces every limit; `usage\buddy-visits.json`, written under the `Lineup` lock. Also what comes back to the sender (`visit::Back`: the buddy is home once the host's app has it, unless that host appears offline; one wave per visit) and treats (sardine or salmon, `TREATS_A_WEEK` per sender in any seven days, only to apps that post `CardPost::replies`; the sender's app pays the shells on `"treat": true`). Shared types in `core/src/visit.rs`; the app's side is `games/visits.rs` and `shell/buddy/visit.rs`.
- `hands.rs`: the hands of the day's book, `usage\hands-of-the-day.json`, written under the `Lineup` lock (`Lineup::hands`, which also decides who is a friend): each day's shoes, each run's moves (played again from the shoes whenever looked at), and the crown (the best of the last closed day with two finishers, at most 7 days; `crown: true` in the lineup). Days are the site PC's local days and never go backwards; a run begun before midnight has an hour after it. Only today, the day before and the crown are kept.
- `mc_friends.rs`: who belongs on the owner's Minecraft whitelist (`Account::may_play` and a linked name), written as `banada-friends.json` into the server folder by the site server (every 3 s) and Banada Admin; switch and folder in `<workspace>\minecraft-friends.json`. Applied by `mccp_core::mcfriends` in whichever app runs the server (never removes a hand-made entry; tested on a real server by `mccp-core/tests/friends_server.rs`, ignored). `mojang.rs`: name to UUID, once. `POST /account/minecraft` (session token only, rate limited).
- `help.rs`: "Request help" requests, one small file per friend in `usage\help\` (`POST /help`; approved ids only, even with access control off). The one-time password is in that file only until the owner presses Connect (`take`) or the request ends or expires (130 s without a "still here"). Every way of finishing adds the session to `help_history`.
- `help_history.rs`: past sessions in `usage\help-history.json` (install id -> `HelpSession`s plus the Discord account then, 200 per install; a damaged file is left alone; writes hold `help`'s lock), with the owner's notes (`set_note`). `POST /help/history` (`of_friend`) gives a friend only their own, newest 50: the asking PC's, and with a session all their account's PCs'.
- `desk.rs`: the Inbox's list, made from `inbox`'s outcomes and reports: one item per friend and pack, sorted by itself when a later try worked; what the owner marked done is in `usage\inbox-done.json`.
- `access.rs`: access control. `usage\approved.json` (`on`, `ids`); no file = off (everyone gets packs), a damaged file = on with nobody approved. With it on, the server answers 403 for `catalog.json`, manifests, their `.sig`s and blobs unless `X-Banada-Id` is approved; `app/` and `games.json` stay open. `Cached` re-reads the file when it changes. The admin's Usage page turns it on/off and approves ids.
- `uploads.rs`: the receiving side of "Send files". Approved ids only, even with access control off. Records are in `usage\uploads\<id>.json`, the files in `<workspace>\uploads\<friend>\` (another folder: `<workspace>\uploads.json`), unfinished ones in `unfinished\` there for 3 days. Limits are in `Limits`. Files get the from-the-internet mark and are never opened, run or served.
- `block.rs`: who the owner blocked by hand on the Usage page (never automatic): install ids and addresses (`CF-Connecting-IP`; IPv6 as its /64) in `usage\blocked.json`. The server checks it first in `answer`, so a blocked one gets 403 for every URL and post, with access control on or off and even if approved. `Cached` re-reads the file when it changes, keeps the last good list if it can't be read, and refuses everyone if it never could.
- `discord.rs`: the link to the owner's Discord bot (`github.com/thomasgraham18/banada-bot`, `/api/banada/*` with the bot's link token), settings in `<workspace>\discord.json` (never served; read by the GUI and the site server). Publishes post their new versions (`announce_publish`, via `server_page::publish_line`); the site server DMs the owner after a stored help request, report or failed outcome (`alert_after_post`, never the help password); the GUI's `discord_card.rs` (Health) edits it and sends the Minecraft server's status about once a minute.
- `site_settings.rs`: `mock/site.json` (owner's message, first name and hand-picked buddies), written into `catalog.json` on publish.
- `health.rs`: facts for the admin Health page (key present and matching the app's public key, released version, repo finder).
- `usage.rs`: the friends' usage log (with the visitor's IP/country from Cloudflare's headers, `server::Origin`; per-install `places` and `visits`). The site server logs each useful request to `<workspace>\usage\usage-YYYY-MM.jsonl` (beside `site\`, never served); `labels.json` there maps an install id to a friend's name; a refused pack list is logged as `Kind::Refused` (so waiting PCs show up); each monthly file stops at 50 MB; `clear` (the Usage page's "Clear log", with a confirm step) moves the log files into `usage\cleared-<date>-<time>\` and keeps names, approvals and reports; `summarize`, `report`; `UsageLog::wrap` wraps any `OnRequest`, so every server (admin GUI, CLI `serve`) logs the same way. CLI: `banada-admin usage --site <site>`.
- `release.rs`: `keygen`, `release` (signed `latest.json`; `--app banada-panel` for the standalone server app's feed).
- `mcsync.rs`: the server's mods against a Minecraft pack's (Pack sync).
- `prism_sync.rs`: Sync from Prism, the three-way link Prism instance → pack (friends) + server mods. `Link` in `<workspace>/prism-links/<pack>.json`: instance, server folder, each mod's `Dest`, what the server got last (`synced`), `keep` (ships despite `.packignore`). Mods match by id, compare by SHA-256; "what friends have" is the published manifest. `look` (read-only) → `stage` (copies checked against the look) → `swap_server_mods` (`Swapped::undo`) → `server_done` → `commit_pack` → publish. A mod is only removed from the server if it got there from Prism. No configs go Prism → server. `push_config` and `pack_details::fill_prism` are the only things that write to his instance (backups in `<workspace>/prism-backups/`).
- `pack_details.rs`: a pack's version and author, the same in `pack.json` (`next_version`, used once when higher than the published one; `author`) and Prism's `instance.cfg` (`ExportVersion`, `ExportAuthor`; Prism saves them even when its export window is cancelled). `Link::version`/`author` hold what Prism said when both agreed, so an edit on either side is recognised. `fill_prism` writes only while Prism is closed. `Export...` keys never ship.
- The Minecraft server modules (`mcserver`, `mcprocess`, `modrinth`, `mcbackup`, `mcplayers`, `mcstats`, `motd`, `modconfig`) live in `mccp-core` and are re-exported here under the same names.
- `minecraft.rs`: `preview_export`, `import_export` (Prism export zip → `mock/minecraft/<id>/INSTANCE/`, never-shipped files left out, this PC's Java/play-time keys dropped from `instance.cfg`, staged then swapped in).
- CLI commands: publish, check, prune, serve, keygen, release, pubkey, import-prism.

**`admin-gui/`**: egui editor over the library.
- `app.rs`: state, shell, status bar.
- `worker.rs`: jobs and events, tunnel check.
- `buddies_page.rs`: Buddies: every friend's buddy and igloo (from `buddies::rows`), and "Give or take" (shells, treats, Snow Market things; a gift not yet arrived can be taken back).
- `inbox_page.rs`: the Inbox: help requests (`help::cards`), then the files friends sent (`files_card.rs`), then `desk`'s items, then "Past help" (`help_history`, with a note box per session), read every 15 s for the dot in the nav.
- `help.rs`: the "<friend> wants help" bar on every page but the Inbox (looks every 3 s, also while minimized; flashes the taskbar). Connect opens the installed RustDesk, or a downloaded one, on the friend's PC. The owner must be logged in to RustDesk (the public servers ask for it), and only a plain id sends the login: never `id@public`.
- Left nav like the client: `mods_page.rs` (games → mod packs), `downloads_page.rs` (flat list of
  download packs, in `mock/downloads/`), `minecraft_page.rs` (link to Prism, import a Prism export, edit name,
  description and server), `server_page.rs` (no page of its own: cards drawn at the top of Health:
  what's still waiting with "Publish all changes", message to friends ("Save and send"), server
  and tunnel; also `publish_one` / `publish_list`, used by pages that publish as they save), `usage_page.rs` (friends, outcomes; addresses folded away),
  `health_page.rs` (keys and backup date, background server version, tunnel, site check,
  friends' app versions, a Release button that runs `scripts\release.ps1` in its own window). `builder.rs`: one pack's files; mod-pack locations under "Advanced options".
- Opening a workspace runs `workspace::move_download_packs` (files packs from game folders into
  `mock/downloads/`; ids and published versions unchanged).
- `mcserver_page.rs`: Server (`Screen::McServer`): the shared panel from `mccp-panel` with the admin's settings (`config.mc`, flattened, so still `mc_*` keys), log (admin.log) and Banada's own extra tab, Pack sync (`mcserver_page/sync.rs`, `config.mc_sync_pack`).
- `prism_page.rs`: Sync from Prism on the Minecraft page. A sync is a state machine moved along by `tick` each frame (staging, stopping, swapping, starting, publishing; on failure giving up, undoing). `McServerUi::hold` keeps the panel from starting, restarting or changing mods meanwhile.
- Publishing happens where things are edited: Sync from Prism, the builder's Publish, Minecraft's "Import and publish" and "Save and publish", a game rename. There is no Publish page.
- `config.rs`: `%APPDATA%\banada-admin\config.json`. `theme.rs`.
- `self_update.rs`: the admin's update notice: site `app\latest.json` newer than the tool + an admin build of that version beside it / in `target\release` / `target\admin-gui\<v>\` (checked with `--version`) → "Restart to update". An installed copy (no repository above its exe) instead looks for `target\admin-gui\<v>\banada-admin-<v>-setup.exe` in the repository its `repo.txt` names, and runs it silently. The admin window is frameless like the client (`kit::window::title_bar`, `resize_edges` last).

**Minecraft server, shared with the standalone app**
- `mccp-core/` (`mccp_core`, no UI, nothing of Banada): `mcserver.rs` (the server folder: `detect` loader, versions, launch, EULA, `server.properties`; `list_mods` from `fabric.mod.json`, `mods.toml`, `neoforge.mods.toml`, else the file name; `set_mod_enabled` renames `x.jar` <-> `x.jar.disabled` inside `mods/` only, never replaces), `mcprocess.rs` (Java, the process and its console; `is_noise` keeps harmless flooding out of it), `modrinth.rs` (updates and search; each app names itself with `set_user_agent`), `mcbackup.rs`, `mcplayers.rs`, `mcstats.rs`, `motd.rs` (`§` codes), `mcping.rs` (a server's status as Minecraft's own list asks for it, SRV records included), `modconfig/` (the mods' config files in `config/`, `defaultconfigs/`, `<world>/serverconfig/`: `mod.rs` finds them, matches them to mods, saves with a backup in `banada-config-backups/`, restores, knows defaults; `parse.rs` scans each format into `Setting`s that remember their value's place in the text, so `set_checked` replaces only that), `time.rs` (UTC stamps, and `local_words` for what a person reads; Banada uses it too), `error.rs`.
- `mccp-panel/` (`mccp_panel`): the Server panel (tabs Overview, Console, Mods, Mod settings (`modsettings.rs`, drawn in `modsettings/view.rs`, clicked through without a window in `modsettings/tests.rs`), Players, Settings, Backups) as `McServerUi` with `tick`/`draw`/`shut_down`. The app keeps its `Settings` and saves them when `take_settings_changed()`; `log::set_logger` routes its log lines; an `ExtraTab` adds one app-specific tab, and may give Mod settings a "Push to client pack" (`push_target`, `push_config`; the admin's is `mcsync::push_config`). `theme.rs` maps the admin's names onto `banada-ui`.
- `banada-panel/` (the `banada-panel` exe, "Banada Panel"): the panel alone in a frameless window, for anyone running their own server. No Banada site, keys, accounts or packs. Settings `%APPDATA%\banada-panel\config.json` (portable: `data\` next to the exe with `portable.txt`; debug builds: `BANADA_PANEL_CONFIG_DIR`), log `logs\banada-panel.log`. Updates (`updates.rs`): `banada_core::update` with `UpdateFeed::for_app("banada-panel", …)`, files `banada-panel-<v>-setup.exe` / `-portable.zip`, key `%USERPROFILE%\.banada\banada-panel-release-key` (public key `banada-panel/release_pubkey.txt`), feed URL built in from `BANADA_PANEL_UPDATE_URL` (none: no update checks). `installer/banada-panel.iss` (its own `AppId`, never to change), `scripts/release-panel.ps1 -Feed -Notes -UpdateUrl`. Icon `assets/icon/banada-panel.ico` / `banada-panel-256.rgba`.

**Other**
- **Names and icons:** the apps call themselves "Banada", "Banada Admin" and "Banada Panel" (window title, taskbar, and the exe's details from each `build.rs`). The exe files stay `banada.exe`, `banada-admin-gui.exe` and `banada-panel.exe`. Logos (his media pack, `assets/brand/`): Sleepy Bear is Banada (exe, window, installer and its wizard pictures, README, Discord presence; also the bot's avatar, which he uploads himself); Neon Script B is the tray (until there is a buddy, whose head shows), title bar, sign-in page's tab, Banada Admin and Banada Panel. `python scripts/icons.py` (needs Pillow) rewrites `assets/icon/` from them.
- `installer/banada.iss`: Inno Setup, per user. Its `AppId` must never change.
- `installer/banada-admin.iss`: Banada Admin's own installer (owner only, never on the site): per user into `%LOCALAPPDATA%\Programs\Banada Admin`, Start menu + desktop shortcut, `repo.txt` beside the exe names the repository (`health::repo_for_exe`). Its own `AppId`, never to change. `release.ps1` builds it into `target\admin-gui\<v>\` and runs it silently unless the installed copy is open; an open installed copy's "Restart to update" runs it with `/LAUNCH=1`.
- `scripts/release.ps1`: builds a release.
- `scripts/release-now.ps1`: the owner's desktop shortcut "Release Banada" (`-MakeShortcut` makes it). Shows what origin/main would ship, asks once, then does all of "Releasing x.y.z" below and rebuilds Banada Bot if its main moved, then has the bot post the release in Discord (`scripts/announce-app.ps1`: address and token from `<workspace>\discord.json`, the bot's `announce` route with `kind: "app"`; a failure only warns; `-Preview` and `-Unattended` never post). It needs this checkout clean and on main. `-Preview` only prints. After rebuilding the bot by hand, tag its image `banadabot:git-<7-digit commit>`, so it knows.
- `example-mock/` → `example-server/`: test data for publishing and serving.

## 3. Formats, URLs, data
- **Site layout** (`<workspace>\site`):
  - `catalog.json`: one entry per pack with `experience`, and `issued` (when it was published; only goes up). Apps refuse a list from the site older than the one they saved, or than the build's `client/content_floor.txt`.
  - `manifests/<id>.json`: schema 3.
  - `catalog.json.sig`, `manifests/<id>.json.sig`: ed25519 over the exact bytes, 128 hex (`core/src/signed.rs`). Written by `sign_site` after every publish/unpublish.
  - `blobs/<2 hex>/<sha256>`.
  - `games.json`: a stub with schema 999, so old clients say "update".
  - `app/`: `latest.json`, `latest.json.sig`, `banada-<v>-setup.exe`, `banada-<v>-portable.zip`.
- **Mock layout** (`<workspace>\mock`): `<game>/game.json`, `<game>/<pack>/pack.json`, plus files in top-level folders.
  - Each top-level folder of a pack is a *location*; its kind comes from `pack.json` `locations`, or from the folder name (`default_kind`).
  - A files pack keeps everything in one downloads location.
  - A Minecraft pack (`mock/minecraft/<id>/`) keeps everything in one `INSTANCE` location of kind `prism_instance`, folder `Banada-<id>`; the manifest's `minecraft` block holds the Minecraft and loader versions and the optional server. Never shipped (`minecraft::never_shipped`): `saves/`, `backups/`, `screenshots/`, `logs/`, `crash-reports/`, Distant Horizons data, map/waypoint data (`journeymap/data/`, `xaero/`, `XaeroWaypoints/`, `XaeroWorldMap/`), `usercache.json`, `usernamecache.json`, `command_history.txt`. Always shipped: options (keybinds, video), mod configs, resource packs, shader packs. On update the player picks which changed settings (`minecraft::is_setting`: `options*.txt`, `servers.dat`, `config/`, `defaultconfigs/`, `journeymap/config/`) to keep (`changed_settings`, `keeping`); everything else always takes the pack's version.
  - Pack ids are unique across games: an id names the player's install record.
- **Client data:**
  - Installed: `%LOCALAPPDATA%\BanadaMods` (`receipts/`, `settings.json`, `downloads.json`, `logs\banada.log`). This name must never change.
  - Portable: `<exe>\data`, when `portable.txt` sits next to the exe.
  - Installed program: `%LOCALAPPDATA%\Programs\Banada`.
- **Admin data:**
  - Settings: `%APPDATA%\banada-admin\config.json` (`workspace`, `base_url`, `serve_port` 8787, `auto_serve`).
  - The owner's real workspace is `Documents\banada-workspace` in his user folder (also in the admin config). Never write to it, or to its `site`, in tests.

## 4. Hosting and releases
- **Hosting:** `https://banadaapp.thomasg.ca` → Cloudflare Tunnel → `127.0.0.1:8787` (the standalone `banada-server`, or the admin GUI's server, over `site/`). See `HOSTING.md`.
- **Signing keys:**
  - The release key is `%USERPROFILE%\.banada\release-key`. Never commit it, copy it, print it or send it.
  - Only the public key is committed: `client/release_pubkey.txt`.
  - The test key is `.banada\test-release-key`. It is used with `-ServerUrl` builds; the script refuses the real key for those.
  - The content key is `%USERPROFILE%\.banada\content-key` (or `BANADA_CONTENT_KEY`): it signs `catalog.json` and manifests. Same rules as the release key; its public key is `client/content_pubkey.txt`. Test builds trust `BANADA_TEST_CONTENT_PUBKEY` instead.
  - All keys are backed up off this PC (owner, 2026-12-20). Keep a backup of any new key. Losing the release key: installed apps can't be updated. Losing the content key: apps from 0.3.0 refuse every new pack list until an app update ships a new public key.
  - Rollout order for signing: publish once with the new admin (adds `.sig` files; 0.2.0 apps ignore them), then release 0.3.0.
  - `sign_site` signs only files the admin just wrote; any other file must already verify, else it stops ("changed outside the admin tool"). `banada-admin sign --trust-site-as-it-is` overrides, after checking.
  - The built-in server serves only allowlisted names; a new site file type needs a route in `admin/src/server.rs`.
  - Its only writes: `POST /event`, `POST /report` and `POST /help` (and the friends' `/buddies`, `/visit` and `/hands`), only with `ServerOptions::with_inbox` (all real servers use it), into the usage folder (never served), size-capped and at most 300 an hour (20 per address, from `CF-Connecting-IP`); `/help` has its own limits, since an open session says "still here" every 15 s. Ending a session (or `dismiss` / expiry in the admin tool) also writes `help-history.json`. `POST /help/history` writes nothing: a friend's own past sessions (`accounts::authorize`, own limits). `/help`, `/help/history`, `/buddies`, `/visit`, `/hands` and `/upload/*` want a friend (`accounts::authorize`, even with access control off): 401 = sign in, 403 = not let in. `POST /buddies` (own limits, once a minute per open Banada) answers with the lineup. `POST /auth/discord` (own limits; 501 = no client secret yet, 502 = Discord doesn't answer) answers with a session token, `POST /auth/signout` ends one, `GET /auth/discord` says `{"signin": bool}`: is the client secret saved (open to everyone). Tokens, codes and the secret are in no log.
  - "Send files" also writes: `POST /upload/...` (see `uploads.rs`), at most 8 at once and 3 per friend. An older server refuses it, so the server is updated with the release that brings it. Never let the site serve the uploads folder.
  - The server must be at least as new as the apps: one from 0.12.1 or before may refuse the bigger `/help` and `/event` bodies (they carry `PcInfo`). `release.ps1` updates it.
  - **Newer RustDesk:** change `VERSION`, `URL`, `SIZE` and `SHA256` in `core/src/remote_help.rs` (hash from its GitHub release), then do a whole session between two PCs: the settings names and log lines `client/src/services/help/rustdesk.rs` relies on may have changed.
  - Cloudflare also has a rate-limiting rule (set up 2026-12-20): `/catalog.json`, `/manifests/*`, `/report*`, `/event`, 60 requests per 10 s per IP, block 10 s. Blobs are left out on purpose (a Minecraft pack is ~2,700 files).
- **Releasing x.y.z:**
  1. Move the CHANGELOG `[Unreleased]` entries under `[x.y.z] - date`.
  2. Set the root `Cargo.toml` version, write the site's `catalog.json` `issued` (if it has one) into `client/content_floor.txt`, run tests and clippy.
  3. Commit `Release x.y.z`, make an annotated tag `vx.y.z`, push.
  4. Run `.\scripts\release.ps1 -Site <site> -Notes notes.txt`. It builds into `target\release-artifacts\<v>\` and runs `banada-admin release`, which writes the signed feed into `<site>\app\`. Then it rebuilds the admin GUI (owner only, never published: `target\release\banada-admin-gui.exe`, copy in `target\admin-gui\<v>\`), renaming a running copy aside first, and builds Banada Admin's installer there, which it runs silently unless the installed copy is open.
  5. To publish already-built files: `banada-admin release --site … --version … --notes … --installer … --portable … --key … --public-key-file client\release_pubkey.txt`.
- **Feed rules:**
  - The feed's `schema_version` never changes in place; a new format goes in a new file.
  - `release` refuses a version that isn't newer, and never changes a released file.
- **GitHub later:** upload the same 4 files to a release and build with `BANADA_UPDATE_URL=.../releases/latest/download`.
- **GitHub build:** `.github/workflows/build.yml` builds `banada.exe`, the installer and the portable zip on every push (not for `.md`-only ones) and keeps them on the run's page. It publishes nothing and holds none of the keys; `release.ps1` still makes the releases. Its SignPath signing steps are off until the project is accepted: they need the repository variables and secret named at the top of the file, and artifact configurations `exe` and `installer` in SignPath. To release signed files, download them from the tag's run and use `banada-admin release` (step 5 above).
- **Version numbers** (owner, 2026-12-22): the number says how big a release is; not strict semver. Examples from 0.30.1:
  - **Small** (fixes and tweaks): the last number goes up by one for each separate fix, whether anyone would notice it or not (six of them: 0.30.7).
  - **Medium** (any new feature, however many fixes come with it): 0.31.0.
  - **Big** (changes how Banada looks or feels): the next ten, 0.40.0. From 0.x9 the ten after that (0.39 to 0.50.0), so it does not look like a medium one.
  - **1.0.0:** only when the owner says so.
  - `release-now.ps1` picks by itself: medium if `[Unreleased]` has an "Added" entry that isn't about an owner-only tool, else small, counting its entries. So **every fix gets its own changelog line**, hidden ones too: put what friends would not notice under `### Behind the scenes`, which stays out of the notes they read. It can't tell what is big: the thread that makes a big change adds a line `<!-- release: big -->` under `## [Unreleased]` (`medium` also works, for a feature not listed under "Added"; `1.0` only on the owner's word). With several such lines the biggest wins. The owner can pick another size or type a number in the window.
  - The format `schema_version` is separate from the app version: bump it only when an old client would misbehave.

## 5. Rules that must not be broken
- **Never trust a path** from a manifest or receipt: `RelPath`, `Places`, links checked, recheck before each write. A missing location fails; it never falls back.
- **Undo uses the receipt's folders** (`Receipt::places()`), never the manifest's.
- **Never destroy user data:** delete only files whose hash is still ours, and back up edited files. Empty-folder cleanup stops at bases, non-empty folders and links.
- **The receipt is a journal:** saved `InProgress` before any change.
- **Install is all-or-nothing:** download and verify everything first; the apply phase rolls back to the originals.
- **Downloads never overwrite:** claim the name first ("Name (1)"), and use a move that fails instead of replacing.
- **Resume, then verify the whole file.** A file that fails twice is deleted.
- **The server sends data, never instructions to run.** (WinUtil's script is the one downloaded thing that runs: only the one release checked for this Banada, from its official GitHub page, hash-checked, after the player's own yes.)
- **App updates and content updates are separate:** a different feed, owner and failure handling.
- **Never run or use an unverified update:** check the signature over the exact bytes, then size and SHA-256.
- **Never use unsigned content:** the client gets catalog and manifests only through `services::server()` / `server_for_lists()` (verifying; saved copies are verified again on every read); blobs are trusted only by the hash in a verified manifest.
- **Saved lists are for showing only:** never install from them (`server_for_lists` is for list loaders).
- **Uninstall removes only folders the install created** (`Receipt::created_dirs`), once empty. Receipts without the list (before 0.3.0) use the old empty-parents rule.
- **Content updates are only offered.** A quiet re-load merges with `merge_fresh` (keeps good rows). Each version is announced once (`announced_updates`). Only newer versions count. An update reuses unchanged installed files.
- **The UI thread never blocks:** every command or task ends with exactly one terminal event; Mods runs one operation at a time; closing the window is refused while a task runs.
- **The data folder comes only via `AppDirs`.**
- **Admin problems:** errors only for what a client can't use or what's unsafe; everything else is a warning.
- **Every user-facing error is plain English.**
- **Minecraft: Banada writes only its own instances** (`Banada-<pack id>` in Prism's instances folder), through the normal installer (exceptions, on the owner's PC only, in the instance he linked: "Push to client pack", `prism_sync::push_config`, and the pack's version and author, `pack_details::fill_prism`). Never Prism's settings (`prismlauncher.cfg` is only read), accounts or other instances. Installs and removals need Prism closed: if it runs, the player is asked, then Banada closes it with a normal close request (`prism::close`, never forced) and continues; if it won't close, nothing changes. The player's own things (worlds and backups, screenshots, logs, crash reports, Distant Horizons and map/waypoint data, seen names, command history) are never shipped, so updates and removal never touch them. The server address reaches Prism's command line only if `is_server_address` accepts it.
- **Prism's installer** comes only from the official GitHub release, checked against the SHA-256 digest the release lists, and runs normally (per user, its own questions).

## 6. Owner and decisions
- **Code style:** keep code clear, with short comments on non-obvious choices. The friends who use the app are non-technical.
- **Decisions so far:**
  - The repo is public: `github.com/thomasgraham18/banada-app` (since 2026-12-20; the old private `banadaapp` repo is retired). Never commit keys, the owner's workspace, usage logs or config files. Banada's app updates are hosted on his site; Banada Panel's on `github.com/thomasgraham18/banada-panel` releases.
  - No backwards compatibility with old formats is needed: one friend installed once.
  - The look is "Line Igloo" (approved 2026-12-20; spec `reference/DESIGN.md`): neon outlines on `#070b1f`, Yellowtail titles, DM Mono labels, coral only for the one call to action. It replaced the Inter, card-based look.
  - Mod jars are hosted on the site.
- **Minecraft (postponed to the end):**
  - Use Prism if found, else the official installer. The pack is his Prism instance export; the journaled installer puts it in a Banada-owned instance.
  - Ship and manage everything in the export, including `options.txt`, keybinds and video settings.
  - Never ship or touch `saves/`, Distant Horizons data, screenshots, logs or crash reports; also (decided 2026-12-18) backups, JourneyMap/Xaero map and waypoint data, `usercache.json`, `usernamecache.json`, `command_history.txt`. Keybinds, mod configs, resource packs and shaders always ship.
  - A friend who edited a shipped setting is asked on update, file by file, whether to keep theirs (decided 2026-12-18).
- **How we work:**
  - A finished, tested feature: merge into main, push and install without asking (owner, 2026-12-20). A release needs his explicit OK, in his own words.
  - A branch per phase or task; one commit per step.
  - No force-push, no PRs unless asked.
  - "Pause" means stop.
- **Screen use:** say before taking the screen and when giving it back. If an on-screen step fails, ask him before retrying (he may have moved the mouse). Keep the progress checklist current.
- **Testing on his PC:** use a portable client copy and a scratch admin config (`BANADA_ADMIN_CONFIG_DIR`, port 8790, scratch workspace). Never use his real data or site. Never install the example-game pack, because it writes to Documents. Stop only the processes you started.
- **Reviews:** an Opus review of risky code (install, paths, updater, threading, migrations).

## 7. Commands
```
cargo test --workspace -j 2                  # all tests; -j 2: low memory
cargo clippy --workspace --all-targets -j 2  # zero warnings required
cargo run -p banada-admin -- publish --mock example-mock --site example-server --base-url http://localhost:8000
cargo run -p banada-admin -- serve --site example-server --port 8000
$env:BANADA_SERVER_URL="http://localhost:8000"; cargo run -p client   # compile-time URL
cargo build --release -p client -p banada-admin -p banada-admin-gui
cargo run -p banada-panel                            # the standalone server app; $env:BANADA_PANEL_CONFIG_DIR for scratch settings
```
Debug-only environment variables:
- `BANADA_GAME_DIR`: stands in for the folder picker.
- `BANADA_SLOW_MS`: slows progress so it can be watched.
- `BANADA_ADMIN_CONFIG_DIR`: a scratch admin config.
- `BANADA_SCREENSHOT=<file.bmp>`: the client saves one picture of its window after 4 s, then
  closes (`services/screenshot.rs`). With the "last used page" setting it shows any page without
  taking over the screen.
- `scripts/readme_art.py` draws the README banner and colours (`assets/readme/*.svg`) from the buddies in the code; needs `fonttools`.
- `BuddySave::met` holds the answers; only its `Outcome` (who hatched, and the aura) goes with the account (`Keep::met`, the first one stays), never the answers.
- `BANADA_BUDDY_PREVIEW="update elder fox toque menu"`: shows a buddy mood, stage, species, hat, its menu, its hello (`talk`), its dance (`jam`), a
  step of the first meeting (`door`, `cracked`, `out`; with `account`), the sharing choices (`optins`; any other word keeps them out of the way), a question before it (`q1`, `q2`, `q3`, `q3-day`, `q4`,
  `q4-hand`, `q4-late`; after `missing`: for a buddy without an aura), what came of them (`answered`, `found`, `howwemet`), an aura (`halo`, `rings`, `ribbons`, `curtain`), a Snow Run that ended (`over`), Brick by Brick's page (`bricks`, `bricks-away` for its "While you were away" card, `thaw` for the Thaw's question, `globes` for the snow globes; they open the page and bring friends) or the smallest window
  (`small`), the games' purse and things (`rich`, `poor`, `everything`, `happy`, an item like `bow-tie`; `lit` before or after item words buys and sets them out, `market` opens the Snow Market), an Igloo 21 hand (`hand`, `lost`, `pushed`, `bust`, `blackjack`, `split`, `both`, `four`, `insurance`, `even`, `surrendered`), the hands of the day against a made-up site (`hands-intro`, `hands-playing`, `hands-insurance`, `hands-over`, `hands-last`, `hands-board`, `hands-picked`, `hands-yesterday`, `hands-off`, `hands-signed-out`), `crown` (the player and a friend wear it) or a Polar Pulse ride (`ride`, `swim`, `glide`, `crash`, `practice`, `home`), `friend` (one just came in) or `friends` (a made-up lineup; `trio`: three of them, all here; `solo`, `duo`: one or two friends online), `names` (the name wheel, open), `asleep` (it sleeps) or `potter` (awake) whatever the hour, `potter-1` to `potter-9` (one habit on Home, held mid-movement; `potter-8@1.4`: held 0.4 of its length after it; 6 to 9 are the moments'), `moments` (2000 points with all four told), `month-2027-03` (the Snow Market only: that month), `lived` (a few weeks of numbers), `crack`, `strain` or `burst` (the ice around its later stages) and `tall` (a window for a whole page; with `small`, at the smallest width), together with `BANADA_SCREENSHOT`. It changes the settings of the copy it runs in. Banada Wrapped with made-up numbers: `wrapped-home`, `wrapped-1` to `wrapped-4`, `wrapped-card` (the postcard), `wrapped-friends` (with names on it), `wrapped-shelf`.

A commit needs passing tests and clippy, and its message goes in a file (`git commit -F`).

### Testing the screens yourself
**When:** after any change to a screen, run the tour on the pages it touches, at both sizes,
and look at the pictures. The report only finds some faults; the owner still does the final check.

**How** (Linux, `scripts/ui_test.py`, standard library only; `--help` lists everything):
```
python3 scripts/ui_test.py start client --fresh      # or: start admin
python3 scripts/ui_test.py tour --pages mods,pantry  # no --pages: every page; pictures and report.txt in target/ui-test/tour/<app>/
python3 scripts/ui_test.py tree                      # then click / type / key / scroll / resize / shot
python3 scripts/ui_test.py do "buddy fox grown toque"  # client only, see below
python3 scripts/ui_test.py stop                      # ends only what `start` started
```
It needs `xvfb` when there is no display, and installs `egui_mcp` 0.3.0 with cargo if it isn't
found (`EGUI_MCP=<path>` points at one). Sizes: 1280x800 and the smallest window (client 960x660,
admin 960x600). A tour page is the top of the page; use `scroll` and `shot` for the rest.
The client's tour ends with `states` (also `--pages states`): the guestbook empty and filled, a
friend's card, a visitor, and Wrapped's parcel, card, postcard and shelf.

**`do` commands** (the features' own code paths, scratch data only):
- `pages`, `page <id>`, `state`.
- `buddy <species> <stage> [hat]`, `shells <n>`, `treats <n>`, `skip-days <n>`, `sharing` (ask the choices again), `as-new` (the buddy opens its games and shop as it grows, like a new one).
- `month <yyyy-mm>`: the month the Snow Market takes it to be (what has arrived, what rests).
- `points <n>`: its growth points (through `extra`; a stage set by `buddy` no longer counts).
- `friends <n>`: a made-up lineup.
- `back <friend buddy's name> [waved]`: the player's buddy is back from that friend's, or that friend waved.
- `visit <friend buddy's name> [shells|sardine|footprints] [wander] [with-sardine|with-salmon] [days ago]`: that friend's buddy comes over,
  as if the site had sent it (guestbook, visitor by the igloo, Activity, hats). After `friends`.
- `visit-answer <ok|already|no|unsupported|failed|no-treat|enough>`: what the site says when the buddy is sent over.
- `wipe [everything]`: the owner's buddy wipe arrives: the hatch again.
- `hands <intro|playing|insurance|over|last|board|picked|yesterday|off|signed-out|live>`: the hands of the day in Igloo 21,
  against a made-up site; `live` goes back to the real one. `crown [off]`: the player wears yesterday's crown.
- `winter`: a First Winter with something on every card (parcel, cards, postcard, Keepsakes; until January 31).

For pictures at twice the size, give `start` a display of at least 2560x1600 (`DISPLAY`) and
`WINIT_X11_SCALE_FACTOR=2`, then ask egui_mcp's screenshot for `pixels_per_point` 2.
Controls are found by the name a screen reader gets, so give every new clickable widget one
(`widget_info`; a text field: `labelled_by` its label).

**The `ui-testing` feature** (`client`, `banada-admin-gui`; off by default; Banada Panel has none) opens
egui's inspection port and, in the client, the `do` commands (`client/src/shell/test_control.rs`).
A release build with it fails to compile, and the app refuses to start unless everything is scratch:
- `BANADA_UI_TEST_DIR`: the client's whole data folder.
- `BANADA_ADMIN_CONFIG_DIR`: required for admin, not the real one, with the workspace inside it and a port other than 8787.
- `EGUI_INSPECTION=127.0.0.1:5719`: the port; loopback only.
- `BANADA_SERVER_URL`, `BANADA_UPDATE_URL`, `BANADA_TEST_CONTENT_PUBKEY`, `BANADA_TEST_PUBKEY`: loopback
  addresses and test keys, compiled into the client. The script sets all of these.

**Not covered:** the tray, Windows pop-ups and file dialogs, the installer, sound, real Discord sign-in,
help sessions, anything read from Windows (Linux shows stand-ins, and times are UTC), and how it feels.
The overlap report can list wrapped text whose boxes cross though nothing on screen does.

## 8. Gotchas
- **Never run `cargo fmt`:** the repo isn't rustfmt-formatted, and it rewrites dozens of files.
- **Frameless window:** with `with_decorations(false)` Windows gives no resize border, so
  `window::resize_edges` must run last each frame (on top of everything). Background
  computer-use clicks don't reach the egui window; on-screen checks need full control.
- **Line endings:** files are often CRLF. Python edits must keep CRLF and use `encoding='utf-8'`; the default cp1252 breaks `…`.
- **PowerShell 5.1:** `Set-Content` adds a BOM and `Get-Content -Raw` reads UTF-8 as ANSI, so don't round-trip source files through PowerShell.
- **egui 0.37:** `eframe::App::ui(&mut self, ui, frame)`, and `CentralPanel::default().show(ui, …)`.
- **Windows:** `fs::rename` replaces an existing file; paths are case-insensitive.
- **File dialogs:** they refuse very long temp paths. Stage files under `target\`.
- **`Start-Process -Wait` on the installer:** it waits until Banada (which the installer opens) closes.
- **Release profile:** no `panic = "abort"`; workers use `catch_unwind`.
- **Admin server test:** `idle_connections_do_not_block_other_clients` can be flaky under load.
- **Admin tunnel light:** it loads `catalog.json`, so a site still on the old `games.json` reads "down" even when the tunnel works.

## 9. Status
Released: Banada **0.30.0** (2026-12-21) on the owner's site; Banada Panel **0.3.0** (2026-12-21) on
GitHub. All roadmap phases (0-6, including Minecraft) are done and released; `progress.md` lists
what is still open and `CHANGELOG.md` `[Unreleased]` what the next release carries.
