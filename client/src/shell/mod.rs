//! The app around the features: the window, left navigation, and the pages
//! that aren't a feature (Home, Activity, Check my PC, Settings). It knows features only
//! through the `Feature` trait and never looks at their ids' meaning.

mod activity;
pub(crate) mod buddy;
pub(crate) mod games;
mod help_bar;
mod hours_page;
mod check_page;
mod credits;
mod home;
mod optins_page;
mod player;
mod settings_page;
mod sign_in;
mod simple;
mod snow_run;
#[cfg(test)]
pub(crate) mod sizes;
pub mod tour;
mod window_size;
mod space_page;
#[cfg(feature = "ui-testing")]
mod test_control;
#[cfg(feature = "ui-testing")]
mod test_village;
mod wrapped;

use banada_core::{buddy::{CardPost, Doing, Wipe}, detect::running::Game, doorbell::Ring, pc_card::PackNews, visit::Treat};
use banada_ui::{self as kit, space, NAV_FOLDED_WIDTH, NAV_WIDTH, TITLE_BAR_HEIGHT};
use eframe::egui::{self, Margin, RichText};
use std::{sync::Arc, time::Instant};

use crate::{
    features::{self, Cx, Feature, Group},
    games::{economy::fished, gift, visits},
    services::{
        account::{self, Account},
        deeds::{Deed, Tool},
        dirs, log, pc_watch,
        year::{self, Event},
        background::{self, ShowRequest, Tray, TrayAsk},
        notify::{Level, Notifications},
        settings::{SettingsStore, StartPage},
        content::{self, ContentChecks},
        discord::{self, Discord},
        help::history::History,
        desk_buddy::{Asked, DeskBuddy},
        media::{Command, Media},
        taskbar::{Buttons, Taskbar},
        voice::Voice,
        jam::Jam,
        games_running::GameWatch,
        playtime::Playtime,
        optins,
        doorbell::Doorbell,
        friends::{self, CardTable, Friends, Mine},
        talk::Tell,
        pc,
        tasks::{Ended, Tasks},
        updates::Updates,
    },
};

/// Request help and the lines under it, at the bottom of the sidebar.
const NAV_BOTTOM: f32 = 160.0;
/// The same with the buddy on top of them.
const NAV_BOTTOM_BUDDY: f32 = 250.0;
/// The lowest a line of the sidebar gets.
const NAV_ENTRY_MIN: f32 = 28.0;
/// How much lower an entry inside a section is than the lines around it.
const NAV_SUB_LESS: f32 = 8.0;
/// Below this height the folded sidebar packs its icons closer.
const NAV_FOLDED_LOW: f32 = 560.0;
/// The lowest an icon's line gets then.
const NAV_ICON_MIN: f32 = 22.0;
/// Size of the logo on top of it.
const NAV_LOGO: f32 = 48.0;
/// Seconds it takes to fold or unfold.
const FOLDING: f32 = 0.22;

/// Which page is showing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    /// A feature, by its index in `features`.
    Feature(usize),
    Activity,
    CheckPc,
    /// What fills the drives, and clearing the throwaway things.
    Space,
    Settings,
    /// All about the buddy (from the sidebar's footer).
    Buddy,
    /// The buddy's games and its things (from its page and menu; not in the
    /// navigation).
    SnowRun,
    PolarPulse,
    Igloo21,
    Holdem,
    Bricks,
    /// Levels and prestige, bought with shells.
    Levels,
    /// The game room: chess, the board game and the small games.
    GameNight,
    /// The odds, and a simulator (from the game room).
    Fair,
    Pantry,
    SnowMarket,
    /// The hours of each game on this PC.
    Hours,
}

/// Something a page asks the shell to do (collected while drawing).
pub enum Nav {
    Go(Page),
    /// Something moved, put out or put away in Home's Arrange mode.
    Yard(crate::games::yard::Change),
    /// Press a feature card's button (index into `features`).
    CardAction(usize),
    /// Start a content update: the feature's index and the pack's id.
    StartUpdate(usize, String),
    /// "Check now" for new content.
    CheckContent,
    /// The parcel on Home: open Banada Wrapped where it was left.
    Unwrap,
    /// A keepsake from the shelf: its postcard.
    Keepsake,
    /// Home's Play button: the feature's index and the pack's id.
    Play(usize, String),
    /// "Yes, carry them inside": start the only update, or show them all.
    BringUpdates,
    /// Send the player's buddy to the friend with this lineup key, with a
    /// treat if given.
    SendVisit(String, Option<Treat>),
    /// Wave back at the visitor of this visit.
    Wave(String),
    /// Join the Spotify Jam a friend is hosting.
    JoinJam(banada_core::jam::JamLink),
    /// Stop sharing our own.
    StopJam,
    /// Home's Thaw & Order line: the whole list, in the game room.
    Rulings,
    /// "Level up" on the buddy's page: buy this many levels.
    LevelUp(u32),
    /// Home's Brick by Brick line: the haul has been seen.
    CollectHaul,
    /// A site in Home's village: the market's village tab, where one gives.
    GiveShare,
    /// "Okay" to Home's line about this PC.
    PcSeen,
}

pub struct App {
    features: Vec<Box<dyn Feature>>,
    page: Page,
    tasks: Tasks,
    notes: Notifications,
    settings: SettingsStore,
    /// Banada's own updates (app core, not a feature).
    updates: Updates,
    /// The background check for new content (feeds the features).
    content: ContentChecks,
    /// Settings' "Send to Thomas" form.
    report: settings_page::ReportForm,
    /// Which of Settings' tabs is showing.
    settings_tab: settings_page::Tab,
    /// "Request help": the owner sees and controls this PC for a while.
    help: help_bar::HelpBar,
    /// The Check my PC page.
    pc_check: check_page::PcCheck,
    /// The Disk space page.
    disk_space: space_page::SpacePage,
    /// The daily look over this PC.
    pc_watch: pc_watch::Watch,
    /// Past help sessions, listed on Activity.
    past_help: History,
    /// What the player's Discord profile shows.
    discord: Discord,
    /// The game running on this PC, for Discord (opt-in).
    game_watch: GameWatch,
    /// The game hours counter, and their page.
    playtime: Playtime,
    hours: hours_page::HoursPage,
    /// The ticks on the sharing choices screen.
    choices: optins_page::Choices,
    media: Media,
    /// The buddy on the desktop, when switched on.
    desk_buddy: DeskBuddy,
    /// The strip for what plays.
    player: player::Player,
    /// "Play in voice" on the music player.
    voice: Voice,
    /// The Spotify Jam this PC shares with friends.
    jam: Jam,
    /// Per friend: the Jam last told of, and when.
    jams_told: std::collections::HashMap<String, (banada_core::jam::JamLink, Instant)>,
    /// Signing in with Discord.
    account: Account,
    buddy: buddy::BuddyUi,
    snow_run: snow_run::SnowRun,
    /// Shells, treats, and the pages they are for.
    games: games::Games,
    /// Everyone else's buddies.
    friends: Friends,
    /// How long the visiting buddy has been watched.
    visitor_time: buddy::visit::Watch,
    /// When Banada started (seconds since 1970).
    started: u64,
    /// The count of each year, on this PC only (`services::year`).
    year: year::Recorder,
    /// Banada Wrapped: what there is of it, and its pages while open.
    wrapped: wrapped::Wrapped,
    /// This help session is counted already.
    help_counted: bool,
    /// The site's doorbell: it rings when there is something new.
    doorbell: Doorbell,
    /// A pretend friend who is "signed in already" has been signed in.
    pretend_signed_in: bool,
    pretend_made: bool,
    /// Whether the owner has closed Banada for work.
    closed: crate::services::closed::Closed,
    /// `access`, as of the last frame.
    access: Option<bool>,
    /// What the tray icon shows now: who, holding a parcel or not, and its words.
    tray_shows: Option<(kit::buddy::Dressed, bool, String)>,
    /// What the buddy's aura last saw, to flare when something good happens:
    /// wins, rank (master, prestige, level), pets, and whether it was fed.
    cheered: Option<(u64, (u32, u32, u32), u32, bool)>,
    /// The sidebar was opened in a window too narrow for it (not saved).
    opened_narrow: bool,
    /// The player tried to close the window while work was running.
    close_blocked: bool,
    /// "Close anyway" was pressed: tasks were asked to stop, and the window
    /// closes as soon as none is running (an install past the point of no
    /// return finishes first, so nothing is left half done).
    close_when_idle: bool,
    /// The tray icon (`None` if Windows wouldn't make one: then closing quits).
    tray: Option<Tray>,
    /// The music buttons on the taskbar's preview (`None` off Windows).
    taskbar: Option<Taskbar>,
    /// Raised by a second Banada start, a pop-up click or the tray.
    show: ShowRequest,
    /// The window is hidden: Banada runs in the tray.
    hidden: bool,
    /// How big the window opens, and keeping what the player makes it.
    window_size: window_size::WindowSize,
    /// Quit for real (the tray's Quit, an update, "Close anyway").
    quitting: bool,
    screen: crate::services::screen::Screen,
    /// Debug builds: `BANADA_SCREENSHOT` (see `services::screenshot`).
    #[cfg(debug_assertions)]
    screenshot: crate::services::screenshot::Screenshot,
    /// Commands from `scripts/ui_test.py`.
    #[cfg(feature = "ui-testing")]
    control: test_control::Control,
    tour: tour::TourUi,
    /// The simple Banada: somebody without a buddy.
    simple: simple::Simple,
}

/// This long away and coming back gets one calm summary.
const AWAY_DAYS: u64 = 14;
/// For this long after that start, pop-ups wait to be one.
const HUSH_SECS: u64 = 60;

fn back_after_a_while(last_day: &str, today: &str) -> bool {
    crate::services::memories::days_between(last_day, today) >= AWAY_DAYS
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, show: ShowRequest) -> Self {
        let ctx = cc.egui_ctx.clone();
        let mut tasks = Tasks::new(Arc::new(move || ctx.request_repaint()));
        let mut notes = Notifications::default();
        let data_dir = crate::services::dirs::data_dir().ok();
        let (mut settings, damaged) = SettingsStore::open(data_dir.clone());
        // A reset in an older Banada may have closed places the player had.
        if let Some(data) = &data_dir {
            settings.update(|s| buddy::had_one_before(s, data));
        }
        kit::set_theme(settings.get().theme);
        kit::setup(&cc.egui_ctx);
        if damaged {
            notes.push(
                Level::Info,
                "Settings were reset",
                "Your settings file couldn't be read, so it was set aside and the defaults are used.",
            );
        }
        crate::services::apply_usage_setting(&mut settings);
        // Before today is counted.
        let welcome = buddy::has_buddy(settings.get()) && back_after_a_while(&settings.get().buddy.last_day, &crate::services::local_date());
        if welcome {
            background::hush(HUSH_SECS);
        }
        let year = year::Recorder::new(data_dir.clone());
        // After that: the install id is what its file is sealed with.
        let games = games::Games::new(data_dir, &mut settings);
        let account = Account::open(&mut settings);
        crate::services::updates::report_unfinished(&mut notes);
        crate::services::help::clean_up();
        let features = {
            let mut cx = Cx {
                tasks: &mut tasks,
                notes: &mut notes,
                settings: &mut settings,
                egui: &cc.egui_ctx,
            };
            features::all(&mut cx)
        };
        let let_in = access(settings.get());
        let mut app = App {
            features,
            tour: Default::default(),
            simple: Default::default(),
            page: Page::Home,
            tasks,
            notes,
            settings,
            updates: Updates::default(),
            content: ContentChecks::default(),
            report: Default::default(),
            settings_tab: Default::default(),
            help: Default::default(),
            pc_check: Default::default(),
            disk_space: Default::default(),
            pc_watch: Default::default(),
            past_help: Default::default(),
            discord: Default::default(),
            game_watch: Default::default(),
            playtime: Default::default(),
            hours: Default::default(),
            choices: Default::default(),
            media: Default::default(),
            desk_buddy: Default::default(),
            player: Default::default(),
            voice: Default::default(),
            jam: Default::default(),
            jams_told: Default::default(),
            account,
            buddy: Default::default(),
            snow_run: Default::default(),
            games,
            friends: Default::default(),
            visitor_time: Default::default(),
            started: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            year,
            wrapped: Default::default(),
            help_counted: false,
            doorbell: Default::default(),
            pretend_signed_in: false,
            pretend_made: false,
            closed: Default::default(),
            access: let_in,
            tray_shows: None,
            cheered: None,
            opened_narrow: false,
            close_blocked: false,
            close_when_idle: false,
            tray: Tray::new(&cc.egui_ctx),
            taskbar: window_number(cc).filter(|_| !crate::services::pretend::on()).and_then(|window| Taskbar::new(window, &cc.egui_ctx)),
            show,
            hidden: background::started_in_tray(),
            quitting: false,
            screen: Default::default(),
            window_size: Default::default(),
            #[cfg(debug_assertions)]
            screenshot: crate::services::screenshot::Screenshot::from_env(),
            #[cfg(feature = "ui-testing")]
            control: test_control::Control::start(&cc.egui_ctx),
        };
        #[cfg(debug_assertions)]
        let preview;
        #[cfg(debug_assertions)]
        {
            account::preview_from_env(&mut app.settings);
            app.help.preview_from_env();
            app.buddy.preview_from_env(&mut app.settings);
            app.snow_run.preview_from_env();
            // Before the games: the hands of the day need the friends' keys.
            app.friends.preview_from_env();
            preview = app.games.preview_from_env(&mut app.settings, &mut app.friends);
            // `music`: a made-up song; the PC isn't listened to.
            if let Some(track) = std::env::var("BANADA_BUDDY_PREVIEW").ok().and_then(|words| player::sample(&words)) {
                app.media.make_up(track);
            }
            // `optins`: the sharing choices. With any other word they are
            // out of the way of what is being looked at.
            if let Ok(words) = std::env::var("BANADA_BUDDY_PREVIEW") {
                let asked = words.split_whitespace().any(|w| w == "optins");
                app.settings.update(|s| {
                    s.optins_seen.clear();
                    if !asked {
                        let all: Vec<_> = optins::ALL.iter().collect();
                        optins::mark_seen(s, &all);
                    }
                });
            }
            // `small`: at the smallest size the window can have.
            if std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.contains("small")) {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(960.0, 660.0)));
            }
            // `tall`: a whole page in one picture.
            if std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.contains("tall")) {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(if std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.contains("small")) { 960.0 } else { 1280.0 }, 2300.0)));
            }
        }
        if !buddy::has_buddy(app.settings.get()) {
            // Did the owner pick this one? Known before the ice is open.
            let ctx = cc.egui_ctx.clone();
            app.content.check_now(move || ctx.request_repaint());
        }
        // A buddy without its aura says so on Home.
        if app.settings.get().start_page == StartPage::LastUsed && !buddy::needs_aura(app.settings.get()) {
            let last = app.settings.get().last_page.clone();
            app.page = app.page_from_id(&last).filter(|p| !buddy::shelved_page(*p)).unwrap_or(Page::Home);
        }
        // A debug word that asks for its page.
        #[cfg(debug_assertions)]
        {
            app.page = preview.unwrap_or(app.page);
            if let Some(shelf) = app.wrapped.preview_from_env() {
                app.page = if shelf { Page::Buddy } else { Page::Home };
            }
        }
        app.open_group_of(app.page);
        app.buddy.welcome = welcome;
        app
    }

    /// Who runs the server, by name if the site says.
    /// The owner started the buddies over (Banada Admin). A copy of what was
    /// here is kept in the data folder first.
    fn wipe_buddy(&mut self, wipe: &Wipe, ctx: &egui::Context) {
        let done = self.settings.get().buddy_wipe;
        if wipe.number <= done {
            return;
        }
        let had = !self.settings.get().buddy.name.is_empty();
        if let (true, Ok(data)) = (had, dirs::data_dir()) {
            let dir = data.join(format!("before-wipe-{}", wipe.number));
            let buddy = serde_json::to_vec_pretty(&self.settings.get().buddy).unwrap_or_default();
            let kept = std::fs::create_dir_all(&dir)
                .and_then(|()| std::fs::write(dir.join("buddy.json"), buddy))
                .and_then(|()| std::fs::write(dir.join("igloo.json"), self.games.igloo.bytes()));
            if let Err(e) = kept {
                log::error(format!("buddy wipe: no copy of the old one: {e}"));
            }
        }
        let everything = wipe.everything > done;
        let mut taken = false;
        self.settings.update(|s| taken = buddy::wipe(s, wipe) == Some(true));
        if !taken {
            return;
        }
        self.games.wipe(everything);
        self.buddy.start_over();
        let owner = self.owner();
        let title = "Time to hatch again";
        let body = format!("The buddies were started over by {owner}.");
        if self.hidden {
            background::pop_up(self.settings.get(), title, &body, &self.show, ctx);
        }
        self.notes.push(Level::Info, title, body);
    }

    /// What Banada Admin asked of a pretend friend: signed in already, or a
    /// buddy that has grown a bit.
    fn pretend_friend(&mut self, ctx: &egui::Context) {
        let Some(friend) = crate::services::pretend::get() else { return };
        let settings = self.settings.get();
        if friend.signed_in && !self.pretend_signed_in && settings.sign_in_ready && settings.account.is_none() {
            self.pretend_signed_in = true;
            self.account.sign_in(ctx);
        }
        if let Some(chosen) = friend.chosen.filter(|_| !self.pretend_made) {
            self.pretend_made = true;
            self.pretend_buddy(chosen, &friend.buddy_name);
            return;
        }
        if friend.points > 0 && !settings.buddy.name.is_empty() && settings.buddy.extra < friend.points {
            self.settings.update(|s| s.buddy.extra = friend.points);
        }
    }

    /// The buddy and rank the owner picked, in place of a hatch.
    fn pretend_buddy(&mut self, chosen: banada_core::pretend::Chosen, name: &str) {
        let hat = chosen.hat.and_then(|word| banada_ui::buddy::Hat::ALL.into_iter().find(|h| banada_core::pretend::hat_word(h.word()) == word));
        self.buddy.test_make(&mut self.settings, chosen.species, chosen.stage, hat);
        let points = chosen.stage.from_points();
        self.settings.update(|s| {
            optins::mark_seen(s, &optins::ALL.iter().collect::<Vec<_>>());
            s.just_useful = false;
            let save = &mut s.buddy;
            if !name.is_empty() {
                save.name = name.to_owned();
            }
            if let Some(buddy) = save.made.buddy.as_mut() {
                (buddy.glow, buddy.aura) = (chosen.glow, Some(chosen.aura));
                buddy.accent = chosen.accent.unwrap_or(buddy.accent);
                buddy.temper = chosen.temper.unwrap_or(buddy.temper);
            }
            (save.night, save.night_played) = (chosen.starborn.then_some(1), false);
            (save.extra, save.gradual) = (points, Some(false));
            // A grown-up one has been around: no small surprises still to come.
            if chosen.stage == banada_core::buddy::Stage::Elder {
                save.days = save.days.max(200);
            }
        });
        let rank = crate::games::levels::Rank { level: chosen.level, prestige: chosen.prestige, master: chosen.master };
        self.games.pretend_rank(rank, chosen.envelope);
        let wear = chosen.wear.and_then(|word| banada_ui::Item::ALL.iter().copied().find(|i| banada_core::pretend::hat_word(i.label()) == word));
        if let Some(item) = wear {
            // Theirs, or it would be taken off again.
            self.games.pretend_owns(item);
            self.settings.update(|s| s.buddy.wear = Some(item));
        }
    }

    fn owner(&self) -> String {
        self.content.owner().unwrap_or("the owner").to_owned()
    }

    fn page_id(&self, page: Page) -> &'static str {
        match page {
            Page::Home => "home",
            Page::Activity => "activity",
            Page::CheckPc => "check-pc",
            Page::Space => "disk-space",
            Page::Settings => "settings",
            Page::Buddy => "buddy",
            Page::SnowRun => "snow-run",
            Page::PolarPulse => "polar-pulse",
            Page::Igloo21 => "igloo-21",
            Page::Bricks => "brick-by-brick",
            Page::Levels => "levels",
            Page::Holdem => "igloo-holdem",
            Page::GameNight => "game-night",
            Page::Fair => "fair-games",
            Page::Pantry => "pantry",
            Page::SnowMarket => "snow-market",
            Page::Hours => "game-hours",
            Page::Feature(i) => self.features[i].id(),
        }
    }

    fn page_from_id(&self, id: &str) -> Option<Page> {
        match id {
            "home" => Some(Page::Home),
            "activity" => Some(Page::Activity),
            "check-pc" => Some(Page::CheckPc),
            "disk-space" => Some(Page::Space),
            "settings" => Some(Page::Settings),
            "buddy" => Some(Page::Buddy),
            "snow-run" => Some(Page::SnowRun),
            "polar-pulse" => Some(Page::PolarPulse),
            "igloo-21" => Some(Page::Igloo21),
            "brick-by-brick" => Some(Page::Bricks),
            "levels" => Some(Page::Levels),
            "igloo-holdem" => Some(Page::Holdem),
            "game-night" => Some(Page::GameNight),
            "fair-games" => Some(Page::Fair),
            "pantry" => Some(Page::Pantry),
            "snow-market" => Some(Page::SnowMarket),
            "game-hours" => Some(Page::Hours),
            _ => self.features.iter().position(|f| f.id() == id).map(Page::Feature),
        }
    }

    fn go(&mut self, page: Page) {
        if page == self.page || (page == Page::Space && crate::services::pretend::on()) {
            return;
        }
        if self.page == Page::Activity {
            // The player has seen them now.
            self.notes.mark_all_read();
        }
        if self.page == Page::CheckPc {
            self.pc_check.left();
        }
        if self.page == Page::Space {
            self.disk_space.left();
        }
        if self.page == Page::Home {
            self.buddy.arranging = None;
        }
        if self.page == Page::SnowRun {
            self.snow_run.left(&mut self.settings);
        }
        // Arriving at Settings for something: open the tab it is on.
        if page == Page::Settings {
            if self.updates.available().is_some() {
                self.settings_tab = settings_page::Tab::Updates;
            } else if matches!(self.page, Page::Igloo21 | Page::Holdem) {
                self.settings_tab = settings_page::Tab::Friends;
            }
        }
        self.wrapped.close();
        self.games.left(self.page);
        self.buddy.left_page();
        if page == Page::CheckPc {
            self.buddy.seen();
        }
        self.page = page;
        self.open_group_of(page);
        let id = self.page_id(page).to_owned();
        self.settings.update(|s| s.last_page = id);
    }

    /// Snow Run's fish go to the Pantry as they are caught; a slide that ended
    /// counts for the buddy and the year.
    fn count_slide(&mut self) {
        let caught = self.snow_run.take_fish();
        if caught > 0 {
            self.snow_run.brought(self.games.igloo.update(|i| fished(i, caught)));
        }
        if let Some((metres, fish)) = self.snow_run.just_slid() {
            self.buddy.slid(metres, &mut self.settings, &mut self.notes);
            self.settings.note(Event::Slide { metres, fish });
        }
    }

    /// The site's doorbell (`services::doorbell`): listen from the start, also
    /// from the tray, and fetch what rang right away. The timers stay as a
    /// back-up; the pack list's is slower while the doorbell works.
    fn listen(&mut self, ctx: &egui::Context) {
        let wake = ctx.clone();
        self.doorbell.start(move || wake.request_repaint());
        let wake = ctx.clone();
        self.closed.start(move || wake.request_repaint());
        self.content.listening(self.doorbell.works());
        for ring in self.doorbell.rings() {
            let repaint = {
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            };
            match ring {
                Ring::Catalog => {
                    self.content.check_soon();
                    self.closed.ask_again();
                }
                Ring::App if !self.settings.get().skip_update_checks => self.updates.check_soon(repaint),
                Ring::App => {}
                Ring::Gifts | Ring::Visits => self.friends.ask_now(),
            }
        }
    }

    /// Every frame: let features pick up background results, and turn ended
    /// tasks into notifications.
    fn poll(&mut self, ctx: &egui::Context) {
        // First: what the pages queued, and in January the First Winter
        // before today counts for the buddy.
        self.record_year();
        self.listen(ctx);
        let App {
            features,
            tasks,
            notes,
            settings,
            ..
        } = self;
        let mut cx = Cx {
            tasks,
            notes,
            settings,
            egui: ctx,
        };
        for feature in features.iter_mut() {
            feature.poll(&mut cx);
        }
        let auto = !cx.settings.get().skip_content_checks;
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        let (fresh, wait) = self.content.poll(auto, repaint);
        if let Some(catalog) = fresh {
            for feature in features.iter_mut() {
                feature.catalog_changed(&catalog, &mut cx);
            }
        }
        if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
        let toast = self.hidden.then_some((&self.show, ctx));
        announce_updates(features, &mut cx, toast);
        for (task, ended) in self.tasks.poll() {
            let (level, body) = match ended {
                Ended::Finished(m) => (Level::Success, m),
                Ended::Failed(m) => (Level::Error, m),
                Ended::Cancelled(m) => (Level::Info, m),
            };
            self.buddy.task_ended(level == Level::Error);
            // Kept whether or not it is shared: only `friends::share` sends it.
            if let (Level::Success, Some(news)) = (level, &task.news) {
                let news = PackNews { t: now_secs(), ..news.clone() };
                self.settings.update(|s| s.pack_news = Some(news));
            }
            if let (Level::Success, Some(deed)) = (level, &task.deed) {
                self.buddy.did(deed, &mut self.settings, &mut self.notes);
                if let Some(event) = year_event(deed, task.doing) {
                    self.settings.note(event);
                }
            }
            self.notes.push(level, task.name, body);
        }
        // Before someone else may sign in.
        self.record_year();
        if self.account.poll(&mut self.settings) {
            self.friends.forget();
            self.past_help.forget();
        }
        if self.help.help.just_ended() {
            self.past_help.stale();
        }
        if !self.hidden {
            self.account.poll_ready(&mut self.settings, ctx);
        }
        // A shared Jam ends by itself; it needs friends to share with.
        let may_host = may_host(self.settings.get(), self.friends.others());
        let music = self.media.playing().is_some();
        self.jam.tick(music, may_host, Instant::now());
        if self.jam.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // Also from the tray: friends see who has Banada running.
        if buddy::has_buddy(self.settings.get()) {
            let settings = self.settings.get();
            let repaint = ctx.clone();
            let playing = self.features.iter().any(|f| f.playing().is_some());
            let mut post = buddy::post(settings, doing(self.help.help.active(), &self.tasks, playing));
            let wake = ctx.clone();
            friends::share(&mut post, settings, || pc::card(move || wake.request_repaint()), self.media.song().filter(|_| shares_song(settings)), now_secs());
            if post.card.is_some() && !post.appear_offline {
                post.jam = self.jam.link().cloned();
            }
            if let Some(card) = &mut post.card {
                // For the friends' board on Polar Pulse's page.
                card.pulse = self.games.igloo.update(|i| i.claim_rides(&settings.buddy_of));
                // For the owner's Buddies page only (`games::gift`).
                post.purse = Some(gift::purse(self.games.igloo.get()));
                post.standing = Some(crate::games::levels::standing(self.games.igloo.get()));
                // Friends see what is out at the spot.
                post.spot = self.games.igloo.get().village.for_friends().iter().map(|d| d.word().to_owned()).collect();
            }
            let wait = self.friends.poll(&buddy::key(settings), post, move || repaint.request_repaint());
            ctx.request_repaint_after(wait);
        } else if buddy::may_ask(self.settings.get()) {
            // No buddy yet, but the site's answer says which animals are
            // taken, for the roll at the first meeting. No card goes with it.
            let repaint = ctx.clone();
            let settings = self.settings.get();
            let wait = self.friends.poll(&buddy::key(settings), CardPost { wipe: settings.buddy_wipe, ..CardPost::default() }, move || repaint.request_repaint());
            ctx.request_repaint_after(wait);
        }
        // The owner's own Snow Market things: at start, then hourly.
        let repaint = ctx.clone();
        if let Some(wait) = self.games.stall.poll(move || repaint.request_repaint()) {
            ctx.request_repaint_after(wait);
        }
        // Shells set aside for the village: also from the tray, and at start.
        let repaint = ctx.clone();
        let village = self.games.village.poll(&mut self.games.igloo, self.friends.site(), move || repaint.request_repaint());
        if let Some(news) = village.news {
            self.friends.heard_village(news);
        }
        if village.settled {
            self.friends.ask_now();
        }
        if let Some(wait) = village.wait {
            ctx.request_repaint_after(wait);
        }
        // Before gifts and the account's copy, which are the new buddy's.
        if let Some(wipe) = self.friends.wipe() {
            self.wipe_buddy(&wipe, ctx);
        }
        // Before the gifts: the owner's testing switch can turn it off again.
        if let Some(since) = self.friends.night() {
            if self.settings.get().buddy.night.is_none() {
                self.settings.update(|s| s.buddy.night = Some(since));
            }
        }
        // The owner's gifts wait at the site until there is a buddy.
        let gifts = self.friends.gifts();
        if !gifts.is_empty() && buddy::has_buddy(self.settings.get()) {
            let owner = self.owner();
            for gift in &gifts {
                let given = self.games.igloo.update(|i| gift::apply(i, gift));
                // The testing editor's changes to the buddy itself, also once.
                if let (Some(_), Some(edit)) = (&given, &gift.edit) {
                    self.settings.update(|s| s.buddy.edit(edit, gift.made));
                }
                // Taking away is done quietly.
                if let Some(words) = given.filter(|w| !w.is_empty()) {
                    let title = format!("A gift from {owner}");
                    let body = format!("{words}, for your igloo.");
                    if self.hidden {
                        background::pop_up(self.settings.get(), &title, &body, &self.show, ctx);
                    }
                    self.notes.push(Level::Success, title, body);
                }
            }
            self.friends.got(gifts.into_iter().map(|g| g.id));
            // Something it wore may have been taken away.
            let owned = &self.games.igloo.get().owned;
            if self.settings.get().buddy.wear.is_some_and(|w| !owned.contains(&w)) {
                self.settings.update(|s| s.buddy.wear = None);
            }
        }
        self.visits(ctx);
        match self.friends.mine() {
            Some(Mine::Known(me)) => self.settings.update(|s| account::know(s, *me)),
            Some(Mine::Waiting) => self.settings.update(|s| s.account.iter_mut().for_each(|a| a.approved = false)),
            None => {}
        }
        // Signed in, or let in since: the site may have refused the pack list
        // and the doorbell until now, so ask both again.
        let access = access(self.settings.get());
        if std::mem::replace(&mut self.access, access) != access {
            self.content.check_again();
            self.doorbell.ask_again();
        }
        let used = [(self.pc_check.just_checked(), Tool::CheckPc), (self.help.connected(), Tool::Help)];
        for (_, tool) in used.into_iter().filter(|(now, _)| *now) {
            self.buddy.did(&Deed::Tool(tool), &mut self.settings, &mut self.notes);
            // A dropped connection within one request is still one.
            if tool == Tool::CheckPc {
                self.settings.note(Event::CheckPc);
                let today = crate::services::local_date();
                self.settings.update(|s| s.pc_watch.record(self.pc_check.found(), &today));
                self.buddy.checked(self.pc_check.checkup(), &mut self.settings, &mut self.notes);
            } else if !std::mem::replace(&mut self.help_counted, true) {
                self.settings.note(Event::Help);
            }
        }
        // By itself, once a day. It counts for the months the achievements
        // count, but not as the player having used the tool.
        let today = crate::services::local_date();
        let done = self.settings.get().pc_watch.day == today;
        if let Some((found, checkup)) = self.pc_watch.poll(ctx, done) {
            self.settings.update(|s| s.pc_watch.record(&found, &today));
            self.buddy.checked(&checkup, &mut self.settings, &mut self.notes);
        }
        if !self.help.help.active() {
            self.help_counted = false;
        }
        self.count_slide();
        // The bot has the song: this PC's player stops, so it isn't heard twice.
        if let Some(song) = self.voice.poll(ctx) {
            if self.media.track().is_some_and(|t| t.playing && t.title == song.title) {
                self.media.send(Command::Pause);
            }
        }
        let settings = self.settings.get();
        let dances = !self.hidden && buddy::has_buddy(settings) && !settings.skip_buddy_dance;
        let shares = shares_song(settings);
        // While sharing a Jam, also to see when the music has stopped.
        let hosting = self.jam.link().is_some();
        let listens = !crate::services::pretend::on() && (shares || hosting || (!self.hidden && (dances || !settings.skip_player)));
        self.media.listen(listens, self.hidden, || {
            let ctx = ctx.clone();
            Box::new(move || ctx.request_repaint())
        });
        if let Some(wait) = self.buddy.hear(self.media.playing().filter(|_| dances)) {
            ctx.request_repaint_after(wait);
        }
        // Whoever is signed in by now, before the buddy counts today.
        self.record_year();
        self.poll_buddy(ctx);
        self.poll_simple(ctx);
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        if let Some(wait) = self.updates.poll(&self.settings, &mut self.notes, repaint) {
            ctx.request_repaint_after(wait);
        }
        if let (Some(version), true) = (self.updates.just_found(), self.hidden) {
            let body = "Click to open Banada and see what's new.";
            background::pop_up(self.settings.get(), &format!("Banada {version} is available"), body, &self.show, ctx);
        }
        if self.updates.after_tasks(&self.tasks, &mut self.notes) {
            // The installer is running and will start the new version.
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.pretend_friend(ctx);
        self.record_year();
        self.poll_discord(ctx);
        if self.settings.save_failed() {
            self.notes.push(
                Level::Error,
                "Couldn't save settings",
                "Your settings will apply until you close the app, but weren't saved.",
            );
        }
    }

    /// Buddy visits: put in those that came, count the visitor's time and
    /// the visiting hats. With "Let buddies visit" off they are only taken.
    fn visits(&mut self, ctx: &egui::Context) {
        let came = self.friends.visits();
        if !came.is_empty() && buddy::has_buddy(self.settings.get()) {
            for visit in &came {
                if self.settings.get().skip_visits {
                    continue;
                }
                let friend = self.friends.others().iter().find(|f| f.key == visit.from);
                let friend = friend.map(|f| (buddy::lineup::owner(f), &f.card));
                let Some(entry) = self.games.igloo.update(|i| visits::apply(i, visit, friend)) else { continue };
                self.buddy.did(&Deed::Visit, &mut self.settings, &mut self.notes);
                // Made well before Banada started: it was closed then.
                let (title, body) = visits::news(&entry, visit.made.saturating_add(120) < self.started);
                if self.hidden {
                    // Silent with Do Not Disturb (`pop_up` sees to that).
                    background::pop_up(self.settings.get(), &title, &body, &self.show, ctx);
                }
                self.notes.push(Level::Success, title, body);
            }
            self.friends.got(came.into_iter().map(|v| v.id));
        }
        self.backs(ctx);
        for (key, treat) in self.friends.reached() {
            let now = now_secs();
            self.games.igloo.update(|i| {
                visits::went(i, &key);
                if let Some(treat) = treat {
                    visits::paid(i, treat, now);
                }
            });
            self.buddy.did(&Deed::Visit, &mut self.settings, &mut self.notes);
        }
        for visit in self.friends.waved() {
            self.games.igloo.update(|i| visits::waved(i, &visit));
        }
        if self.buddy.take_told_home() {
            self.games.igloo.update(|i| i.home_line = None);
        }
        let save = self.games.igloo.get();
        let feats = [visits::feats(save), crate::games::holdem::feats(save)].concat();
        self.buddy.visited(&feats, &mut self.settings, &mut self.notes);
        let open = !self.hidden && !self.settings.get().skip_visits && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if let Some(wait) = self.visitor_time.tick(Instant::now(), open, &mut self.games.igloo) {
            ctx.request_repaint_after(wait);
        }
    }

    /// The game room and Game Night, on every page.
    fn room_news(&mut self, ctx: &egui::Context) {
        let signed_in = buddy::has_buddy(self.settings.get());
        let news = self.games.poll_room(ctx, signed_in, self.friends.others(), &mut self.notes);
        if self.settings.get().skip_table_news || (self.page == Page::GameNight && !self.hidden) {
            return;
        }
        for one in news {
            let told = one.key.as_ref().map(|key| self.friends.tables.table_opened(key, self.settings.get(), Instant::now()));
            if told == Some(Tell::No) {
                continue;
            }
            if self.hidden || !ctx.input(|i| i.viewport().focused.unwrap_or(true)) {
                // Silent with Do Not Disturb (`pop_up` sees to that).
                background::pop_up(self.settings.get(), &one.title, &one.body, &self.show, ctx);
            }
            self.notes.push(Level::Info, one.title, one.body);
        }
    }

    /// A win, a new level, a pat or a treat: its aura flares.
    fn cheer_news(&mut self, ctx: &egui::Context) {
        let save = self.games.igloo.get();
        let settings = self.settings.get();
        let now = (save.stats.wins(), (save.rank.master, save.rank.prestige(), save.rank.level()), settings.buddy.memories.pets, self.games.happy);
        let Some(was) = self.cheered.replace(now) else { return };
        let good = now.0 > was.0 || now.1 > was.1 || now.2 > was.2 || (now.3 && !was.3);
        if let Some(aura) = buddy::of(settings).buddy.aura.filter(|_| good) {
            kit::aura::cheer(ctx, &aura);
        }
    }

    /// A friend sat down at a card table. Not for someone who is looking at
    /// that table, or who switched it off.
    fn table_news(&mut self, ctx: &egui::Context) {
        let mut sat = self.friends.sat_down();
        let settings = self.settings.get();
        sat.retain(|(_, table)| !match table {
            CardTable::Igloo21 => self.games.at_friends_table(),
            CardTable::Holdem => self.games.at_holdem_table(),
        });
        if !buddy::has_buddy(settings) {
            return;
        }
        let tables = &mut self.friends.tables;
        sat.retain(|(friend, _)| tables.table_opened(&friend.key, settings, Instant::now()) != Tell::No);
        if sat.is_empty() {
            return;
        }
        let (title, body) = sat_down_news(&sat);
        // Also while the window is open somewhere behind a game.
        if self.hidden || !ctx.input(|i| i.viewport().focused.unwrap_or(true)) {
            // Silent with Do Not Disturb (`pop_up` sees to that).
            background::pop_up(settings, &title, &body, &self.show, ctx);
        }
        self.notes.push(Level::Info, title, body);
    }

    /// A friend started hosting a Jam. Told once for each, and not again soon
    /// for the same friend.
    fn jam_news(&mut self, ctx: &egui::Context) {
        if !buddy::has_buddy(self.settings.get()) {
            return;
        }
        for (key, who, link) in hosts(self.friends.others()) {
            if self.jams_told.get(&key).is_some_and(|(told, at)| *told == link || at.elapsed() < JAM_AGAIN) {
                continue;
            }
            self.jams_told.insert(key, (link, Instant::now()));
            let (title, body) = (format!("{who} is hosting a Jam"), "Do you want to join? Open Banada's Home.".to_owned());
            if self.hidden || !ctx.input(|i| i.viewport().focused.unwrap_or(true)) {
                // Silent with Do Not Disturb (`pop_up` sees to that).
                background::pop_up(self.settings.get(), &title, &body, &self.show, ctx);
            }
            self.notes.push(Level::Info, title, body);
        }
    }

    /// News of the buddy's own outings: it is back from a friend's, or the
    /// friend waved. Each is told once.
    fn backs(&mut self, ctx: &egui::Context) {
        let came = self.friends.backs();
        if came.is_empty() || !buddy::has_buddy(self.settings.get()) {
            return;
        }
        for back in &came {
            let Some(host) = self.friends.others().iter().find(|f| f.key == back.host) else { continue };
            let settings = self.settings.get();
            let mine = settings.buddy.name.clone();
            let pair = buddy::visit::Pair::of(buddy::of(settings).buddy.temper, host.card.buddy.temper);
            let (who, pal) = (buddy::lineup::owner(host), host.card.name.as_str());
            let (title, body, line) = if back.waved {
                let title = format!("{who} waved back");
                (title, format!("{pal} waved at {mine}."), format!("{who} waved at me!"))
            } else {
                let title = format!("{mine} is back from {who}'s");
                (title, format!("{} with {pal}.", pair.after()), format!("Back from {who}'s. {}.", pair.after()))
            };
            if !self.games.igloo.update(|i| visits::heard(i, &back.id).then(|| i.home_line = Some(line)).is_some()) {
                continue;
            }
            if self.hidden {
                // Silent with Do Not Disturb (`pop_up` sees to that).
                background::pop_up(self.settings.get(), &title, &body, &self.show, ctx);
            }
            self.notes.push(Level::Success, title, body);
        }
        self.friends.got(came.into_iter().map(|b| b.id));
    }

    /// Hand what happened to the year's count. Without a buddy to show
    /// (none yet, or signed out) nothing is counted.
    fn record_year(&mut self) {
        let settings = self.settings.get();
        self.year.set_who(&year::who(settings));
        let counts = buddy::has_buddy(settings);
        let mut notes = self.settings.take_notes();
        notes.extend(self.games.igloo.take_notes());
        if let Some(list) = self.friends.lineup() {
            self.year.lineup(list.iter().map(String::as_str));
        }
        // Game hours count with or without a buddy.
        let day = crate::services::local_date();
        let played: Vec<_> = self.playtime.minutes().map(|name| year::Note { day: day.clone(), event: year::Event::Game { name } }).collect();
        self.year.record(&played);
        if counts {
            self.year.record(&notes);
            self.year.snapshot(&crate::services::local_date(), &self.settings.get().buddy, self.games.igloo.get());
        }
    }

    /// Keep the Discord profile up to date, and say once that it shows Banada.
    fn poll_discord(&mut self, ctx: &egui::Context) {
        let repaint = ctx.clone();
        self.playtime.watch(!self.settings.get().skip_game_hours, || Box::new(move || repaint.request_repaint()));
        let shown = !self.settings.get().hide_from_discord;
        let playing = self.features.iter().find_map(|f| f.playing());
        self.game_watch.watch(shown && self.settings.get().discord_show_game, || {
            let ctx = ctx.clone();
            Box::new(move || ctx.request_repaint())
        });
        self.discord.show(discord_activity(shown, playing, self.game_watch.game(), !self.hidden, self.buddy_for_discord()));
        if self.discord.has_shown() && !self.settings.get().discord_hint_shown {
            self.notes.push(
                Level::Info,
                "Your Discord profile shows Banada",
                "Friends can see when you're in Banada or playing one of its packs. You can turn that off in Settings.",
            );
            self.settings.update(|s| s.discord_hint_shown = true);
        }
    }

    /// The buddy in the corner of the Discord picture: the web address of its
    /// picture, and its words ("Biscuit, Penguin"). `None` before they've met.
    fn buddy_for_discord(&self) -> Option<(String, String)> {
        let settings = self.settings.get();
        if !buddy::has_buddy(settings) {
            return None;
        }
        let b = buddy::of(settings).buddy;
        Some((
            format!("{}{}", discord::BUDDY_PICTURES, buddy_picture(&b)),
            format!("{}, {}", settings.buddy.name, buddy::of(settings).animal()),
        ))
    }

    /// The buddy's mood, days and hats, and its head in the tray.
    fn poll_buddy(&mut self, ctx: &egui::Context) {
        // Not swapped in front of the player: a pick that comes late waits
        // until the first meeting is over.
        if !self.buddy.just_met(&self.settings) {
            if let Some(pick) = self.content.buddy_pick(&buddy::picked_under(self.settings.get())) {
                self.settings.update(|s| s.buddy.pick = pick);
            }
        }
        // Nobody is announced at the door while Do Not Disturb is on.
        let visitor = self.friends.just_came().filter(|_| self.settings.get().may_disturb());
        let facts = buddy::facts(&self.features, &self.tasks, self.content.offline(), visitor.is_some());
        self.buddy.came_in(visitor);
        // Time together only counts while the player is looking, and not before
        // there is a buddy: the year wouldn't count that day's friends then.
        if !self.hidden && buddy::has_buddy(self.settings.get()) {
            self.buddy.meet(self.friends.others(), &mut self.settings);
        }
        self.buddy.clock(std::time::Instant::now(), self.hidden);
        self.buddy.poll(&facts, &self.features, &mut self.settings, &mut self.notes, !self.hidden);
        if self.hidden {
            self.games.hidden();
        } else if buddy::has_buddy(self.settings.get()) {
            let counting = in_entry(self.page, Page::Buddy) && kit::smooth::watched(ctx);
            if let Some(again) = self.games.poll(self.settings.get(), self.friends.others(), counting, &mut self.notes) {
                ctx.request_repaint_after(again);
            }
        }
        // After `hidden`: the seat it gives up is said at once.
        let cards = self.games.poll_table(ctx, self.friends.others(), self.friends.crown(), &mut self.notes);
        let holdem = self.games.poll_holdem(ctx, self.friends.others(), &mut self.notes);
        if cards || holdem {
            self.friends.ask_now();
        }
        if background::hush_over() && self.hidden {
            let body = "A few things came in while you were away. They're in Activity.";
            background::pop_up(self.settings.get(), "Welcome back", body, &self.show, ctx);
        }
        self.talk_news();
        self.table_news(ctx);
        self.room_news(ctx);
        self.jam_news(ctx);
        self.buddy.treats(self.games.happy, self.games.igloo.get().jar);
        self.cheer_news(ctx);
        let save = self.games.igloo.get();
        self.buddy.enveloped(save.rank.is_master() && save.envelope.is_some());
        let Some(tray) = &self.tray else { return };
        if !buddy::has_buddy(self.settings.get()) {
            if self.tray_shows.take().is_some() {
                let logo = kit::tray_icon();
                tray.set_picture(logo.rgba, logo.width);
                tray.set_words("Banada");
            }
            return;
        }
        let dressed = buddy::of(self.settings.get());
        let holding = matches!(self.buddy.mood, buddy::Mood::Update(_));
        let words = self.buddy.tray_line(&self.settings.get().buddy.name);
        let shown = self.tray_shows.as_ref();
        if shown.is_none_or(|(d, h, _)| (*d, *h) != (dressed, holding)) {
            const SIZE: u32 = 32;
            if let Some(rgba) = kit::buddy::tray_icon(&dressed, holding, SIZE) {
                tray.set_picture(rgba, SIZE);
            }
        }
        if shown.is_none_or(|(.., w)| *w != words) {
            tray.set_words(&words);
        }
        self.tray_shows = Some((dressed, holding, words));
    }

    /// The left navigation, folded down to its icons if the player likes.
    /// Folding slides it, and halfway there the one look fades into the other.
    fn nav_panel(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B)) {
            self.fold_sidebar(ui.ctx());
        }
        // In a narrow window (zoomed in) it folds by itself, unless the
        // player opens it there. That doesn't touch their setting.
        let narrow = narrow(ui.ctx());
        if !narrow {
            self.opened_narrow = false;
        }
        let folded = if narrow { !self.opened_narrow } else { self.settings.get().sidebar_folded };
        let time = if self.buddy.moves() { FOLDING } else { 0.0 };
        let open = ui.ctx().animate_bool_with_time_and_easing(
            egui::Id::unique("shell-nav-open"),
            !folded,
            time,
            egui::emath::easing::cubic_in_out,
        );
        let panel = egui::Panel::left("shell-nav")
            .exact_size(egui::lerp(NAV_FOLDED_WIDTH..=NAV_WIDTH, open))
            .resizable(false)
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| {
                let panel = ui.max_rect();
                ui.set_clip_rect(panel.intersect(ui.clip_rect()));
                // Each look keeps its own width while the panel slides, so
                // nothing in it is squeezed on the way.
                let full = open > 0.5;
                let (width, side) = if full { (NAV_WIDTH, 30.0) } else { (NAV_FOLDED_WIDTH, 10.0) };
                let inside = egui::Rect::from_min_max(
                    panel.min + egui::vec2(side, 6.0),
                    egui::pos2(panel.left() + width - side, panel.bottom() - space::L),
                );
                let look = egui::UiBuilder::new().id_salt(full).max_rect(inside).layout(egui::Layout::top_down(egui::Align::Min));
                let mut ui = ui.new_child(look);
                ui.set_opacity((open * 2.0 - 1.0).abs());
                ui.spacing_mut().item_spacing.y = 6.0;
                if full { self.nav_full(&mut ui) } else { self.nav_folded(&mut ui) }
            });
        // The sidebar's edge: a faint line.
        let edge = panel.response.rect;
        ui.painter().vline(
            edge.right(),
            edge.y_range(),
            egui::Stroke::new(1.0, kit::accent().gamma_multiply(0.2)),
        );
        panel.inner
    }

    fn fold_sidebar(&mut self, ctx: &egui::Context) {
        if narrow(ctx) {
            self.opened_narrow = !self.opened_narrow;
        } else {
            self.settings.update(|s| s.sidebar_folded = !s.sidebar_folded);
        }
    }

    /// The navigation from top to bottom, each section's entries together.
    fn nav_entries(&self) -> Vec<Entry> {
        let entry = |icon, label: &str, page, dot, group| Entry { icon, label: label.to_owned(), page, dot, group };
        // Something new to look at in Activity (not while looking at it).
        let unread = self.notes.unread() > 0 && self.page != Page::Activity;
        let activity_dot = unread || self.tasks.any_running();
        let update_dot = self.updates.available().is_some();
        let mut grouped: Vec<Entry> = self
            .features
            .iter()
            .enumerate()
            .map(|(i, f)| entry(f.icon(), f.title(), Page::Feature(i), false, f.group()))
            .collect();
        grouped.push(entry(kit::Icon::Pulse, "Game hours", Page::Hours, false, Some(Group::Play)));
        // A stable sort: within a section the order above stays. A feature
        // without a section comes first, under Home.
        grouped.sort_by_key(|e| e.group);

        let mut entries = vec![entry(kit::Icon::Home, "Home", Page::Home, false, None)];
        if buddy::has_buddy(self.settings.get()) {
            // The buddy's own line, right under Home: its page, its games and
            // its things.
            entries.push(entry(kit::Icon::Games, &games_label(&self.settings.get().buddy.name), Page::Buddy, false, None));
        }
        entries.append(&mut grouped);
        entries.push(entry(kit::Icon::Pulse, "Activity", Page::Activity, activity_dot, None));
        entries.push(entry(kit::Icon::Sliders, "Settings", Page::Settings, update_dot, None));
        entries
    }

    fn is_minecraft(&self, page: Page) -> bool {
        matches!(page, Page::Feature(i) if self.features[i].id() == "minecraft")
    }

    fn group_open(&self, group: Group) -> bool {
        self.settings.get().sidebar_groups.get(group.id()).copied().unwrap_or(group.open_at_first())
    }

    fn set_group_open(&mut self, group: Group, open: bool) {
        self.settings.update(|s| {
            s.sidebar_groups.insert(group.id().to_owned(), open);
        });
    }

    /// Open the section the page shown is in, so the sidebar says where the
    /// player is. They can close it again.
    fn open_group_of(&mut self, page: Page) {
        let group = self.nav_entries().into_iter().find(|e| in_entry(page, e.page)).and_then(|e| e.group);
        if let Some(group) = group.filter(|&g| !self.group_open(g)) {
            self.set_group_open(group, true);
        }
    }

    fn nav_full(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let mut nav = None;
        let logo = kit::logo(ui, NAV_LOGO).rect;
        let corner = egui::Rect::from_center_size(
            egui::pos2(ui.max_rect().right() - 10.0, logo.center().y),
            egui::Vec2::splat(32.0),
        );
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(corner));
        if kit::icon_button(&mut corner, kit::Icon::Sidebar, egui::Vec2::splat(32.0), "Fold the sidebar (Ctrl+B)").clicked() {
            self.fold_sidebar(ui.ctx());
        }
        let entries = self.nav_entries();
        let rows = nav_rows(&entries, |g| self.group_open(g), self.page);
        let inside = rows.iter().filter(|r| matches!(r, Row::Entry(i) if entries[*i].group.is_some())).count();
        // Every section open in the smallest window: the lines move closer.
        let gap = ui.spacing().item_spacing.y;
        let tightest = rows.len() as f32 * (NAV_ENTRY_MIN + gap) - inside as f32 * NAV_SUB_LESS;
        // What is left under the gap below the logo, added with the lines.
        let room = ui.available_height() - space::XL;
        if tightest > room - NAV_BOTTOM {
            ui.spacing_mut().item_spacing.y = 2.0;
        }
        let gap = ui.spacing().item_spacing.y;
        let height = nav_entry_height(room, gap, rows.len(), inside);
        let lines = rows.len() as f32 * (height + gap) - inside as f32 * NAV_SUB_LESS;
        // At the bottom: the app's version and when content was
        // last checked, in small mono capitals. Laid out first, so that the
        // lines get what is left and can't run into it.
        let footer = self.content.short_lines();
        let owner = self.owner();
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // Bottom-up: the last line first.
            for line in footer.iter().rev() {
                kit::mono_label(ui, line, 11.0, kit::pal::muted(), 0.06);
            }
            kit::mono_label(ui, concat!("Banada ", env!("CARGO_PKG_VERSION")), 11.0, kit::pal::muted(), 0.06);
            ui.add_space(space::M);
            // The buddy is on top of these, if there is room.
            if ui.available_height() - space::XL - lines > 170.0 && buddy::has_buddy(self.settings.get()) {
                nav = self.buddy.footer(ui, &self.settings, self.games.igloo.get(), self.page == Page::Buddy).or(nav.take());
                ui.add_space(space::M);
            }
            let help = ui.scope(|ui| self.help.nav_button(ui, &owner)).response.rect;
            if self.pointing() {
                tour::point_at(ui, help);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                // When tight the empty space under the logo goes first, and
                // then the lines close up. Zoomed in, they scroll.
                let tight = space::XL + lines > ui.available_height();
                ui.spacing_mut().item_spacing.y = if tight { 0.0 } else { gap };
                let height = if tight {
                    let each = (ui.available_height() + inside as f32 * NAV_SUB_LESS) / rows.len() as f32;
                    each.floor().clamp(NAV_ENTRY_MIN, height)
                } else {
                    ui.add_space(space::XL);
                    height
                };
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        // Numbers count the lines at the left edge, so closing a section
                        // doesn't renumber anything.
                        let mut number = 0;
                        for row in rows {
                            match row {
                                Row::Head { group, open, lit, dot } => {
                                    number += 1;
                                    if kit::nav_group(ui, number, group.label(), open, lit, dot, height).clicked() {
                                        self.set_group_open(group, !open);
                                    }
                                }
                                Row::Entry(i) => {
                                    let e = &entries[i];
                                    let here = in_entry(self.page, e.page);
                                    let response = if e.group.is_some() {
                                        kit::nav_sub_entry(ui, &e.label, here, e.dot, height - NAV_SUB_LESS)
                                    } else {
                                        number += 1;
                                        let label = match e.page {
                                            Page::Buddy => fit_games_label(ui, number, &self.settings.get().buddy.name),
                                            _ => e.label.clone(),
                                        };
                                        kit::nav_entry_sized(ui, Some(number), &label, here, e.dot, height)
                                    };
                                    if self.pointing() && self.is_minecraft(e.page) {
                                        tour::point_at(ui, response.rect);
                                    }
                                    if response.clicked() {
                                        nav = Some(Nav::Go(e.page));
                                    }
                                }
                            }
                        }
                    });
            });
        });
        nav
    }

    /// Only icons, each at the height it has in the full one.
    fn nav_folded(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let mut nav = None;
        let logo = ui.painter().layout_no_wrap("Banada".to_owned(), kit::script(NAV_LOGO), kit::pal::warm_white()).size().y;
        // A low window (zoomed in) has less above the icons.
        let low = ui.available_height() < NAV_FOLDED_LOW;
        let size = egui::vec2(ui.available_width(), if low { 32.0 } else { logo });
        if kit::icon_button(ui, kit::Icon::Sidebar, size, "Unfold the sidebar (Ctrl+B)").clicked() {
            self.fold_sidebar(ui.ctx());
        }
        ui.add_space(if low { space::S } else { space::XL });
        let entries = self.nav_entries();
        if low {
            ui.spacing_mut().item_spacing.y = 2.0;
        }
        let height = nav_entry_height(ui.available_height(), ui.spacing().item_spacing.y, entries.len(), 0);
        let owner = self.owner();
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if buddy::has_buddy(self.settings.get()) {
                nav = self.buddy.small_footer(ui, &self.settings, self.page == Page::Buddy).or(nav.take());
            }
            let help = ui.scope(|ui| self.help.nav_icon(ui, &owner)).response.rect;
            if self.pointing() {
                tour::point_at(ui, help);
            }
            // The icons get what is left, close up to fit in it, and scroll
            // rather than run into the buddy. All of them show, their section
            // open or not.
            let room = ui.available_height() / entries.len() as f32;
            if room < height + ui.spacing().item_spacing.y {
                ui.spacing_mut().item_spacing.y = 2.0;
            }
            let height = (room - ui.spacing().item_spacing.y).floor().clamp(NAV_ICON_MIN, height);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        for Entry { icon, label, page, dot, .. } in entries {
                            let response = kit::nav_icon(ui, icon, &label, in_entry(self.page, page), dot, height);
                            if self.pointing() && self.is_minecraft(page) {
                                tour::point_at(ui, response.rect);
                            }
                            if response.clicked() {
                                nav = Some(Nav::Go(page));
                            }
                        }
                    });
            });
        });
        nav
    }
}

/// Too narrow for the full sidebar beside a page.
fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < kit::zoom::NARROW
}

/// One page in the sidebar.
struct Entry {
    icon: kit::Icon,
    label: String,
    page: Page,
    /// Something new to see there.
    dot: bool,
    group: Option<Group>,
}

/// One line of the unfolded sidebar.
#[derive(Debug, PartialEq)]
enum Row {
    /// A section's head. `lit` and `dot`: it is closed and hides the page
    /// shown, or something new.
    Head { group: Group, open: bool, lit: bool, dot: bool },
    /// The entry with this index.
    Entry(usize),
}

/// The lines to draw: a head before each section, and its entries if open.
fn nav_rows(entries: &[Entry], open: impl Fn(Group) -> bool, current: Page) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut last = None;
    for (i, entry) in entries.iter().enumerate() {
        let Some(group) = entry.group else {
            rows.push(Row::Entry(i));
            last = None;
            continue;
        };
        let open = open(group);
        if last != Some(group) {
            let inside = || entries.iter().filter(move |e| e.group == Some(group));
            rows.push(Row::Head {
                group,
                open,
                lit: !open && inside().any(|e| in_entry(current, e.page)),
                dot: !open && inside().any(|e| e.dot),
            });
            last = Some(group);
        }
        if open {
            rows.push(Row::Entry(i));
        }
    }
    rows
}

/// The sidebar's line for the buddy and its games.
fn games_label(name: &str) -> String {
    format!("{name} & games")
}

/// `games_label` with the buddy's name cut short where the line, numbered
/// `number`, is too narrow for all of it.
fn fit_games_label(ui: &egui::Ui, number: usize, name: &str) -> String {
    let room = ui.available_width();
    let wide = |label: &str| ui.painter().layout_no_wrap(format!("{number:02}  {label}"), kit::mono(14.0), kit::pal::text()).size().x;
    let mut label = games_label(name);
    let mut kept = name.chars().count();
    while wide(&label) > room && kept > 1 {
        kept -= 1;
        let short: String = name.chars().take(kept).collect();
        label = games_label(&format!("{}…", short.trim_end()));
    }
    label
}

/// A page of the buddy's games and shops.
fn is_game(page: Page) -> bool {
    matches!(page, Page::GameNight | Page::Fair | Page::PolarPulse | Page::Igloo21 | Page::Holdem | Page::SnowRun | Page::Bricks | Page::Levels | Page::Pantry | Page::SnowMarket)
}

/// Is `current` the page of this sidebar entry? The buddy's entry stays lit on
/// every page of its games and shops.
fn in_entry(current: Page, entry: Page) -> bool {
    // Check my PC and Disk space are opened from Settings.
    current == entry || (entry == Page::Buddy && is_game(current)) || (entry == Page::Settings && matches!(current, Page::CheckPc | Page::Space))
}

/// In a low window the entries move closer together, clear of the bottom. The
/// buddy keeps its place there as long as that leaves them a fair height.
/// `inside` of the `lines` are a section's entries, which are `NAV_SUB_LESS`
/// lower than the height returned.
fn nav_entry_height(room: f32, gap: f32, lines: usize, inside: usize) -> f32 {
    let less = NAV_SUB_LESS * inside as f32;
    let height = |bottom: f32| (room - bottom + less) / lines as f32 - gap;
    let with_buddy = height(NAV_BOTTOM_BUDDY);
    let height = if with_buddy >= 32.0 { with_buddy } else { height(NAV_BOTTOM) };
    height.clamp(NAV_ENTRY_MIN, kit::NAV_ENTRY_HEIGHT)
}

/// Notes a frame that took so long the window didn't respond (a file dialog
/// does this too: the line before it usually says).
struct Stuck(std::time::Instant, &'static str);

impl Drop for Stuck {
    fn drop(&mut self) {
        let took = self.0.elapsed();
        if took >= std::time::Duration::from_secs(1) {
            crate::services::log::info(format!("the window didn't respond for {} while {}", banada_core::trace::secs(took), self.1));
        }
    }
}

/// On the title bar of a pretend friend's window, so it is never taken for
/// the real Banada.
fn pretend_mark(ui: &mut egui::Ui) {
    let Some(friend) = crate::services::pretend::get() else { return };
    ui.add_space(space::M);
    kit::badge(ui, &format!("Pretend friend: {}", friend.name), kit::Tone::Warn);
}

/// Takes the web links out of what a pretend friend's frame asks Windows.
struct NoLinks(egui::Context);

impl Drop for NoLinks {
    fn drop(&mut self) {
        if crate::services::pretend::on() {
            self.0.output_mut(|o| o.commands.retain(|c| !matches!(c, egui::OutputCommand::OpenUrl(_))));
        }
    }
}

/// The window as Windows knows it (its `HWND`).
fn window_number(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(window) => Some(window.hwnd.get()),
        _ => None,
    }
}

impl App {
    /// Previous, play or pause and next on the taskbar's preview, for what the
    /// music player shows (also on the games' pages, and while minimized). The
    /// same switch turns both off.
    fn taskbar_music(&mut self, ctx: &egui::Context) {
        let Some(taskbar) = &mut self.taskbar else { return };
        let on = !self.settings.get().skip_player;
        for command in taskbar.pressed() {
            if on {
                self.media.send(command);
                ctx.request_repaint();
            }
        }
        let track = if on { self.media.track() } else { None };
        taskbar.show(track.as_ref().map(Buttons::of));
    }
}

impl eframe::App for App {
    /// Runs before every frame, and also while the window is hidden in the
    /// tray: background work (checks, tasks, updates) and the tray's clicks.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let _watch = Stuck(std::time::Instant::now(), "working in the background");
        self.help.logic(ctx);
        #[cfg(feature = "ui-testing")]
        self.run_test_command(ctx);
        self.poll(ctx);
        let asks = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
        for ask in asks {
            match ask {
                TrayAsk::Open => self.show.raise(),
                TrayAsk::CheckNow => {
                    let repaint = ctx.clone();
                    self.content.check_now(move || repaint.request_repaint());
                }
                TrayAsk::Quit => self.quit(ctx),
            }
        }
        self.taskbar_music(ctx);
        self.desk_buddy(ctx);
        if self.show.take() {
            self.show_window(ctx);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Nobody stays connected to a PC where Banada isn't open.
        self.help.help.shut_down();
        // A slide on its way counts as far as it got.
        self.snow_run.left(&mut self.settings);
        self.count_slide();
        self.games.igloo.hand_over_shells();
        self.record_year();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _watch = Stuck(std::time::Instant::now(), "drawing");
        let ctx = ui.ctx().clone();
        // Links clicked on a pretend friend's pages open nothing. (A click is
        // drawn again at once, so this sees it before it leaves.)
        let _links = NoLinks(ctx.clone());
        // Only a window that can be seen is drawn. eframe shows one that was
        // started in the tray (`--tray`) at its first frame, whatever we asked.
        if self.hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        self.screen.look(ctx.input(|i| i.focused));
        kit::smooth::set(self.settings.get().graphics);
        if kit::roll::take_switch(ui.ctx()) {
            let on = kit::roll::in_words(ui.ctx());
            self.settings.update(|s| s.shells_in_words = on);
        }
        kit::roll::set_in_words(ui.ctx(), self.settings.get().shells_in_words);
        kit::smooth::rest_when_away(self.settings.get().rest_when_away);
        #[cfg(debug_assertions)]
        self.screenshot.poll(&ctx);
        if self.jam.asking() {
            // Taken out, so no text field gets it too.
            let copied = ctx.input_mut(|i| {
                let at = i.events.iter().position(|e| matches!(e, egui::Event::Paste(_)))?;
                match i.events.remove(at) {
                    egui::Event::Paste(text) => Some(text),
                    _ => None,
                }
            });
            if let Some(copied) = copied {
                self.jam.pasted(&copied, Instant::now());
                ctx.request_repaint();
            }
        }
        self.buddy.watch_input(&ctx);
        // The first meeting and Wrapped don't scroll: zoom leaves them their room.
        let fixed = self.buddy.door(self.settings.get()) == sign_in::Door::SignIn
            || self.buddy.has_the_window(&self.settings)
            || self.wrapped.is_open();
        let room = if fixed { kit::zoom::WHOLE_WINDOW } else { kit::zoom::ROOM };
        if !self.hidden {
            self.window_size.update(&ctx, &mut self.settings);
        }
        if let Some(zoom) = kit::zoom::update(&ctx, self.settings.get().zoom, room) {
            self.settings.update(|s| s.zoom = zoom);
        }

        // Closing mid-task would leave half-finished work behind (an install
        // can be recovered next launch, but it's kinder not to need that).
        // Closing the window normally keeps Banada in the tray (work goes on
        // there); the tray's Quit really ends it.
        let working = self.tasks.any_running();
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            if self.keeps_in_tray() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(&ctx);
            } else if working {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.close_blocked = true;
            }
        }
        if !working {
            self.close_blocked = false;
            if self.close_when_idle {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // The window has no Windows frame: this is its title bar.
        egui::Panel::top("shell-title-bar")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| kit::window::title_bar(ui, pretend_mark));

        // Closed for work: the owner's words and nothing else. Updates still
        // arrive (they are not part of what is closed).
        if let Some(message) = self.closed.message() {
            ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);
            closed_page(ui, message);
            kit::window::resize_edges(ui);
            return;
        }
        // The lights coming on for a buddy just met (or brought back), then
        // the simple Banada for who has none. Neither is asked about sharing
        // until there is a buddy.
        if self.reveal_waits() {
            self.reveal_ui(ui);
            return;
        }
        if simple::simple(self.settings.get()) {
            self.simple_ui(ui);
            return;
        }
        // The very first time, a parcel waits at the door: only that. Also
        // while a buddy that already hatched finds its aura.
        let door = self.buddy.door(self.settings.get()) == sign_in::Door::SignIn;
        if door || self.buddy.has_the_window(&self.settings) {
            ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);
            if door {
                sign_in::door_page(ui, &mut self.account, &mut self.settings);
            } else {
                self.buddy.first_meeting(ui, &mut self.settings, self.friends.taken());
            }
            kit::window::resize_edges(ui);
            return;
        }
        // Then, never on top of those: the sharing choices not asked yet.
        let unasked = optins::unseen(self.settings.get());
        if !unasked.is_empty() {
            ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);
            self.choices.show(ui, &mut self.settings, &unasked);
            kit::window::resize_edges(ui);
            return;
        }
        // Keys, clicks or the mouse moving on a game is playing with the buddy.
        if matches!(self.page, Page::GameNight | Page::SnowRun | Page::PolarPulse | Page::Igloo21 | Page::Holdem | Page::Bricks | Page::Levels)
            && ui.input(|i| i.focused && !i.events.is_empty())
        {
            self.buddy.at_play(&mut self.settings, &mut self.notes);
        }
        if matches!(self.page, Page::GameNight | Page::Fair | Page::Buddy | Page::SnowRun | Page::PolarPulse | Page::Igloo21 | Page::Holdem | Page::Bricks | Page::Levels | Page::Pantry | Page::SnowMarket) && !buddy::has_buddy(self.settings.get()) {
            self.go(Page::Home);
        }
        // A game or shop that has not opened yet (the page open last time).
        if !buddy::Opened::of(&self.settings.get().buddy).has(self.page) {
            self.go(Page::Buddy);
        }

        self.wrapped.refresh(self.settings.get());
        // The parcel may be waiting for the file to be written.
        if self.page == Page::Home && wrapped::edition(&crate::services::local_date()).is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(5));
        }
        // Wrapped has the whole window, without the sidebar.
        let wrapping = self.wrapped.is_open() && buddy::has_buddy(self.settings.get());

        // Igloo 21 takes the whole window, without the menu on the left.
        let mut nav = if wrapping || self.page == Page::Igloo21 { None } else { self.nav_panel(ui) };

        self.close_blocked_banner(ui);

        let owner = self.owner();
        self.help.show(ui, &owner, &mut self.notes);

        if !wrapping {
            if let Some(go) = self.update_banner(ui) {
                nav = Some(go);
            }
        }

        // The music player, under the page. Not under the games, which need the
        // room and the player's whole attention.
        if !wrapping && !self.settings.get().skip_player && !is_game(self.page) {
            if let Some(track) = self.media.track() {
                // Only with friends to share it with, and not while hiding.
                self.player.jam = may_host(self.settings.get(), self.friends.others()).then(|| self.jam.link().is_some());
                self.player.jam_note = self.jam.note();
                // Only for a signed-in friend: that is how the bot knows
                // whose voice channel to join.
                let signed_in = self.settings.get().account.as_ref().is_some_and(|a| a.approved);
                self.player.voice = signed_in.then(|| player::VoiceButton { busy: self.voice.busy(), note: self.voice.note() });
                if let Some(command) = self.player.show(ui, &track) {
                    self.media.send(command);
                    ctx.request_repaint();
                }
                if std::mem::take(&mut self.player.jam_pressed) {
                    if self.jam.link().is_some() {
                        self.jam.stop();
                    } else {
                        // Only the press reads the clipboard; it arrives as a paste.
                        self.jam.ask(Instant::now());
                        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                        ctx.request_repaint_after(std::time::Duration::from_millis(3100));
                    }
                    ctx.request_repaint();
                }
                if std::mem::take(&mut self.player.voice_pressed) {
                    let position = track.position(Instant::now()).map_or(0, |at| at.as_secs());
                    self.voice.ask(banada_core::voice::VoicePlay { title: track.title.clone(), artist: track.artist.clone(), position }, &ctx);
                    ctx.request_repaint();
                }
            }
        }

        // Mr. Walrus showing a new friend round, over the player.
        if !wrapping {
            if let Some(go) = self.walrus_tour(ui) {
                nav = Some(go);
            }
        }

        // The ground behind every page (pages draw on a transparent frame).
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);

        let page = self.page;
        let today = crate::services::local_date();
        let parcel = self.wrapped.parcel(self.settings.get(), &today);
        let shelf = self.wrapped.shelf(self.settings.get());
        let desk_away = self.desk_buddy.away();
        let App {
            features,
            tasks,
            notes,
            settings,
            updates,
            content,
            report,
            settings_tab,
            pc_check,
            disk_space,
            buddy,
            snow_run,
            games,
            friends,
            account,
            wrapped,
            past_help,
            media,
            ..
        } = self;
        let server_asleep = buddy::server_asleep(content.offline(), features);
        let mut cx = Cx {
            tasks,
            notes,
            settings,
            egui: &ctx,
        };
        match page {
            _ if wrapping => wrapped.show(ui, cx.settings, buddy.moves()),
            Page::Feature(i) => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ui, |ui| features[i].ui(ui, &mut cx));
            }
            Page::Home => {
                let playing = buddy::village_row::anybody_playing(media, friends.others());
                let burst = games.village.burst(cx.settings.get().may_disturb() && !friends.others().is_empty());
                nav = home::show(ui, features, &mut cx, content, buddy, games.igloo.get(), &games.stall.shelf(), friends, self.media.song(), self.jam.link().is_some(), account, parcel, playing, burst, games.haul(), games.room.new_at_the_table()).or(nav);
            }
            Page::Hours => hours_page::show(ui, &mut self.hours, cx.settings),
            Page::Activity => {
                let repaint = ctx.clone();
                past_help.look(move || repaint.request_repaint());
                activity::show(ui, &mut cx, past_help.sessions(), content.owner().unwrap_or("the owner"));
            }
            Page::CheckPc => nav = check_page::show(ui, pc_check, |ui| settings_page::report_card(ui, report, updates, content)).or(nav),
            Page::Space => space_page::show(ui, disk_space, cx.settings.get().prism_exe.clone()),
            Page::Settings => nav = settings_page::show(ui, &mut cx, settings_tab, updates, content, report, account, desk_away).or(nav),
            Page::Buddy => {
                let igloo = games.igloo.get();
                let wake = ctx.clone();
                let you = buddy::lineup::you(cx.settings.get(), igloo, friends.rides(), || crate::services::pc::card(move || wake.request_repaint()), media.song(), now_secs());
                nav = buddy.page(ui, cx.settings, friends, igloo, shelf, you).or(nav);
            }
            Page::SnowRun => nav = snow_run.show(ui, cx.settings, server_asleep, friends.others(), games.igloo.get().uses(kit::Item::RunTrail)).or(nav),
            Page::GameNight | Page::Fair | Page::PolarPulse | Page::Igloo21 | Page::Holdem | Page::Bricks | Page::Levels | Page::Pantry | Page::SnowMarket => {
                let moves = buddy.moves();
                nav = games.show(page, ui, cx.settings, friends.others(), friends.rides(), cx.notes, moves).or(nav);
            }
        }

        // "Carry them inside": the only one starts, several are shown.
        if let Some(Nav::BringUpdates) = nav {
            let waiting: Vec<_> = self
                .features
                .iter()
                .enumerate()
                .flat_map(|(i, f)| f.updates().into_iter().map(move |u| (i, u.entry_id)))
                .collect();
            nav = match <[_; 1]>::try_from(waiting) {
                Ok([(i, id)]) => Some(Nav::StartUpdate(i, id)),
                Err(_) => {
                    self.buddy.show_updates = true;
                    ctx.request_repaint();
                    None
                }
            };
        }

        match nav {
            Some(Nav::Go(page)) => self.go(page),
            Some(Nav::Unwrap) => {
                self.wrapped.unwrap();
                ctx.request_repaint();
            }
            Some(Nav::CollectHaul) => self.games.collect_haul(),
            Some(Nav::PcSeen) => {
                self.settings.update(|s| s.pc_watch.okay());
                ctx.request_repaint();
            }
            Some(Nav::Yard(change)) => {
                let shelf = self.games.stall.shelf();
                self.games.igloo.update(|s| change.apply(s, &games::stall_on_hand(&shelf)));
            }
            Some(Nav::Keepsake) => {
                self.wrapped.keepsake(self.settings.get());
                ctx.request_repaint();
            }
            Some(Nav::CardAction(i)) => {
                let App {
                    features,
                    tasks,
                    notes,
                    settings,
                    ..
                } = self;
                let mut cx = Cx {
                    tasks,
                    notes,
                    settings,
                    egui: &ctx,
                };
                if features[i].card_action(&mut cx) {
                    self.go(Page::Feature(i));
                }
            }
            Some(Nav::StartUpdate(i, entry_id)) => {
                let App {
                    features,
                    tasks,
                    notes,
                    settings,
                    ..
                } = self;
                let mut cx = Cx {
                    tasks,
                    notes,
                    settings,
                    egui: &ctx,
                };
                if features[i].start_update(&entry_id, &mut cx) {
                    self.go(Page::Feature(i));
                }
            }
            Some(Nav::Play(i, entry_id)) => {
                self.buddy.play_pressed();
                let App {
                    features,
                    tasks,
                    notes,
                    settings,
                    ..
                } = self;
                let mut cx = Cx {
                    tasks,
                    notes,
                    settings,
                    egui: &ctx,
                };
                if features[i].play(&entry_id, &mut cx) {
                    self.go(Page::Feature(i));
                }
            }
            Some(Nav::CheckContent) => {
                let repaint = ctx.clone();
                self.content.check_now(move || repaint.request_repaint());
            }
            Some(Nav::GiveShare) => {
                self.games.show_village();
                self.go(Page::SnowMarket);
            }
            Some(Nav::Rulings) => {
                self.games.room.side.open_rulings();
                self.go(Page::GameNight);
            }
            Some(Nav::LevelUp(levels)) => {
                self.games.igloo.update(|s| crate::games::levels::buy(s, levels));
                ctx.request_repaint();
            }
            Some(Nav::Wave(visit)) => {
                let ctx = ui.ctx().clone();
                self.friends.wave(&visit, move || ctx.request_repaint());
            }
            Some(Nav::SendVisit(key, treat)) => {
                let ctx = ctx.clone();
                self.friends.send_visit(&key, treat, move || ctx.request_repaint());
            }
            Some(Nav::JoinJam(link)) => crate::services::open_jam(&link),
            Some(Nav::StopJam) => {
                self.jam.stop();
                ctx.request_repaint();
            }
            Some(Nav::BringUpdates) | None => {}
        }

        // Last, so the window's edges sit on top of everything.
        kit::window::resize_edges(ui);
    }
}

/// What a finished task adds to the year. (Request help and Check my PC
/// aren't tasks; Banada updating itself doesn't go through here.)
fn year_event(deed: &Deed, doing: Option<Doing>) -> Option<Event> {
    match deed {
        Deed::Brought(_) => Some(match doing {
            Some(Doing::Installing) => Event::Installed,
            Some(Doing::Updating) => Event::Updated,
            _ => Event::Downloaded,
        }),
        Deed::Tool(Tool::Repair) => Some(Event::Repair),
        Deed::Tool(Tool::Send) => Some(Event::Send),
        _ => None,
    }
}

/// A buddy's picture in `assets/buddies/3d/`.
fn buddy_picture(b: &banada_core::buddy::Buddy) -> String {
    format!("{}-{}-{}.png", b.species.word(), b.glow.word(), b.accent.word())
}

/// What the Discord profile says: Banada's pack being played, else another
/// game on this PC (`game`, only there if the player opted in), else that
/// Banada is open. The last isn't said while Banada only waits in the tray.
fn discord_activity(
    shown: bool,
    playing: Option<features::Playing>,
    game: Option<Game>,
    open: bool,
    buddy: Option<(String, String)>,
) -> Option<discord::Activity> {
    if !shown {
        return None;
    }
    match playing {
        Some(game) => Some(discord::Activity {
            details: format!("Playing {}", game.name),
            state: game.detail,
            since: Some(game.since),
            buddy,
        }),
        None => match game {
            Some(game) => Some(discord::Activity {
                details: format!("Playing {}", game.name),
                state: String::new(),
                since: Some(game.since),
                buddy,
            }),
            None => open.then(|| discord::Activity { details: "In the app".into(), state: String::new(), since: None, buddy }),
        },
    }
}

/// Is there any point in listening for friends while the window is hidden, or
/// in sending what plays? Not when the site wouldn't show it.
fn shares_song(settings: &crate::services::settings::Settings) -> bool {
    settings.share_song && may_tell(settings)
}

/// Does what friends share go out from this PC at all?
fn may_tell(settings: &crate::services::settings::Settings) -> bool {
    !settings.appear_offline
        && !settings.skip_usage_id
        && !settings.sign_in_needed
        && settings.account.as_ref().is_none_or(|a| a.approved)
        && buddy::has_buddy(settings)
}

/// Who this PC is to the site: nobody, or a player who is in or still waiting.
fn access(settings: &crate::services::settings::Settings) -> Option<bool> {
    settings.account.as_ref().map(|a| a.approved)
}

/// Seconds since 1970.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What this PC is busy with, for the friends' lineup: only what Banada itself
/// knows. The most telling comes first (`Doing`'s order).
fn doing(help: bool, tasks: &Tasks, playing: bool) -> Option<Doing> {
    let help = help.then_some(Doing::GettingHelp);
    let playing = playing.then_some(Doing::Playing);
    tasks.running().filter_map(|t| t.doing).chain(help).chain(playing).min()
}

/// A friend's next Jam is no news for this long.
const JAM_AGAIN: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// May this PC share a Jam? Its card has to go out, to friends who may see it,
/// and not while hiding.
fn may_host(settings: &crate::services::settings::Settings, friends: &[banada_core::buddy::Friend]) -> bool {
    may_tell(settings) && !friends.is_empty()
}

/// The friends hosting a Jam: key, name and link.
pub fn hosts(friends: &[banada_core::buddy::Friend]) -> Vec<(String, String, banada_core::jam::JamLink)> {
    friends.iter().filter(|f| f.here).filter_map(|f| Some((f.key.clone(), buddy::lineup::owner(f).to_owned(), f.jam.clone()?))).collect()
}

/// Who sat down at a card table, in a title and a line.
fn sat_down_news(sat: &[(banada_core::buddy::Friend, CardTable)]) -> (String, String) {
    let who = match sat {
        [(one, _)] => format!("{} is", buddy::lineup::owner(one)),
        [(one, _), (two, _)] => format!("{} and {} are", buddy::lineup::owner(one), buddy::lineup::owner(two)),
        _ => format!("{} friends are", sat.len()),
    };
    let first = sat.first().map(|s| s.1);
    let (table, line) = match first.filter(|t| sat.iter().all(|s| s.1 == *t)) {
        Some(CardTable::Igloo21) => ("the Igloo 21 table", "Pull up a chair and play a round."),
        Some(CardTable::Holdem) => ("the Hold'em table", "There's a seat at Igloo Hold'em."),
        None => ("the card tables", "Pull up a chair."),
    };
    (format!("{who} at {table}"), line.into())
}

/// One notification per pack per new version, remembered in settings so
/// it isn't repeated on the next check or after a restart. With `toast`
/// (Banada is in the tray), each also gets a Windows pop-up.
fn announce_updates(features: &[Box<dyn Feature>], cx: &mut Cx, toast: Option<(&ShowRequest, &egui::Context)>) {
    let updates: Vec<_> = features.iter().flat_map(|f| f.updates()).collect();
    let due: Vec<_> = content::to_announce(&updates, &cx.settings.get().announced_updates)
        .into_iter()
        .cloned()
        .collect();
    for update in due {
        let body = if update.installed_version.is_empty() {
            format!("Version {} is available. Update it from Home.", update.available_version)
        } else {
            format!(
                "Version {} is available (you have {}). Update it from Home.",
                update.available_version, update.installed_version
            )
        };
        if let Some((show, ctx)) = toast {
            background::pop_up(
                cx.settings.get(),
                &format!("New version of {}", update.name),
                &format!("Version {} is ready. Click to open Banada and update.", update.available_version),
                show,
                ctx,
            );
        }
        cx.notes.push(Level::Info, format!("New version of {}", update.name), body);
        let key = content::announce_key(&update);
        cx.settings.update(|s| {
            s.announced_updates.insert(key, update.available_version.clone());
        });
    }
}

impl App {
    /// The buddy on the desktop: out when switched on (never with Do Not
    /// Disturb), and what was clicked on it.
    fn desk_buddy(&mut self, ctx: &egui::Context) {
        match self.desk_buddy.poll() {
            Some(Asked::Home) => self.settings.update(|s| s.desk_buddy = false),
            Some(Asked::Open) => self.show.raise(),
            None => {}
        }
        let settings = self.settings.get();
        let out = settings.desk_buddy && !crate::services::pretend::on() && settings.may_disturb() && !self.quitting && buddy::has_buddy(settings);
        self.desk_buddy.sync(out.then(|| buddy::of(settings)), || {
            let ctx = ctx.clone();
            Box::new(move || ctx.request_repaint())
        });
    }

    /// Closing hides the window instead of quitting (the player's setting,
    /// and only when there is a tray icon to come back from).
    /// The tour's bar, while one is on.
    fn walrus_tour(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let tour = self.settings.get().buddy.tour?;
        if !buddy::has_buddy(self.settings.get()) {
            return None;
        }
        if tour::owes_a_treat(tour, &self.settings.get().buddy, self.games.igloo.get()) {
            self.settings.update(|s| s.buddy.tour_treat = true);
            self.games.igloo.update(|s| s.sardines += 1);
        }
        let done = tour::done(tour, &self.settings.get().buddy, self.games.igloo.get());
        let done = self.tour.settled(ui.ctx(), tour.step, done);
        let owner = self.owner();
        let moves = self.buddy.moves();
        let save = &self.settings.get().buddy;
        let scene = tour::Scene {
            tour,
            done,
            page: self.page,
            name: &save.name,
            owner: &owner,
            paid_before: tour.step == tour::Step::End && !tour.gift,
            laid: tour::laid(tour, self.games.igloo.get()),
            moves,
        };
        let press = self.tour.bar(ui, &scene)?;
        ui.ctx().request_repaint();
        match press {
            tour::Press::Go(page) => Some(Nav::Go(page)),
            tour::Press::Next => self.tour_to(tour.step.next()?),
            tour::Press::Skip => self.tour_to(tour::Step::Skipped),
            tour::Press::Close => {
                self.settings.update(|s| s.buddy.tour = None);
                None
            }
        }
    }

    /// On to a step, and to where it is done.
    fn tour_to(&mut self, step: tour::Step) -> Option<Nav> {
        let mut next = tour::begin(step, self.games.igloo.get());
        match step {
            tour::Step::Cards => self.games.solo_table(),
            tour::Step::End if !self.settings.get().buddy.toured => {
                next.gift = true;
                // Marked first: rather never than twice.
                self.settings.update(|s| s.buddy.toured = true);
                self.games.igloo.update(|s| crate::games::economy::earn(s, tour::GIFT));
            }
            // What he points at must be in sight.
            tour::Step::Useful => {
                if let Some(i) = self.features.iter().position(|f| f.id() == "minecraft") {
                    self.open_group_of(Page::Feature(i));
                }
            }
            _ => {}
        }
        self.settings.update(|s| s.buddy.tour = Some(next));
        match step {
            tour::Step::Useful => Some(Nav::Go(Page::Home)),
            _ => step.page().map(Nav::Go),
        }
    }

    /// Is the tour pointing at the sidebar?
    fn pointing(&self) -> bool {
        self.settings.get().buddy.tour.is_some_and(|t| t.step == tour::Step::Useful)
    }

    fn keeps_in_tray(&self) -> bool {
        self.tray.is_some() && !self.settings.get().quit_on_close
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.hidden = true;
        // With Do Not Disturb on, the hint waits for another time.
        if !self.settings.get().tray_hint_shown
            && background::pop_up(
                self.settings.get(),
                "Banada is still running",
                "It's in the tray by the clock, and tells you about new versions. Right-click its icon to quit.",
                &self.show,
                ctx,
            )
        {
            self.settings.update(|s| s.tray_hint_shown = true);
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.hidden = false;
        ctx.request_repaint();
    }

    /// The tray's Quit. Work still running? Show the window and ask first.
    fn quit(&mut self, ctx: &egui::Context) {
        if self.tasks.any_running() {
            self.show_window(ctx);
            self.close_blocked = true;
        } else {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Closing was asked for while something runs.
    fn close_blocked_banner(&mut self, ui: &mut egui::Ui) {
        if self.close_blocked {
            egui::Panel::top("shell-close-blocked")
                .frame(
                    egui::Frame::new()
                        .fill(kit::pal::amber().gamma_multiply(0.06))
                        .stroke(egui::Stroke::new(1.0, kit::pal::amber().gamma_multiply(0.5)))
                        .inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
                )
                .show(ui, |ui| {
                    if self.close_when_idle {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Stopping safely… Banada closes as soon as it can.")
                                    .color(kit::pal::amber()),
                            );
                        });
                        return;
                    }
                    let (_, close_anyway) = kit::split_row(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new("Wait for the current task to finish, then close the app.")
                                    .color(kit::pal::amber()),
                            );
                        },
                        |ui| kit::secondary_button(ui, "Close anyway", true),
                    );
                    if close_anyway {
                        // Ask every task to stop where it safely can.
                        let ids: Vec<_> = self.tasks.running().map(|t| t.id).collect();
                        for id in ids {
                            self.tasks.cancel(id);
                        }
                        self.close_when_idle = true;
                    }
                });
        }
    }

    /// A thin bar at the top while a newer Banada is available or being
    /// installed. Returns where to go if "What's new" was pressed.
    fn update_banner(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let waiting = self.updates.ready_version();
        if waiting.is_none() && !self.updates.show_banner() {
            return None;
        }
        let mut nav = None;
        egui::Panel::top("shell-update")
            .frame(
                egui::Frame::new()
                    .fill(kit::accent().gamma_multiply(0.05))
                    .stroke(egui::Stroke::new(1.0, kit::accent().gamma_multiply(0.5)))
                    .inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
            )
            .show(ui, |ui| {
                if let Some(version) = &waiting {
                    ui.label(
                        RichText::new(format!(
                            "Banada {version} is ready. It will restart to update when the current task finishes."
                        ))
                        .color(kit::pal::text()),
                    );
                    return;
                }
                let Some(release) = self.updates.available() else { return };
                let version = release.version.clone();
                let busy = self.updates.busy();
                let (whats_new, (later, start)) = kit::split_row(
                    ui,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("Banada {version} is available.")).color(kit::pal::text()));
                            kit::link(ui, "What's new", kit::accent(), true)
                        })
                        .inner
                    },
                    |ui| {
                        // Right to left: the first button added is the rightmost.
                        let later = kit::small_button(ui, "Later", true);
                        let start = kit::small_button(ui, crate::services::updates::action_label(), !busy);
                        (later, start)
                    },
                );
                if whats_new {
                    self.settings_tab = settings_page::Tab::Updates;
                    nav = Some(Nav::Go(Page::Settings));
                }
                if later {
                    self.updates.dismiss();
                }
                if start {
                    self.updates.start(&mut self.tasks);
                }
            });
        nav
    }
}

/// The frame every shell page sits in: transparent, over the ground the
/// shell paints; the margins are inside `kit::page_scroll`, so the
/// scroll bar is at the window's edge.
fn page_frame() -> egui::Frame {
    egui::Frame::new()
}

/// The whole window while Banada is closed for work.
fn closed_page(ui: &mut egui::Ui, message: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        ui.label(egui::RichText::new(message).size(22.0).color(kit::pal::text()));
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Your buddy and your things are safe.").color(kit::pal::muted()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::ContentUpdate;

    /// A feature that only reports updates.
    struct Fake(&'static str, Vec<(&'static str, &'static str)>);

    impl Feature for Fake {
        fn id(&self) -> &'static str {
            self.0
        }
        fn title(&self) -> &str {
            self.0
        }
        fn card(&self) -> features::Card {
            features::Card {
                title: String::new(),
                status: String::new(),
                badge: None,
                action: None,
            }
        }
        fn ui(&mut self, _: &mut egui::Ui, _: &mut Cx) {}
        fn updates(&self) -> Vec<ContentUpdate> {
            self.1
                .iter()
                .map(|(id, version)| ContentUpdate {
                    feature_id: self.0,
                    entry_id: (*id).into(),
                    name: (*id).into(),
                    installed_version: "1.0.0".into(),
                    available_version: (*version).into(),
                    download_bytes: None,
                    summary: String::new(),
                    notes: None,
                    action: "Update".into(),
                    problem: None,
                    busy: None,
                })
                .collect()
        }
    }

    #[test]
    fn closed_sections_hide_their_entries_but_not_their_news() {
        let entry = |page, dot, group| Entry { icon: kit::Icon::Home, label: String::new(), page, dot, group };
        let entries = [
            entry(Page::Home, false, None),
            entry(Page::Buddy, false, None),
            entry(Page::Feature(0), false, Some(Group::Play)),
            entry(Page::Feature(1), true, Some(Group::Tools)),
            entry(Page::Settings, false, None),
        ];
        let head = |group, open, lit, dot| Row::Head { group, open, lit, dot };

        // Open: the head says nothing itself, its entries do.
        assert_eq!(
            nav_rows(&entries, |_| true, Page::Feature(1)),
            [
                Row::Entry(0),
                Row::Entry(1),
                head(Group::Play, true, false, false),
                Row::Entry(2),
                head(Group::Tools, true, false, false),
                Row::Entry(3),
                Row::Entry(4),
            ]
        );
        // Closed: the head carries the dot, and is lit over the page shown.
        assert_eq!(
            nav_rows(&entries, |_| false, Page::Feature(0)),
            [Row::Entry(0), Row::Entry(1), head(Group::Play, false, true, false), head(Group::Tools, false, false, true), Row::Entry(4)]
        );
        // The buddy's line is lit from its games, in no section.
        assert!(in_entry(Page::SnowRun, Page::Buddy) && !in_entry(Page::SnowRun, Page::Home));
    }

    #[test]
    fn a_long_buddy_name_is_cut_and_keeps_the_games() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        ctx.run_ui(Default::default(), |ui| {
            ui.set_width(200.0);
            assert_eq!(fit_games_label(ui, 2, "Biscuit"), "Biscuit & games");
            let cut = fit_games_label(ui, 2, "Sir Biscuit of the Northern Ice");
            assert!(cut.starts_with("Sir") && cut.ends_with("… & games"), "{cut}");
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn a_finished_task_counts_as_what_it_was() {
        let brought = Deed::Brought("kit".into());
        assert_eq!(year_event(&brought, Some(Doing::Installing)), Some(Event::Installed));
        assert_eq!(year_event(&brought, Some(Doing::Updating)), Some(Event::Updated));
        assert_eq!(year_event(&brought, None), Some(Event::Downloaded));
        assert_eq!(year_event(&Deed::Tool(Tool::Repair), None), Some(Event::Repair));
        assert_eq!(year_event(&Deed::Tool(Tool::Send), None), Some(Event::Send));
        assert_eq!(year_event(&Deed::Slide, None), None);
    }

    #[test]
    fn every_buddy_has_a_picture_for_discord() {
        use banada_core::buddy::{Buddy, Glow, Species};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/buddies/3d");
        for &species in Species::ALL {
            for &glow in Glow::ALL {
                for &accent in Glow::ALL {
                    let name = buddy_picture(&Buddy { species, glow, accent, ..Buddy::of("x") });
                    assert!(dir.join(&name).is_file(), "{name}: run write_buddy_pictures in ui/src/buddy.rs");
                }
            }
        }
    }

    #[test]
    fn discord_shows_the_pack_first_then_another_game() {
        let pack = || Some(features::Playing { name: "The Pack".into(), detail: "Minecraft 26.4".into(), since: 5 });
        let other = || Some(Game { name: "Valheim".into(), since: 9 });
        let says = |shown, pack, game, open| discord_activity(shown, pack, game, open, None).map(|a| (a.details, a.since));
        assert_eq!(says(true, pack(), None, true), Some(("Playing The Pack".into(), Some(5))));
        // Playing with Banada in the tray still counts; just sitting there doesn't.
        assert_eq!(says(true, pack(), None, false), Some(("Playing The Pack".into(), Some(5))));
        assert_eq!(says(true, None, None, true), Some(("In the app".into(), None)));
        assert_eq!(says(true, None, None, false), None);
        // Another game, also from the tray; Banada's own pack wins.
        assert_eq!(says(true, None, other(), false), Some(("Playing Valheim".into(), Some(9))));
        assert_eq!(says(true, None, other(), true), Some(("Playing Valheim".into(), Some(9))));
        assert_eq!(says(true, pack(), other(), true), Some(("Playing The Pack".into(), Some(5))));
        assert_eq!(says(false, pack(), other(), true), None);
        let corner = Some(("https://example.com/b.png".to_owned(), "Biscuit".to_owned()));
        let shown = discord_activity(true, None, other(), false, corner.clone()).unwrap();
        assert_eq!(shown.buddy, corner);
    }

    #[test]
    fn friends_see_what_the_pc_is_busy_with_unless_hidden() {
        let mut tasks = Tasks::new(Arc::new(|| {}));
        assert_eq!(doing(false, &tasks, false), None);
        assert_eq!(doing(false, &tasks, true), Some(Doing::Playing));
        // A task friends don't hear about, then one they do.
        tasks.track("Removing kit", None);
        assert_eq!(doing(false, &tasks, false), None);
        let task = tasks.track("Install kit", None);
        tasks.shows_as(task, Doing::Updating);
        assert_eq!(doing(false, &tasks, true), Some(Doing::Updating));
        assert_eq!(doing(true, &tasks, true), Some(Doing::GettingHelp));
        tasks.finish(task, Ended::Finished("Done.".into()));
        assert_eq!(doing(false, &tasks, false), None);

        let (mut settings, _) = SettingsStore::open(None);
        settings.update(|s| {
            s.buddy.name = "Biscuit".into();
            s.install_id = "0123456789abcdef0123456789abcdef".into();
        });
        let sent = |s: &SettingsStore| {
            let post = buddy::post(s.get(), Some(Doing::Playing));
            (post.card.is_some(), post.appear_offline, post.status)
        };
        assert_eq!(sent(&settings), (true, false, Some(Doing::Playing)));
        settings.update(|s| s.appear_offline = true);
        assert_eq!(sent(&settings), (true, true, None));
    }

    /// Each mood from what really causes it, not from a made-up mood.
    #[test]
    fn the_buddys_mood_follows_what_happens() {
        use crate::services::deeds::Deed;
        use buddy::Mood;
        let mut tasks = Tasks::new(Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (mut settings, _) = SettingsStore::open(None);
        settings.update(|s| s.buddy.name = "Biscuit".into());
        let mut pal = buddy::BuddyUi::default();
        let mut features: Vec<Box<dyn Feature>> = vec![Box::new(Fake("mods", vec![]))];
        let mut feels = |features: &[Box<dyn Feature>], tasks: &mut Tasks, site_off, friend_in| {
            // As `App::poll` does it.
            for (task, ended) in tasks.poll() {
                pal.task_ended(matches!(ended, Ended::Failed(_)));
                if let (Ended::Finished(_), Some(deed)) = (&ended, &task.deed) {
                    pal.did(deed, &mut settings, &mut notes);
                }
            }
            pal.poll(&buddy::facts(features, tasks, site_off, friend_in), features, &mut settings, &mut notes, true);
            (pal.mood, settings.get().buddy.extra)
        };
        assert_eq!(feels(&features, &mut tasks, false, false).0, Mood::UpToDate);
        assert_eq!(feels(&features, &mut tasks, true, false).0, Mood::ServerAsleep);
        assert_eq!(feels(&features, &mut tasks, false, true).0, Mood::FriendIn);
        features[0] = Box::new(Fake("mods", vec![("kit", "1.1.0")]));
        assert_eq!(feels(&features, &mut tasks, false, false).0, Mood::Update(1));
        // The update fails: worried, and nothing gained. Then it works.
        let task = tasks.track("Install kit", None);
        tasks.counts_as(task, Deed::Brought("kit".into()));
        tasks.update(task, Some(0.5), "Downloading");
        assert_eq!(feels(&features, &mut tasks, false, false).0, Mood::Installing(Some(0.5)));
        tasks.finish(task, Ended::Failed("No room.".into()));
        assert_eq!(feels(&features, &mut tasks, false, false), (Mood::Broke, 0));
        let task = tasks.track("Install kit", None);
        tasks.counts_as(task, Deed::Brought("kit".into()));
        tasks.finish(task, Ended::Finished("Done.".into()));
        features[0] = Box::new(Fake("mods", vec![]));
        assert_eq!(feels(&features, &mut tasks, false, false), (Mood::UpToDate, 4));
    }

    #[test]
    fn updates_from_every_feature_are_announced_once() {
        let mut tasks = Tasks::new(Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (mut settings, _) = SettingsStore::open(None);
        let ctx = egui::Context::default();
        let mut cx = Cx {
            tasks: &mut tasks,
            notes: &mut notes,
            settings: &mut settings,
            egui: &ctx,
        };
        // The same pack id in two features is two different things.
        let mut features: Vec<Box<dyn Feature>> = vec![
            Box::new(Fake("mods", vec![("kit", "1.1.0")])),
            Box::new(Fake("downloads", vec![("kit", "2.0.0")])),
        ];
        announce_updates(&features, &mut cx, None);
        announce_updates(&features, &mut cx, None);
        let titles: Vec<String> = cx.notes.newest_first().map(|n| n.title.clone()).collect();
        assert_eq!(titles, ["New version of kit", "New version of kit"]);
        assert_eq!(cx.settings.get().announced_updates.len(), 2);

        // A newer version of one of them: one more notification.
        features[0] = Box::new(Fake("mods", vec![("kit", "1.2.0")]));
        announce_updates(&features, &mut cx, None);
        announce_updates(&features, &mut cx, None);
        assert_eq!(cx.notes.newest_first().count(), 3);
        assert!(cx.notes.newest_first().next().unwrap().body.contains("1.2.0"));
    }
}
