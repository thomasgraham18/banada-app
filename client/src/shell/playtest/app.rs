//! The guest's Banada: the games, the buddy's drawing and sound, app updates
//! and the playtest's own thread.

use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use banada_core::{
    playtest::{Place, Stats},
    shells::Shells,
};
use banada_ui::{self as kit, space, TITLE_BAR_HEIGHT};
use eframe::egui::{self, Align2, Margin, RichText};

use super::{
    gate::{self, Door},
    get_help, guest, may, screens, set_covered, set_guest, spot, tell, title, PAGES,
};
use crate::{
    games::{economy, save::IglooSave},
    services::{
        background::ShowRequest,
        card_sounds, clicks, igloo_sound,
        notify::Notifications,
        playtest::{self as service, site::{Checked, Heard, Joined, Noted, Say, Site}, stats::Tracker, Kept},
        plinko_sounds,
        settings::SettingsStore,
        volumes::Kind,
        table_music,
        tasks::Tasks,
        updates::Updates,
        voices,
    },
    shell::{buddy, games, sound_panel, window_size, Nav, Page},
};

/// Numbers go to Thomas this often, when they changed.
const SEND_EVERY: Duration = Duration::from_secs(120);
/// And this soon when they went elsewhere. The site takes none within 10 s.
const SEND_MOVED: Duration = Duration::from_secs(12);
/// A join that found the playtest closed, or didn't know them, is tried again.
const JOIN_AGAIN: Duration = Duration::from_secs(60);
/// Once it is over for them, far less often.
const JOIN_AGAIN_GONE: Duration = Duration::from_secs(10 * 60);
const TOAST: Duration = Duration::from_secs(5);
/// Said when their shells come back.
const AGAIN: &str = "There we are. A few shells and a clean slate. Off you go.";
pub(super) const SENT: &str = "Sent. Thomas gets it right away.";

fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub struct PlaytestApp {
    data: PathBuf,
    pub(super) kept: Kept,
    /// As on disk.
    written: Kept,
    pub(super) settings: SettingsStore,
    games: games::Games,
    /// Never shown: what the games and updates note is not for a guest.
    notes: Notifications,
    tasks: Tasks,
    updates: Updates,
    window_size: window_size::WindowSize,
    /// Raised by a second start.
    show: ShowRequest,
    page: Page,
    site: Site,
    /// The site knows this run by its token.
    pub(super) joined: bool,
    pub(super) form: screens::Form,
    tell: tell::Tell,
    get_help: get_help::GetHelp,
    /// The site's token, as this run holds it.
    token: Option<String>,
    tracker: Tracker,
    sent: (Stats, Instant),
    /// When a hand was last seen being played.
    busy_at: Option<Instant>,
    broke_at: Option<Instant>,
    join_at: Option<Instant>,
    /// The name of the last join, to try it again.
    asked_as: String,
    toast: Option<(&'static str, Instant)>,
    #[cfg(feature = "ui-testing")]
    control: crate::shell::test_control::Control,
}

impl PlaytestApp {
    pub fn new(cc: &eframe::CreationContext<'_>, show: ShowRequest) -> Self {
        let data = crate::services::dirs::data_dir().unwrap_or_else(|_| std::env::temp_dir().join("banada-playtest"));
        let (mut settings, _) = SettingsStore::open(Some(data.clone()));
        kit::set_theme(settings.get().theme);
        kit::setup(&cc.egui_ctx);
        set_guest(&cc.egui_ctx);
        crate::services::apply_usage_setting(&mut settings);
        let mut games = games::Games::new(Some(data.clone()), &mut settings);
        games.room.for_guest();
        buddy::give_guest(&mut settings);

        let mut kept = Kept::read(&data).unwrap_or_default();
        Tracker::opened(&mut kept);
        let token = service::token(&data);
        // What an interrupted help session left in RustDesk's settings.
        crate::services::help::clean_up();
        let held = token.clone();
        let wake = {
            let ctx = cc.egui_ctx.clone();
            move || ctx.request_repaint()
        };
        let joined = token.is_some() && kept.begun;
        let id = crate::services::client_id().expect("set just above");
        let site = Site::start(crate::services::site_url(), id, token, wake.clone());
        let mut form = screens::Form::default();
        // Without a token (it couldn't be kept), the same name joins again.
        if !joined && kept.begun && !kept.name.is_empty() {
            if let Some(code) = kept.code() {
                site.say(Say::Join { code: code.as_str().to_owned(), name: kept.name.clone() });
                form.asking = true;
            }
        }
        let tasks = {
            let ctx = cc.egui_ctx.clone();
            Tasks::new(std::sync::Arc::new(move || ctx.request_repaint()))
        };
        let mut notes = Notifications::default();
        crate::services::updates::report_unfinished(&mut notes);
        PlaytestApp {
            data,
            written: Kept::default(),
            kept,
            settings,
            games,
            notes,
            tasks,
            updates: Updates::default(),
            window_size: Default::default(),
            show,
            page: PAGES[0],
            site,
            joined,
            form,
            tell: Default::default(),
            get_help: Default::default(),
            token: held,
            tracker: Default::default(),
            sent: (Stats::default(), Instant::now()),
            busy_at: None,
            broke_at: None,
            join_at: None,
            asked_as: String::new(),
            toast: None,
            #[cfg(feature = "ui-testing")]
            control: crate::shell::test_control::Control::start(&cc.egui_ctx),
        }
    }

    fn unit(save: &IglooSave) -> Shells {
        economy::bet_unit(save)
    }

    fn place(&self) -> Place {
        match self.page {
            Page::Igloo21 => Place::Igloo21,
            Page::Holdem => Place::Holdem,
            Page::Plinko => Place::Plinko,
            _ => Place::Room,
        }
    }

    /// A hand is being played, or only just ended.
    fn busy(&self) -> bool {
        self.busy_at.is_some_and(|at| at.elapsed() < gate::SEEN)
    }

    fn door(&self) -> Door {
        gate::door(&self.kept, unix(), self.busy())
    }

    /// Only the list's pages are gone to.
    fn go(&mut self, page: Page) {
        if may(page) && page != self.page {
            self.games.left(self.page);
            self.page = page;
            // Said of the page they left.
            self.toast = self.toast.filter(|(words, _)| *words != SENT);
        }
    }

    pub(super) fn join(&mut self, code: &str, name: &str) {
        self.form.asking = true;
        self.form.said = None;
        self.join_at = None;
        self.asked_as = name.to_owned();
        self.site.say(Say::Join { code: code.to_owned(), name: name.to_owned() });
    }

    fn joined_answer(&mut self, answer: Joined) {
        self.form.asking = false;
        let again = self.kept.begun && !self.kept.name.is_empty();
        if answer != Joined::Unreachable {
            self.kept.unreachable_since = 0;
        }
        let in_a_minute = Some(Instant::now() + JOIN_AGAIN);
        match answer {
            Joined::Yes { token, name } => {
                service::keep_token(&self.data, Some(&token));
                self.token = Some(token);
                self.joined = true;
                self.form.said = None;
                gate::here(&mut self.kept, true);
                self.kept.name = name.clone();
                // Their 1,000, once.
                if !self.kept.begun {
                    self.games.igloo.update(|s| s.shells = Shells::from(gate::START));
                    self.kept.begun = true;
                }
                self.settings.update(|s| s.buddy.name = name);
                self.site.say(Say::Check);
            }
            // A guest the site no longer takes was removed.
            Joined::Refused if again => {
                gate::gone(&mut self.kept, unix());
                self.join_at = Some(Instant::now() + if self.kept.removed { JOIN_AGAIN_GONE } else { JOIN_AGAIN });
            }
            Joined::Refused => {
                self.form.refused = true;
                self.form.said = Some(screens::WRONG_CODE.to_owned());
            }
            Joined::Closed => {
                self.form.said = Some(screens::CLOSED_NOW.to_owned());
                if again {
                    gate::here(&mut self.kept, false);
                }
                self.join_at = in_a_minute;
            }
            Joined::Name(why) => self.form.said = Some(why),
            Joined::TooMany => {
                self.form.said = Some(screens::TOO_MANY.to_owned());
                self.join_at = in_a_minute.filter(|_| again);
            }
            Joined::Unreachable => {
                // The thread tries again by itself.
                self.form.asking = true;
                self.form.said = Some(screens::OFFLINE.to_owned());
                if self.kept.unreachable_since == 0 {
                    self.kept.unreachable_since = unix();
                }
            }
        }
    }

    fn hear(&mut self) {
        while let Some(heard) = self.site.heard() {
            match heard {
                Heard::Joined(answer) => self.joined_answer(answer),
                Heard::Checked(Checked::Here { open, name }) => {
                    gate::here(&mut self.kept, open);
                    // Thomas can rename somebody.
                    if !name.is_empty() && name != self.kept.name {
                        self.kept.name = name.clone();
                        self.settings.update(|s| s.buddy.name = name);
                    }
                }
                Heard::Checked(Checked::Gone) => gate::gone(&mut self.kept, unix()),
                Heard::Checked(Checked::Unreachable) => {
                    if self.kept.unreachable_since == 0 {
                        self.kept.unreachable_since = unix();
                    }
                }
                Heard::Checked(Checked::Busy) => {}
                Heard::Noted(Noted::Sent) => {
                    if self.tell.sent() {
                        self.toast = Some((SENT, Instant::now()));
                    }
                }
                Heard::Noted(Noted::Not(why)) => self.tell.failed(why),
            }
        }
        if self.join_at.is_some_and(|at| Instant::now() >= at) {
            self.join_at = None;
            // A first join is only tried again while its answer still stands:
            // not once they type something else.
            let again = self.kept.begun && !self.kept.name.is_empty();
            let waiting = again || self.form.said.as_deref() == Some(screens::CLOSED_NOW);
            if let Some(code) = self.kept.code().filter(|_| !self.joined && waiting) {
                let name = if again { self.kept.name.clone() } else { self.asked_as.clone() };
                self.join(code.as_str(), &name);
            }
        }
    }

    /// Nothing a guest can't have: no gift of the Walrus's, no treats.
    fn keep_plain(&mut self) {
        let save = self.games.igloo.get();
        if !save.today.walrus || save.sardines + save.salmon + save.jellies > 0 {
            self.games.igloo.update(|s| {
                s.today.walrus = true;
                (s.sardines, s.salmon, s.jellies) = (0, 0, 0);
            });
        }
    }

    /// Their shells come back when they can pay no bet.
    fn refill(&mut self, ctx: &egui::Context) {
        let save = self.games.igloo.get();
        if !self.kept.begun || !gate::broke(save, Self::unit(save)) {
            self.broke_at = None;
            return;
        }
        let at = *self.broke_at.get_or_insert_with(Instant::now);
        let left = gate::SEEN.saturating_sub(at.elapsed());
        if left.is_zero() {
            let place = self.place();
            self.games.igloo.update(|s| s.shells = Shells::from(gate::START));
            self.tracker.broke(&mut self.kept, place, self.games.igloo.get());
            self.toast = Some((AGAIN, Instant::now()));
            self.broke_at = None;
        } else {
            ctx.request_repaint_after(left);
        }
    }

    fn count(&mut self, ctx: &egui::Context) {
        if !self.kept.begun {
            return;
        }
        let (now, input, focused) = ctx.input(|i| (i.time, !i.events.is_empty(), i.focused && i.viewport().minimized != Some(true)));
        let place = self.place();
        if self.door() == Door::Room {
            self.tracker.tick(&mut self.kept, place, now, input, focused);
        }
        let save = self.games.igloo.get();
        self.tracker.watch(&mut self.kept, save, Self::unit(save));
        let at = |stats: &Stats| stats.last.map(|l| l.at);
        let wait = if at(&self.sent.0) == at(&self.kept.stats) { SEND_EVERY } else { SEND_MOVED };
        if self.joined && self.sent.1.elapsed() >= wait && self.sent.0 != self.kept.stats {
            self.sent = (self.kept.stats.clone(), Instant::now());
            self.site.say(Say::Stats(Box::new(self.kept.stats.clone())));
        }
    }

    fn save(&mut self) {
        if self.kept != self.written && self.kept.write(&self.data).is_ok() {
            self.written = self.kept.clone();
        }
    }

    fn sounds(&mut self, ctx: &egui::Context) {
        let s = self.settings.get();
        let (cards, chips) = (s.heard(Kind::Cards), s.heard(Kind::Chips));
        let looking = ctx.input(|i| i.focused && i.viewport().minimized != Some(true));
        let room = self.door() == Door::Room;
        let at_igloo = room && self.page == Page::Igloo21;
        let at_poker = room && self.page == Page::Holdem;
        card_sounds::tick(ctx, cards, chips, at_igloo);
        plinko_sounds::tick(ctx, s.heard(Kind::Games));
        let volume = s.heard(Kind::Music).filter(|_| looking && room);
        // Igloo 21 has a song of its own, where this build has it.
        let song = at_igloo && igloo_sound::has_song();
        let table = matches!(self.page, Page::Igloo21 | Page::Holdem | Page::Plinko) && !song;
        let notch = volume.filter(|_| !table || !s.skip_table_music).filter(|_| !song);
        let talking = voices::talking(ctx.input(|i| i.time));
        let lift = if self.page == Page::Plinko { table_music::AT_PLINKO } else { 1.0 };
        table_music::tick(ctx, notch, lift, !table && s.pause_music, talking);
        igloo_sound::talk(talking);
        let fire = s.heard(Kind::Fire).filter(|_| looking && !s.skip_room_sound);
        let want = room.then(|| igloo_sound::Want {
            song: volume.filter(|_| at_igloo && !s.skip_table_music),
            room: fire,
            hits: chips.filter(|_| at_igloo || at_poker),
            cards: cards.filter(|_| at_igloo || at_poker),
            table: at_igloo || at_poker,
        });
        igloo_sound::tick(ctx, want);
        voices::tick(ctx, s.heard(Kind::Voices).filter(|_| looking), false);
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        let waiting = self.updates.ready_version();
        if waiting.is_none() && !self.updates.show_banner() {
            return;
        }
        egui::Panel::top("shell-update")
            .frame(egui::Frame::new().fill(kit::accent().gamma_multiply(0.05)).inner_margin(Margin::symmetric(space::L as i8, space::S as i8)))
            .show(ui, |ui| {
                if let Some(version) = &waiting {
                    ui.label(RichText::new(format!("Banada {version} is ready. It will restart to update.")).color(kit::pal::text()));
                    return;
                }
                let Some(version) = self.updates.available().map(|r| r.version.clone()) else { return };
                let busy = self.updates.busy();
                let (_, (later, start)) = kit::split_row(
                    ui,
                    |ui| ui.label(RichText::new(format!("Banada {version} is available.")).color(kit::pal::text())),
                    |ui| (kit::small_button(ui, "Later", true), kit::small_button(ui, crate::services::updates::action_label(), !busy)),
                );
                if later {
                    self.updates.dismiss();
                }
                if start {
                    self.updates.start(&mut self.tasks);
                }
            });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((words, at)) = self.toast else { return };
        let left = TOAST.saturating_sub(at.elapsed());
        if left.is_zero() {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(left);
        let screen = ctx.content_rect();
        // Where the page says it is clear, else by "Tell Thomas", which every
        // page keeps clear; with neither, in the middle, a little low.
        let (pivot, at) = match (spot(ctx), title(ctx)) {
            (Some(at), _) => (Align2::CENTER_BOTTOM, at - egui::vec2(0.0, 5.0)),
            (None, Some(title)) => {
                let key = tell::key_at(screen, title).0;
                match self.page {
                    Page::GameNight => (Align2::LEFT_BOTTOM, key.left_top() - egui::vec2(0.0, 9.0)),
                    _ => (Align2::LEFT_TOP, egui::pos2(title.left(), key.bottom() + 5.0)),
                }
            }
            _ => (Align2::CENTER_CENTER, screen.center() + egui::vec2(0.0, screen.height() * 0.12)),
        };
        egui::Area::new(egui::Id::unique("playtest-toast"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(at)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(kit::look().ground)
                    .stroke(egui::Stroke::new(1.5, kit::pal::mint()))
                    .corner_radius(14)
                    .inner_margin(Margin::symmetric(14, 5))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(words).size((16.0 * screen.width() / 1600.0).clamp(13.5, 17.0)).color(kit::pal::text())).extend());
                    });
            });
    }

    #[cfg(feature = "ui-testing")]
    fn test_command(&mut self, ctx: &egui::Context) {
        let Some((id, command)) = self.control.next() else { return };
        let words: Vec<&str> = command.split_whitespace().collect();
        let done = match words.as_slice() {
            ["state"] => Ok(serde_json::json!({ "door": format!("{:?}", self.door()), "page": format!("{:?}", self.page), "shells": self.games.igloo.get().shells.up_to_u32(), "joined": self.joined, "stats": self.kept.stats })),
            ["page", id] => [("game-night", Page::GameNight), ("igloo-21", Page::Igloo21), ("igloo-holdem", Page::Holdem), ("plinko", Page::Plinko)]
                .into_iter()
                .find(|p| p.0 == *id)
                .map(|p| {
                    self.go(p.1);
                    serde_json::Value::Null
                })
                .ok_or_else(|| "not a page a guest has".to_owned()),
            ["playtest", state] => {
                match *state {
                    "closed" => self.kept.closed = true,
                    "open" => (self.kept.closed, self.kept.removed, self.kept.unreachable_since) = (false, false, 0),
                    "removed" => self.kept.removed = true,
                    "offline" => self.kept.unreachable_since = 1,
                    "broke" => {
                        self.games.igloo.update(|s| s.shells = Shells::from(0u32));
                    }
                    _ => {}
                }
                Ok(serde_json::Value::Null)
            }
            // How "Get help" looks, without a session.
            ["help", state] => {
                use crate::services::help::{Over, State};
                match *state {
                    "ask" => self.get_help.ask(),
                    "waiting" => self.get_help.help.pretend(State::Waiting),
                    "connected" => self.get_help.help.pretend(State::Connected),
                    "preparing" => self.get_help.help.pretend(State::Preparing(Some(0.4))),
                    "failed" => self.get_help.help.pretend(State::Over(Over::Failed("Couldn't get through to the server, so nobody was told. Try again later.".into()))),
                    "ended" => self.toast = Some((get_help::ENDED, Instant::now())),
                    _ => self.get_help.help.pretend(State::Idle),
                }
                Ok(serde_json::Value::Null)
            }
            ["sent"] => {
                self.toast = Some((SENT, Instant::now()));
                Ok(serde_json::Value::Null)
            }
            ["shells", n] => n.parse::<u32>().map_err(|e| e.to_string()).map(|n| {
                self.games.igloo.update(|s| s.shells = Shells::from(n));
                serde_json::Value::Null
            }),
            _ => Err("a guest's Banada knows: state, page <id>, shells <n>, playtest <closed|open|removed|offline|broke>".to_owned()),
        };
        self.control.answer(&id, done);
        ctx.request_repaint();
    }
}

impl eframe::App for PlaytestApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        set_guest(ctx);
        #[cfg(feature = "ui-testing")]
        self.test_command(ctx);
        if self.show.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.hear();
        let allowed = !self.kept.closed && !self.kept.removed && self.door() != Door::Offline;
        if let Some(words) = self.get_help.logic(ctx, allowed) {
            self.toast = Some((words, Instant::now()));
        }
        for (_, ended) in self.tasks.poll() {
            if let crate::services::tasks::Ended::Failed(why) = ended {
                crate::services::log::error(format!("playtest: {why}"));
            }
        }
        let repaint = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        if let Some(wait) = self.updates.poll(&self.settings, &mut self.notes, repaint) {
            ctx.request_repaint_after(wait);
        }
        if self.updates.after_tasks(&self.tasks, &mut self.notes) {
            // The installer is running and will start the new version.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.games.igloo.save_again(Duration::from_secs(5));
        if let Some(left) = self.games.igloo.write_due() {
            ctx.request_repaint_after(left);
        }
        if self.games.hand_running() {
            self.busy_at = Some(Instant::now());
        }
        self.keep_plain();
        self.refill(ctx);
        self.sounds(ctx);
        self.count(ctx);
        self.save();
        // Time is counted and the site waited for while nothing moves.
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Thomas is out before anything else.
        self.get_help.help.shut_down();
        self.games.left(self.page);
        self.games.igloo.hand_over_shells();
        self.settings.flush();
        self.games.igloo.quit();
        self.save();
        crate::services::quit::saved();
        // Last, and for two seconds at most.
        self.site.close(self.joined.then(|| self.kept.stats.clone()));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        debug_assert!(guest(&ctx));
        let _tap = Tap(ctx.clone(), self.settings.get().heard(Kind::Buttons));
        let moves = crate::services::animations_on();
        kit::cursor::use_mitten(!self.settings.get().skip_mitten);
        kit::smooth::set(self.settings.get().graphics);
        kit::smooth::set_animations(moves);
        if kit::roll::take_switch(ui.ctx()) {
            let on = kit::roll::in_words(ui.ctx());
            self.settings.update(|s| s.shells_in_words = on);
        }
        kit::roll::set_in_words(ui.ctx(), self.settings.get().shells_in_words);
        kit::fire::set(!self.settings.get().plain_chips);
        kit::smooth::rest_when_away(self.settings.get().rest_when_away);
        sound_panel::before(&ctx);
        self.window_size.update(&ctx, &mut self.settings);
        if let Some(zoom) = kit::zoom::update(&ctx, self.settings.get().zoom, kit::zoom::ROOM) {
            self.settings.update(|s| s.zoom = zoom);
        }
        if self.tasks.any_running() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        egui::Panel::top("shell-title-bar")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| kit::window::title_bar_with(ui, kit::window::Mark::Banada, |_| {}, |_| {}));
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);
        self.update_banner(ui);

        match self.door() {
            Door::Name => {
                let dressed = buddy::of(self.settings.get());
                if let Some((code, name)) = screens::name(ui, &mut self.form, &self.kept, dressed, moves) {
                    if let Some(code) = code {
                        self.kept.code = code;
                    }
                    if let Some(code) = self.kept.code() {
                        self.join(code.as_str(), &name);
                    }
                }
            }
            door @ (Door::Closed | Door::Ended | Door::Offline) => {
                self.tell = Default::default();
                let dressed = buddy::of(self.settings.get());
                if screens::closed(ui, door, &self.kept.name, dressed, moves) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Door::Room => {
                // Typing in the box is not playing.
                let mut held = self.tell.hold_keys(&ctx);
                held.extend(self.get_help.hold_keys(&ctx));
                let page = self.page;
                // Closed while a hand is played: its end is shown, and no
                // new one is dealt.
                let ending = self.kept.closed && !self.games.hand_running();
                let nav = ui
                    .scope(|ui| {
                        if ending {
                            ui.disable();
                        }
                        self.games.show(page, ui, &mut self.settings, &[], &[], &mut self.notes, moves)
                    })
                    .inner;
                if let Some(Nav::Go(page)) = nav {
                    self.go(page);
                    ctx.request_repaint();
                }
                sound_panel::show(&ctx, &mut self.settings, moves);
                self.tell.give_back(&ctx, held);
                set_covered(&ctx, self.tell.is_open() || self.get_help.box_open());
                let place = self.place();
                if let Some(at) = title(&ctx).filter(|_| self.joined) {
                    let asked = self.get_help.boxed(&ctx, at);
                    match self.tell.show(&ctx, at, place, self.get_help.help.ready()) {
                        Some(tell::Pressed::Send(note)) => self.site.say(Say::Note { text: note.text, place, picture: note.picture }),
                        Some(tell::Pressed::Help) => self.get_help.ask(),
                        None => {}
                    }
                    // One box at a time.
                    if self.tell.is_open() {
                        self.get_help.shut_box();
                    }
                    if let Some(mouse) = asked {
                        match self.token.as_deref().and_then(|t| get_help::post(t, mouse, place)) {
                            Some(post) => self.get_help.request(post, mouse, &ctx),
                            None => self.toast = Some(("Banada can\u{2019}t ask right now. Close it and open it again.", Instant::now())),
                        }
                    }
                }
                self.get_help.bar(&ctx, place);
            }
        }
        self.toast(&ctx);
        kit::window::resize_edges(ui);
    }
}

/// The tap, once the frame's buttons have been drawn and clicked.
struct Tap(egui::Context, Option<u8>);

impl Drop for Tap {
    fn drop(&mut self) {
        clicks::heard(&self.0, self.1);
    }
}
