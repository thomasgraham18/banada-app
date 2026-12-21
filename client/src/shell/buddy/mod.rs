//! The player's buddy: who it is, how it feels (from what the app already
//! knows), its place beside the igloo on Home and in the sidebar, its menu,
//! its hats and the days it has been around. The first meeting is in
//! `hatch`, what it says in `lines`, the mini-game in `super::snow_run`.

mod hatch;
pub mod lineup;
mod lines;

use std::time::{Duration, Instant};

use banada_core::{
    buddy::{Buddy, Card, Friend, Species, Stage, NAME_CHARS},
    identity::clean_name,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    space, text, text_strong,
    sprite::Pose,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

use super::{Nav, Page};
use crate::{
    features::{Feature, GameServer},
    services::{
        notify::{Level, Notifications},
        settings::{Settings, SettingsStore},
    },
};

/// Metres in Snow Run for the goggles.
const GOGGLES_AT: u32 = 1000;
/// "Played with three friends": this many on the server, the player included.
const PARTY: u32 = 4;
/// How long after pressing Play the player counts as playing.
const PLAYING_FOR: Duration = Duration::from_secs(6 * 60 * 60);
/// Work that takes longer than this gets the offer of a slide.
const LONG_WORK: Duration = Duration::from_secs(20);

/// How the buddy feels: a friendlier status light.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    UpToDate,
    /// This many updates are waiting.
    Update(usize),
    /// Something is being installed, this far along (if known).
    Installing(Option<f32>),
    /// Someone else just opened Banada.
    FriendIn,
    ServerAsleep,
    Broke,
}

impl Mood {
    /// What the sidebar says it is doing.
    fn word(self) -> &'static str {
        match self {
            Mood::UpToDate => "Asleep",
            Mood::Update(_) => "Awake",
            Mood::Installing(_) => "Pacing",
            Mood::FriendIn => "Waving",
            Mood::ServerAsleep => "On watch",
            Mood::Broke => "Worried",
        }
    }
}

/// What the mood is made from.
pub struct Facts {
    pub updates: usize,
    /// Work is running; its progress if known.
    pub working: Option<Option<f32>>,
    pub server_asleep: bool,
    /// Someone just came in.
    pub friend_in: bool,
}

/// What matters most comes first.
fn mood(broke: bool, facts: &Facts) -> Mood {
    if let Some(progress) = facts.working {
        Mood::Installing(progress)
    } else if broke {
        Mood::Broke
    } else if facts.updates > 0 {
        Mood::Update(facts.updates)
    } else if facts.friend_in {
        Mood::FriendIn
    } else if facts.server_asleep {
        Mood::ServerAsleep
    } else {
        Mood::UpToDate
    }
}

/// Is the server the player cares about off?
pub fn server_asleep(site_off: bool, features: &[Box<dyn Feature>]) -> bool {
    site_off || features.iter().any(|f| f.game_server() == Some(GameServer::Asleep))
}

/// The buddy of these settings: the owner's pick, else the install id's own.
pub fn of(settings: &Settings) -> Dressed {
    let save = &settings.buddy;
    let stage = Stage::of(save.days);
    Dressed {
        buddy: save.pick.unwrap_or_else(|| Buddy::of(&settings.install_id)),
        stage,
        // A hatchling is too small for hats.
        hat: save.wearing.filter(|h| stage > Stage::Hatchling && save.hats.contains(h)),
    }
}

/// What friends may see of it. `None`: not met yet, or the player turned
/// usage off.
pub fn card(settings: &Settings) -> Option<Card> {
    let save = &settings.buddy;
    if save.name.is_empty() || settings.skip_usage_id {
        return None;
    }
    let dressed = of(settings);
    Some(Card {
        name: save.name.clone(),
        buddy: dressed.buddy,
        days: save.days,
        hat: dressed.hat.map(|h| h.word().to_owned()),
        best: save.best,
    })
}

pub struct BuddyUi {
    hatch: hatch::Hatch,
    pub mood: Mood,
    /// Who came in last: they stand beside it while it waves.
    visitor: Option<Friend>,
    /// Something failed, and nothing has worked since.
    broke: bool,
    /// Its idle words, while its menu is open.
    chatting: bool,
    /// The name being typed in its menu.
    rename: Option<String>,
    /// When the running work began.
    working_since: Option<Instant>,
    /// When Play was last pressed.
    played: Option<Instant>,
    /// Home should scroll to its Updates list (the player said yes to several).
    pub show_updates: bool,
    /// Windows' "Animation effects" switch, looked up now and then.
    motion: (bool, Option<Instant>),
    /// Debug builds: `BANADA_BUDDY_PREVIEW`.
    #[cfg(debug_assertions)]
    preview: Option<Mood>,
    /// `menu` in it: open the buddy's menu.
    #[cfg(debug_assertions)]
    preview_menu: bool,
}

impl Default for BuddyUi {
    fn default() -> Self {
        BuddyUi {
            hatch: Default::default(),
            mood: Mood::UpToDate,
            visitor: None,
            broke: false,
            chatting: false,
            rename: None,
            working_since: None,
            played: None,
            show_updates: false,
            motion: (true, None),
            #[cfg(debug_assertions)]
            preview: None,
            #[cfg(debug_assertions)]
            preview_menu: false,
        }
    }
}

impl BuddyUi {
    /// Has the player not met their buddy yet?
    pub fn waiting_at_the_door(settings: &SettingsStore) -> bool {
        settings.get().buddy.name.is_empty()
    }

    /// The ice is open, but the buddy has no name yet.
    pub fn just_met(&self, settings: &SettingsStore) -> bool {
        Self::waiting_at_the_door(settings) && self.hatch.out()
    }

    /// The first meeting, instead of every page. Done once it has a name.
    pub fn hatch(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore) {
        let moves = self.moves();
        if let Some(name) = self.hatch.show(ui, settings.get(), moves) {
            settings.update(|s| s.buddy.name = name);
        }
    }

    pub fn play_pressed(&mut self) {
        self.played = Some(Instant::now());
    }

    pub fn task_ended(&mut self, failed: bool) {
        self.broke = failed;
    }

    /// The player went to see what broke.
    pub fn seen(&mut self) {
        self.broke = false;
    }

    pub fn came_in(&mut self, friend: Option<&Friend>) {
        if self.visitor.as_ref() != friend {
            self.visitor = friend.cloned();
        }
    }

    /// Every frame, also in the tray: the mood, and hats that were earned.
    /// `open` = the player can see the window.
    pub fn poll(&mut self, facts: &Facts, features: &[Box<dyn Feature>], settings: &mut SettingsStore, notes: &mut Notifications, open: bool) {
        self.mood = mood(self.broke, facts);
        #[cfg(debug_assertions)]
        if let Some(mood) = self.preview {
            self.mood = mood;
        }
        match facts.working {
            Some(_) => self.working_since = self.working_since.or_else(|| Some(Instant::now())),
            None => self.working_since = None,
        }
        if Self::waiting_at_the_door(settings) {
            return;
        }
        if open {
            another_day(settings, notes, &crate::services::local_date());
        }
        let players = features.iter().filter_map(|f| match f.game_server() {
            Some(GameServer::Awake { players }) => Some(players),
            _ => None,
        });
        let playing = self.played.is_some_and(|at| at.elapsed() < PLAYING_FOR);
        for (hat, earned) in [
            (Hat::Toque, features.iter().any(|f| f.has_installed())),
            (Hat::Scarf, playing && players.max().unwrap_or(0) >= PARTY),
            (Hat::Goggles, settings.get().buddy.best >= GOGGLES_AT),
            (Hat::Lantern, open && facts.server_asleep),
        ] {
            if earned {
                earn(hat, settings, notes);
            }
        }
    }

    /// Does Windows want things to move? (Settings, Accessibility, Animation effects.)
    fn moves(&mut self) -> bool {
        if self.motion.1.is_none_or(|at| at.elapsed() > Duration::from_secs(5)) {
            self.motion = (crate::services::animations_on(), Some(Instant::now()));
        }
        self.motion.0
    }

    /// Time for a slide: the server sleeps, or the work is a long one.
    fn offers_a_slide(&self) -> bool {
        match self.mood {
            Mood::ServerAsleep => true,
            Mood::Installing(_) => self.working_since.is_some_and(|at| at.elapsed() > LONG_WORK),
            _ => false,
        }
    }

    // ------------------------------------------------------------- Home ---

    /// The top of Home: the igloo on its violet line with the buddy beside
    /// the door. The board's scene is 640 x 250.
    pub fn home_scene(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, owner: &str) -> Option<Nav> {
        const SCENE: Vec2 = vec2(640.0, 250.0);
        let moves = self.moves();
        let mut nav = None;
        // Room for a long speech tag, which grows upwards.
        ui.add_space(space::M);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SCENE.y), Sense::hover());
        let left = row.center().x - SCENE.x / 2.0;
        let at = |x: f32, y: f32| pos2(left + x, row.top() + y);
        // 420 x 210 on the board, the drawing centred in it.
        let igloo_h = 420.0 * 190.0 / 404.0;
        art::paint_igloo(ui.painter(), Rect::from_min_size(at(110.0, 250.0 - 210.0 + (210.0 - igloo_h) / 2.0), vec2(420.0, igloo_h)));
        let ground = at(0.0, 250.0 - (210.0 - igloo_h) / 2.0 - igloo_h * 7.0 / 190.0).y;

        let dressed = of(settings.get());
        let size = 92.0 * dressed.relative_size();
        let time = ui.input(|i| i.time);
        let focused = ui.input(|i| i.focused);
        let mut act = Act::default();
        if moves && focused {
            act = self.act(time, dressed.stage);
            let shimmers = dressed.buddy.aurora;
            let wait = if shimmers { act.next.min(0.08) } else { act.next };
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        let shimmer = if dressed.buddy.aurora && moves { ((time * 0.9).sin() * 0.5 + 0.5) as f32 } else { 0.0 };

        let home_x = at(524.0, 0.0).x;
        let x = home_x + act.x;
        if let Mood::Installing(progress) = self.mood {
            // The line it paces, in place of the ground.
            let line = Rect::from_min_max(pos2(at(446.0, 0.0).x, ground - 1.5), pos2(at(640.0, 0.0).x, ground + 1.5));
            let painter = ui.painter();
            painter.rect_filled(line, 0, kit::TRACK);
            let lit = line.width() * progress.unwrap_or(0.0).clamp(0.0, 1.0);
            if lit > 0.0 {
                kit::paint::neon_line(painter, vec![line.left_center(), line.left_center() + vec2(lit, 0.0)], 3.0, kit::CYAN);
            }
        }
        let asleep = self.mood == Mood::UpToDate && !self.chatting;
        let pose = Pose {
            // It faces the igloo.
            flip: !act.away,
            alpha: if asleep { 0.55 } else { 1.0 },
            angle: act.angle,
            scale: act.scale,
        };
        let foot = standing(&dressed, pos2(x, ground - act.lift), size);
        art::paint_stage(ui.painter(), &dressed, foot, 92.0, pose, shimmer);
        self.paint_prop(ui, x, ground, size, asleep);

        // The buddy is a button: its menu.
        let hit = Rect::from_min_max(pos2(x - size * 0.45, ground - size * 0.9), pos2(x + size * 0.45, ground + 4.0));
        let response = ui.interact(hit, ui.scope_id().with("buddy"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        #[cfg(debug_assertions)]
        if std::mem::take(&mut self.preview_menu) {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&response));
        }
        nav = self.menu(&response, settings).or(nav);
        self.chatting = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));

        // What it says. Asleep, it says nothing.
        if !asleep {
            let save = &settings.get().buddy;
            let visitor = self.visitor.as_ref().map_or(("A friend", "Their buddy"), |f| (lineup::owner(f), f.card.name.as_str()));
            let words = lines::say(self.mood, &dressed, owner, save.days, visitor);
            let link = match self.mood {
                Mood::Broke => Some(send_to(owner)),
                _ if self.offers_a_slide() => Some("Go for a slide".to_owned()),
                _ => None,
            };
            let tag = Rect::from_min_max(at(430.0, -20.0), at(640.0, 76.0));
            if speech_tag(ui, tag, at(530.0, 100.0), &words, link.as_deref(), matches!(self.mood, Mood::Update(_))) {
                nav = match self.mood {
                    Mood::Broke => Some(Nav::Go(Page::CheckPc)),
                    Mood::Update(_) => Some(Nav::BringUpdates),
                    _ => Some(Nav::Go(Page::SnowRun)),
                };
            }
        }
        nav
    }

    /// What it holds or shows beside itself, placed as on the moods board
    /// (there around a buddy of 100).
    fn paint_prop(&self, ui: &egui::Ui, x: f32, ground: f32, size: f32, asleep: bool) {
        let painter = ui.painter();
        let k = size / 100.0;
        match self.mood {
            Mood::UpToDate if asleep => {
                let job = kit::spaced_job("Z Z Z", kit::mono(16.0), kit::MUTED, 0.3);
                let galley = painter.layout_job(job);
                painter.galley(pos2(x + 2.0 * k, ground - 88.0 * k - galley.size().y), galley, kit::MUTED);
            }
            Mood::Update(_) => {
                art::paint_parcel(painter, Rect::from_min_size(pos2(x + 33.0 * k, ground + 8.0 - 40.0), Vec2::splat(40.0)));
            }
            Mood::FriendIn => {
                if let Some(friend) = &self.visitor {
                    let pal = Dressed::from_card(&friend.card);
                    let foot = standing(&pal, pos2(x + 48.0 * k, ground), 64.0 * k);
                    art::paint_buddy(painter, &pal, foot, 64.0 * k, Pose::default(), 0.0);
                }
            }
            Mood::ServerAsleep => {
                art::paint_lantern(painter, Rect::from_min_size(pos2(x + 33.0 * k, ground + 9.0 - 48.0), vec2(34.0, 48.0)));
            }
            Mood::Broke => {
                let galley = painter.layout_no_wrap("!".to_owned(), kit::mono(11.0), kit::AMBER);
                let rect = Rect::from_min_size(pos2(x + 40.0 * k, ground - 87.0 * k), vec2(26.0, 22.0));
                kit::paint::neon_rect(painter, rect, 1.0, kit::AMBER, 0.35);
                painter.galley(rect.center() - galley.size() / 2.0, galley, kit::AMBER);
            }
            Mood::UpToDate | Mood::Installing(_) => {}
        }
    }

    /// Where it is in its little act right now. Between tricks nothing
    /// moves, so the app isn't kept busy.
    fn act(&self, time: f64, stage: Stage) -> Act {
        const FRAME: f64 = 1.0 / 30.0;
        let mut act = Act::default();
        // `t` runs 0 to 1 over `len` seconds, once every `every` seconds.
        let beat = |every: f64, len: f64| -> Result<f32, f64> {
            let at = time % every;
            if at < len { Ok((at / len) as f32) } else { Err(every - at) }
        };
        let bump = |t: f32| (t * std::f32::consts::PI).sin();
        match self.mood {
            Mood::Installing(_) => {
                // Back and forth along the line, with a waddle.
                let t = (time / 9.0).fract() as f32;
                let there = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
                act.x = -40.0 + 110.0 * there;
                act.away = t < 0.5;
                act.angle = (time as f32 * 9.0).sin() * 0.06;
                act.next = FRAME;
            }
            Mood::UpToDate if !self.chatting => {
                // Breathing, slowly: a few frames a second are plenty.
                act.scale.y = 1.0 + 0.02 * (time as f32 * 1.4).sin();
                act.next = 0.1;
            }
            Mood::FriendIn => {
                // Turned to the visitor, waving.
                act.away = true;
                match beat(3.0, 1.2) {
                    Ok(t) => {
                        act.angle = 0.14 * (t * 3.0 * std::f32::consts::TAU).sin() * bump(t);
                        act.next = FRAME;
                    }
                    Err(wait) => act.next = wait,
                }
            }
            Mood::Broke => match beat(5.0, 0.5) {
                Ok(t) => {
                    act.x = (t * 40.0).sin() * 2.0 * (1.0 - t);
                    act.next = FRAME;
                }
                Err(wait) => act.next = wait,
            },
            _ => match beat(7.0, 0.7) {
                Ok(t) => {
                    // Older ones know more tricks.
                    let tricks = match stage {
                        Stage::Hatchling => 1,
                        Stage::Fledgling => 2,
                        Stage::Grown => 4,
                        Stage::Elder => 5,
                    };
                    match (time / 7.0) as u64 % tricks {
                        0 => act.lift = 12.0 * bump(t),
                        1 => act.angle = 0.16 * (t * std::f32::consts::TAU).sin(),
                        2 => act.away = t < 0.8,
                        3 => act.scale = vec2(1.0 + 0.10 * bump(t), 1.0 - 0.14 * bump(t)),
                        _ => act.lift = 14.0 * bump((t * 2.0).fract()),
                    }
                    act.next = FRAME;
                }
                Err(wait) => act.next = wait,
            },
        }
        act
    }

    // ---------------------------------------------------- Sidebar and menu ---

    /// The sidebar's footer: the buddy, its name and what it is up to.
    pub fn footer(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore) -> Option<Nav> {
        let dressed = of(settings.get());
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 61.0), Sense::click());
        let painter = ui.painter();
        painter.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, kit::LINE));
        // 44 whatever its age, or a hatchling would be a dot.
        let pose = Pose::default();
        art::paint_buddy(painter, &dressed, pos2(rect.left() + 22.0, rect.bottom()), 44.0, pose, 0.0);
        let save = &settings.get().buddy;
        let x = rect.left() + 56.0;
        let color = if response.hovered() { kit::CYAN } else { kit::WARM_WHITE };
        painter.text(pos2(x, rect.top() + 32.0), Align2::LEFT_CENTER, &save.name, text_strong(14.0), color);
        let line = format!("{} · day {}", self.mood.word(), save.days.max(1)).to_uppercase();
        let galley = painter.layout_job(kit::spaced_job(&line, kit::mono(10.0), kit::MUTED, 0.14));
        painter.galley(pos2(x, rect.top() + 44.0), galley, kit::MUTED);
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        self.menu(&response, settings)
    }

    /// Clicking the buddy: rename, hats, Snow Run.
    fn menu(&mut self, response: &Response, settings: &mut SettingsStore) -> Option<Nav> {
        let mut nav = None;
        let shown = egui::Popup::from_toggle_button_response(response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(300.0)
            .show(|ui| {
                ui.set_width(300.0);
                ui.add_space(space::S);
                let dressed = of(settings.get());
                let save = settings.get().buddy.clone();
                let b = dressed.buddy;
                ui.label(RichText::new(&save.name).font(text_strong(17.0)).color(kit::WARM_WHITE));
                ui.label(
                    RichText::new(format!("{} · {} · {}", b.species.label(), b.temper.label().to_lowercase(), dressed.stage.label().to_lowercase()))
                        .color(kit::MUTED),
                );
                ui.add_space(space::S);

                kit::mono_label(ui, "Rename", 11.0, kit::CYAN, 0.2);
                let typed = self.rename.get_or_insert_with(|| save.name.clone());
                let field = ui.add(egui::TextEdit::singleline(typed).desired_width(f32::INFINITY).char_limit(NAME_CHARS));
                if field.changed() {
                    if let Some(name) = clean_name(typed) {
                        settings.update(|s| s.buddy.name = name);
                    }
                }
                ui.add_space(space::S);

                kit::mono_label(ui, "Hats", 11.0, kit::CYAN, 0.2);
                for hat in Hat::ALL {
                    if hat_row(ui, hat, save.hats.contains(&hat), dressed.hat == Some(hat), dressed.stage) {
                        let on = save.wearing != Some(hat);
                        settings.update(|s| s.buddy.wearing = on.then_some(hat));
                    }
                }
                ui.add_space(space::M);
                if kit::small_button(ui, "Snow Run", true) {
                    nav = Some(Nav::Go(Page::SnowRun));
                    ui.close();
                }
                ui.add_space(space::S);
            });
        if shown.is_none() && !egui::Popup::is_any_open(&response.ctx) {
            self.rename = None;
        }
        nav
    }

    /// The tray icon's words for how things are.
    pub fn tray_line(&self, name: &str) -> String {
        match self.mood {
            Mood::Update(n) => format!("{name} has a parcel: {} waiting", kit::plural(n, "update")),
            Mood::Installing(_) => format!("{name} is keeping an eye on the work"),
            Mood::FriendIn => format!("{name} is waving: {} came in", self.visitor.as_ref().map_or("a friend", lineup::owner)),
            Mood::ServerAsleep => format!("{name} is on watch: the server's asleep"),
            Mood::Broke => format!("{name} is worried: something broke"),
            Mood::UpToDate => format!("{name} is asleep: all up to date"),
        }
    }

    /// Debug builds: `BANADA_BUDDY_PREVIEW="update elder fox toque"` shows a
    /// mood, stage, species, hat or `aurora` without waiting for it, and
    /// `door`, `cracked` or `out` a step of the first meeting. It changes
    /// the settings of the copy it runs in.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self, settings: &mut SettingsStore) {
        let Ok(words) = std::env::var("BANADA_BUDDY_PREVIEW") else { return };
        let mut buddy = of(settings.get()).buddy;
        let mut save = settings.get().buddy.clone();
        save.name = "Biscuit".into();
        for word in words.split_whitespace() {
            match word {
                "menu" => self.preview_menu = true,
                "asleep" => self.preview = Some(Mood::UpToDate),
                "update" => self.preview = Some(Mood::Update(2)),
                "installing" => self.preview = Some(Mood::Installing(Some(0.43))),
                "friend" => self.preview = Some(Mood::FriendIn),
                "server" => self.preview = Some(Mood::ServerAsleep),
                "broke" => self.preview = Some(Mood::Broke),
                "door" | "cracked" | "out" => {
                    save.name.clear();
                    self.hatch.skip_to(word);
                }
                "aurora" => buddy.aurora = true,
                _ => {
                    if let Some(stage) = Stage::ALL.into_iter().find(|s| s.label().eq_ignore_ascii_case(word)) {
                        save.days = stage.from_day() + 12;
                    } else if let Some(hat) = Hat::ALL.into_iter().find(|h| h.label().eq_ignore_ascii_case(word)) {
                        save.hats = vec![hat];
                        save.wearing = Some(hat);
                    } else if let Some(s) = Species::ALL.iter().find(|s| s.word() == word) {
                        buddy.species = *s;
                    }
                }
            }
        }
        save.pick = Some(buddy);
        settings.update(|s| s.buddy = save);
    }
}

/// One moment of the buddy's little act on Home.
struct Act {
    x: f32,
    lift: f32,
    angle: f32,
    scale: Vec2,
    /// Looking away from the igloo.
    away: bool,
    /// Seconds until it moves again.
    next: f64,
}

impl Default for Act {
    fn default() -> Self {
        Act { x: 0.0, lift: 0.0, angle: 0.0, scale: Vec2::splat(1.0), away: false, next: 60.0 }
    }
}

/// Where the drawing's bottom middle goes so the buddy stands on `ground`:
/// each species' feet are a little above its drawing's edge. A hatchling
/// stands in its ice, whose edge is the drawing's.
pub fn standing(d: &Dressed, ground: Pos2, size: f32) -> Pos2 {
    if d.stage == Stage::Hatchling {
        return ground + vec2(0.0, 1.0);
    }
    let feet = match d.buddy.species {
        Species::Seal | Species::Narwhal => 97.0,
        Species::Owl | Species::Penguin => 106.0,
        _ => 104.0,
    };
    ground + vec2(0.0, size * (120.0 - feet) / 120.0)
}

/// "Send to Thomas", or without a name to put there.
fn send_to(owner: &str) -> String {
    if owner == "the owner" { "Send a report".to_owned() } else { format!("Send to {owner}") }
}

/// The mint box with its pointer: the one place Banada says "I". Its
/// bottom edge stays put and it grows upwards from there. True when its
/// link (or, with `whole`, the box itself) was clicked.
fn speech_tag(ui: &mut egui::Ui, area: Rect, tip: Pos2, words: &str, link: Option<&str>, whole: bool) -> bool {
    let inner = area.width() - 24.0;
    let painter = ui.painter().clone();
    let galley = painter.layout(words.to_owned(), text(14.0), kit::TEXT, inner);
    let link_h = if link.is_some() { 24.0 } else { 0.0 };
    let height = galley.size().y + link_h + 20.0;
    let rect = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.right_bottom());
    let mut clicked = false;
    let mut line = kit::MINT;
    if whole {
        let response = ui
            .interact(rect, ui.scope_id().with("buddy-says"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Yes please");
        if response.hovered() {
            line = kit::CYAN;
        }
        clicked = response.clicked();
    }
    painter.rect_filled(rect, 0, kit::GROUND);
    kit::paint::neon_rect(&painter, rect, 1.0, line, 0.5);
    let top = pos2(tip.x, rect.bottom());
    painter.add(egui::Shape::line(vec![top - vec2(8.0, 0.0), tip, top + vec2(8.0, 0.0)], Stroke::new(1.0, line)));
    let at = rect.min + vec2(12.0, 10.0);
    let words_h = galley.size().y;
    painter.galley(at, galley, kit::TEXT);
    if let Some(link) = link {
        let row = Rect::from_min_size(at + vec2(0.0, words_h + 4.0), vec2(inner, 20.0));
        let mut row_ui = ui.new_child(egui::UiBuilder::new().max_rect(row));
        clicked |= kit::link(&mut row_ui, link, kit::CYAN, true);
    }
    clicked
}

/// A hat in the menu: worn, earned or how to earn it. True when clicked.
fn hat_row(ui: &mut egui::Ui, hat: Hat, earned: bool, worn: bool, stage: Stage) -> bool {
    let wearable = earned && stage > Stage::Hatchling;
    let sense = if wearable { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), sense);
    let painter = ui.painter();
    if wearable && response.hovered() {
        painter.rect_filled(rect, 0, kit::CYAN.gamma_multiply(0.05));
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, kit::LINE_SOFT));
    let icon = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(28.0));
    art::paint_hat(painter, icon, hat, earned);
    let (name, note): (Color32, String) = match (earned, wearable, worn) {
        (_, _, true) => (kit::WARM_WHITE, "Wearing it".into()),
        (true, true, _) => (kit::WARM_WHITE, "Put it on".into()),
        (true, false, _) => (kit::WARM_WHITE, "Once it's a Fledgling".into()),
        (false, ..) => (kit::MUTED, hat.how().into()),
    };
    painter.text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, hat.label(), text_strong(14.0), name);
    let color = if worn { kit::MINT } else { kit::MUTED };
    kit::paint::text_elided(painter, pos2(rect.left() + 112.0, rect.center().y), &note, text(13.0), color, rect.width() - 112.0);
    response.on_hover_text(hat.how()).clicked()
}

/// Count today if Banada wasn't opened yet today. Days only add up: no
/// streaks to lose.
fn another_day(settings: &mut SettingsStore, notes: &mut Notifications, today: &str) {
    if settings.get().buddy.last_day == today {
        return;
    }
    let before = Stage::of(settings.get().buddy.days);
    settings.update(|s| {
        s.buddy.last_day = today.to_owned();
        s.buddy.days = s.buddy.days.saturating_add(1);
    });
    let save = &settings.get().buddy;
    let now = Stage::of(save.days);
    if now > before {
        let what = match now {
            Stage::Hatchling => "",
            Stage::Fledgling => "Its second colour has come in, and it can wear hats now.",
            Stage::Grown => "It is full size, and knows a few new tricks.",
            Stage::Elder => "A faint aurora follows it around. Only long-timers ever have one.",
        };
        notes.push(Level::Success, format!("{} grew up: {}", save.name, now.label()), what);
    }
}

fn earn(hat: Hat, settings: &mut SettingsStore, notes: &mut Notifications) {
    if settings.get().buddy.hats.contains(&hat) {
        return;
    }
    settings.update(|s| {
        // The very first one goes straight on.
        if s.buddy.hats.is_empty() {
            s.buddy.wearing = Some(hat);
        }
        s.buddy.hats.push(hat);
    });
    let name = &settings.get().buddy.name;
    notes.push(Level::Success, format!("{name} earned a hat: {}", hat.label()), format!("{}. Click {name} to see its hats.", hat.how()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> SettingsStore {
        let (mut store, _) = SettingsStore::open(None);
        store.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
        });
        store
    }

    #[test]
    fn what_matters_most_shows() {
        let facts = |updates, working, server_asleep| Facts { updates, working, server_asleep, friend_in: false };
        assert_eq!(mood(false, &Facts { friend_in: true, ..facts(0, None, true) }), Mood::FriendIn);
        assert_eq!(mood(false, &Facts { friend_in: true, ..facts(1, None, true) }), Mood::Update(1));
        assert_eq!(mood(false, &facts(0, None, false)), Mood::UpToDate);
        assert_eq!(mood(false, &facts(0, None, true)), Mood::ServerAsleep);
        assert_eq!(mood(false, &facts(2, None, true)), Mood::Update(2));
        assert_eq!(mood(true, &facts(2, None, true)), Mood::Broke);
        assert_eq!(mood(true, &facts(2, Some(Some(0.5)), true)), Mood::Installing(Some(0.5)));
    }

    #[test]
    fn it_grows_by_days_opened_and_never_back() {
        let (mut settings, mut notes) = (store(), Notifications::default());
        for day in 0..20 {
            let day = format!("2026-01-{:02}", day + 1);
            another_day(&mut settings, &mut notes, &day);
            another_day(&mut settings, &mut notes, &day); // the same day counts once
        }
        assert_eq!(settings.get().buddy.days, 20);
        assert_eq!(of(settings.get()).stage, Stage::Fledgling);
        assert_eq!(notes.newest_first().count(), 1);
        // A long time away changes nothing but the next day.
        another_day(&mut settings, &mut notes, "2026-09-01");
        assert_eq!(settings.get().buddy.days, 21);
    }

    #[test]
    fn hats_are_earned_once_and_wait_for_a_fledgling() {
        let (mut settings, mut notes) = (store(), Notifications::default());
        earn(Hat::Lantern, &mut settings, &mut notes);
        earn(Hat::Lantern, &mut settings, &mut notes);
        earn(Hat::Toque, &mut settings, &mut notes);
        assert_eq!(settings.get().buddy.hats, [Hat::Lantern, Hat::Toque]);
        assert_eq!(settings.get().buddy.wearing, Some(Hat::Lantern), "the first one goes on by itself");
        assert_eq!(notes.newest_first().count(), 2);
        assert_eq!(of(settings.get()).hat, None, "a hatchling is too small");
        settings.update(|s| s.buddy.days = 20);
        assert_eq!(of(settings.get()).hat, Some(Hat::Lantern));
    }

    #[test]
    fn the_card_stays_home_when_usage_is_off() {
        let mut settings = store();
        let mine = card(settings.get()).unwrap();
        assert_eq!((mine.name.as_str(), mine.hat), ("Biscuit", None));
        settings.update(|s| s.skip_usage_id = true);
        assert_eq!(card(settings.get()), None);
    }

    #[test]
    fn the_owners_pick_wins() {
        let mut settings = store();
        let own = of(settings.get()).buddy;
        let mut pick = own;
        pick.aurora = !own.aurora;
        settings.update(|s| s.buddy.pick = Some(pick));
        assert_eq!(of(settings.get()).buddy, pick);
    }
}
