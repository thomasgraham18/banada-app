//! The player's buddy: who it is, how it feels (from what the app already
//! knows), its place beside the igloo on Home and in the sidebar, its menu,
//! and its hats. The first meeting is in `hatch`, how it grows in `growth`,
//! its own page in `page`, its names in `names`, the mini-game in
//! `super::snow_run`. Before it hatches there are four questions (`quiz`);
//! what came of them is in `met`. The story's words are in `story`, who says
//! them and when in `tale`. What it says: `lines` when something is
//! going on, else `talk` (when it speaks and what about) with the words in
//! `smalltalk` and the running jokes in `jokes`. While music plays it dances:
//! `jam`. A friend's buddy over for a visit: `visit`.
//! Home's village is `village` (and the buddy in it `at_home`); the friends
//! in it `lineup`; the card a friend opens: `profile`.

pub mod at_home;
pub mod goal_bar;
pub(crate) mod growth;
mod hatch;
mod jam;
mod jokes;
mod lines;
pub mod lineup;
mod met;
mod names;
pub mod page;
pub(in crate::shell) use page::day_words;
mod ellie;
mod potter;
pub(in crate::shell) mod profile;
mod quiz;
mod smalltalk;
pub(in crate::shell) mod story;
pub mod tale;
pub mod talk;
pub mod tricks;
mod unhinged;
pub(crate) mod unlocks;
pub mod village;
pub mod village_row;
pub mod visit;

use std::time::{Duration, Instant};

use banada_core::{
    account::Resident,
    aura::Aura,
    buddy::{
        pick_key, Buddy, Card, CardPost, Doing, Feat, Friend, Glow, Made, Moment, Reroll, Species,
        Stage, Temper, Wipe,
    },
    pc::Checkup,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    buddy3d, space,
    sprite::{Play, Pose},
    text, text_strong,
    wheel::Wheel,
    Item,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Response, RichText, Sense, Stroke,
    Vec2,
};

use smalltalk::For;

use super::{
    games,
    sign_in::{door, Door},
    Nav, Page,
};
use crate::{
    features::{Feature, GameServer},
    games::{
        economy::Trick,
        save::IglooSave,
        visits::{self, Guest as Staying},
    },
    services::{
        deeds::Deed,
        friends::Sent,
        local_date, local_hour,
        media::Playing,
        memories::{days_between, line_id, Memories},
        notify::Notifications,
        settings::{BuddySave, Met, Settings, SettingsStore},
        tasks::Tasks,
        year,
    },
};

/// "Played with three friends": this many on the server, the player included.
const PARTY: u32 = 4;
/// How long after pressing Play the player counts as playing.
const PLAYING_FOR: Duration = Duration::from_secs(6 * 60 * 60);
/// Work that takes longer than this gets the offer of a slide.
const LONG_WORK: Duration = Duration::from_secs(20);

/// Coming back sooner than this is still the same visit.
const SAME_VISIT: Duration = Duration::from_secs(20 * 60);
/// Days together that call for a word (100 is an achievement already).
const MILESTONES: [u32; 10] = [10, 25, 50, 150, 200, 300, 365, 500, 750, 1000];
/// While something is installed, its words change this often.
const NEW_WORDS: Duration = Duration::from_secs(40);
/// Its little hops when it is petted.
const PETTED: Duration = Duration::from_millis(1000);

/// The scene when it turns Starborn, and the gap after which it was left.
const REVEAL: Duration = Duration::from_secs(6);
const REVEAL_GAP: Duration = Duration::from_secs(1);
/// What it says when the scene ends.
const REVEAL_LINES: [&str; 3] = [
    "Oh. Look up. That's me now.",
    "We did that. All of us.",
    "I think the sky kept a copy of me.",
];

/// How long the sidebar shows what it just gained.
const GAIN_SHOWS: Duration = Duration::from_secs(6);

/// How long it tells that the server went to sleep, once each time. After
/// that only its lantern does.
const TELLS_OF_SERVER: Duration = Duration::from_secs(12);

/// Nothing from the player for this long, and it dozes.
const DOZE_AFTER: Duration = Duration::from_secs(10 * 60);
/// A sleepy one dozes sooner.
const SLEEPY_DOZES_AFTER: Duration = Duration::from_secs(4 * 60);
/// On its first day it takes much longer.
const FIRST_DAY_DOZES_AFTER: Duration = Duration::from_secs(20 * 60);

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
    /// Nothing to act on: it holds a lantern and carries on as ever.
    ServerAsleep,
    Broke,
}

impl Mood {
    /// What the sidebar says it is doing.
    fn word(self) -> &'static str {
        match self {
            Mood::UpToDate => "Pottering",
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

/// Look around: what do the features, the running work and the site say?
pub fn facts(
    features: &[Box<dyn Feature>],
    tasks: &Tasks,
    site_off: bool,
    friend_in: bool,
) -> Facts {
    Facts {
        updates: features.iter().map(|f| f.updates().len()).sum(),
        working: tasks.running().next().map(|t| t.fraction),
        server_asleep: server_asleep(site_off, features),
        friend_in,
    }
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
    site_off
        || features
            .iter()
            .any(|f| f.game_server() == Some(GameServer::Asleep))
}

/// Has the player a buddy to show? Not before they met it, not once they
/// signed out (or the site wants them to sign in, if it can), and not while
/// they asked for just the useful stuff (the buddy is kept).
pub fn has_buddy(settings: &Settings) -> bool {
    !settings.buddy.name.is_empty() && !settings.just_useful && past_door(settings)
}

/// Is the player past the door (signed in, or the site doesn't want that)?
fn past_door(settings: &Settings) -> bool {
    settings.account.is_some() || !(settings.sign_in_needed && settings.sign_in_ready)
}

/// May the app ask the site about buddies before there is one (for the
/// animals already taken)? Not with usage off: nothing goes out then.
/// Nor with just the useful stuff: a post without a card would take the kept
/// buddy out of its friends' sight.
pub fn may_ask(settings: &Settings) -> bool {
    !settings.skip_usage_id && !settings.just_useful && past_door(settings)
}

/// What the player's hand-picked buddy is filed under in the pack list.
pub fn picked_under(settings: &Settings) -> String {
    match &settings.account {
        Some(me) if !me.pick_key.is_empty() => me.pick_key.clone(),
        _ => pick_key(&settings.install_id),
    }
}

/// The player's key in the lineup.
pub fn key(settings: &Settings) -> String {
    settings
        .account
        .as_ref()
        .map_or_else(|| pick_key(&settings.install_id), |me| me.key.clone())
}

/// What the questions roll with: this PC's install id, unless the account's
/// buddy comes from another one. Two players on one PC must not get the same.
fn seed(settings: &Settings) -> String {
    let under = picked_under(settings);
    let seed = if under == pick_key(&settings.install_id) {
        settings.install_id.clone()
    } else {
        under
    };
    // After a wipe the roll is a new one, or the same answers (and every
    // skip) would bring back the same buddy.
    match settings.buddy_wipe {
        0 => seed,
        n => format!("{seed}#{n}"),
    }
}

/// The owner's buddy wipe: this PC's buddy goes, and it hatches again. With
/// `everything` its best score and what it wore go too (the igloo's own part is
/// `Games::wipe`). Returns whether there was a buddy to take; `None`: this PC
/// has been through this wipe already.
pub fn wipe(settings: &mut Settings, wipe: &Wipe) -> Option<bool> {
    if wipe.number <= settings.buddy_wipe {
        return None;
    }
    let everything = wipe.everything > settings.buddy_wipe;
    settings.buddy_wipe = wipe.number;
    // There is a new buddy to hatch: the whole Banada for that.
    if !settings.buddy.name.is_empty() {
        settings.just_useful = false;
    }
    let old = &settings.buddy;
    // None yet, or one that hatched after the wipe while the site was off.
    if old.name.is_empty() || old.hatched_at >= wipe.at {
        return Some(false);
    }
    let mut memories = Memories::default();
    memories.quiet = old.memories.quiet;
    // Mr. Walrus doesn't forget that he gave his name.
    memories.walrus.named = old.memories.walrus.named;
    // The old one isn't gone: it moves into the village.
    let mut residents = old.residents.clone();
    let left = Resident {
        name: old.name.clone(),
        buddy: of(settings).buddy,
    };
    banada_core::account::move_in(&mut residents, &[left]);
    let old = &settings.buddy;
    settings.buddy = BuddySave {
        residents,
        version: old.version.clone(),
        pick: old.pick,
        memories,
        best: if everything { 0 } else { old.best },
        wear: old.wear.filter(|_| !everything),
        ..BuddySave::default()
    };
    Some(true)
}

/// The buddy of these settings: the owner's pick, else who hatched from the
/// player's answers, else the account's, else the install id's own. Its aura
/// is the pick's, else what came of the questions; `None` until they were
/// answered or skipped.
pub fn of(settings: &Settings) -> Dressed {
    let save = &settings.buddy;
    let stage = growth::stage(save);
    let met = save.met.as_ref();
    // What it was changed to later (reroll, testing editor) beats all that.
    let mut buddy = save
        .made
        .buddy
        .or(save.pick)
        .or(met.and_then(|m| m.own))
        .or(settings.account.as_ref().map(|me| me.buddy))
        .unwrap_or_else(|| Buddy::of(&settings.install_id));
    buddy.aura = buddy.aura.or(met.map(|m| m.aura));
    // A hatchling is too small for hats.
    let hat = save
        .wearing
        .filter(|h| stage > Stage::Hatchling && save.hats.contains(h));
    Dressed {
        buddy,
        stage,
        hat,
        // The hat may have been put on at another PC.
        wear: save
            .wear
            .filter(|item| !hat.is_some_and(|h| art::same_spot(h, *item))),
        night: save.night.is_some(),
        crown: false,
        star: false,
        alien: false,
        look: 0,
        worn_branch: None,
    }
    .worn(save.made.worn)
}

/// Did it hatch before there were questions, and not get its aura yet?
pub fn needs_aura(settings: &Settings) -> bool {
    has_buddy(settings) && of(settings).buddy.aura.is_none()
}

/// The questions are done, for good. `hatched`: they came after the buddy,
/// which stays who it is and only gets its aura.
/// `taken`: the animals other friends hold (one per person); a buddy that
/// hasn't hatched rolls among the rest.
fn met(seed: &str, done: quiz::Done, hatched: bool, taken: &[Species]) -> Met {
    match done {
        quiz::Done::Answered(answers) => Met {
            answers: Some(answers),
            traits: answers.traits().map(str::to_owned).to_vec(),
            own: (!hatched).then(|| answers.buddy_among(seed, taken)),
            aura: answers.aura(seed),
        },
        quiz::Done::Skipped => Met {
            answers: None,
            traits: Vec::new(),
            // Whoever skips gets the id's own colours and temper, and an animal
            // nobody holds. It is kept, so more animals later swap nobody's.
            own: (!hatched).then(|| Buddy::of_among(seed, taken)),
            aura: Aura::of(seed),
        },
    }
}

/// The time that moves a buddy: it breathes, and its aura drifts. Asks for the
/// next picture of it too. `None`: nothing should move. For the one or two a
/// page is about; a list of them uses `aura_time`.
pub fn alive(ui: &egui::Ui, d: &Dressed, moves: bool) -> Option<f64> {
    if !moves || !kit::smooth::watched(ui.ctx()) {
        return None;
    }
    kit::smooth::next(ui.ctx());
    aura_time(ui, d, moves).or_else(|| Some(ui.input(|i| i.time)))
}

/// The time that moves a buddy's aura; asks for the next picture of it too.
/// `None`: it has none, or nothing should move.
pub fn aura_time(ui: &egui::Ui, d: &Dressed, moves: bool) -> Option<f64> {
    d.buddy
        .aura
        .as_ref()
        .filter(|_| moves && kit::smooth::watched(ui.ctx()))?;
    kit::smooth::next(ui.ctx());
    Some(ui.input(|i| i.time))
}

/// Enough treats this week: a bonus day.
pub use growth::treated;
pub use unlocks::{feats_shown, had_one_before, hats_shown, shelved_feat, shelved_page, Opened};

/// What friends may see of it. `None`: not met yet, or the player turned
/// usage off.
pub fn card(settings: &Settings) -> Option<Card> {
    let save = &settings.buddy;
    if !has_buddy(settings) || settings.skip_usage_id {
        return None;
    }
    let dressed = of(settings);
    Some(Card {
        name: save.name.clone(),
        buddy: dressed.buddy,
        days: save.days,
        hat: dressed.hat.map(|h| h.word().to_owned()),
        best: save.best,
        extra: save.extra,
        feats: save.feats.iter().map(|f| f.word().to_owned()).collect(),
        grown: save.made.stage,
        // Only so the player's own place in the lineup shows it: the site
        // ignores what an app says here.
        night: save.night,
        worn: save.made.worn,
        // The rides are in the igloo's file: the shell adds them to the post.
        pulse: Vec::new(),
    })
}

/// What goes to the site: the card, and for an account all that belongs to
/// its buddy, so the player's other PCs know it too. `doing`: what this PC is
/// busy with, kept back while appearing offline.
pub fn post(settings: &Settings, doing: Option<Doing>) -> CardPost {
    let card = card(settings);
    let keep = (card.is_some() && settings.account.is_some()).then(|| settings.buddy.keep());
    let appear_offline = card.is_some() && settings.appear_offline;
    let status = doing.filter(|_| card.is_some() && !appear_offline);
    let visitors = card.is_some().then_some(!settings.skip_visits);
    let edits = card.is_some();
    let replies = card.is_some();
    CardPost {
        card,
        keep,
        appear_offline,
        status,
        visitors,
        edits,
        replies,
        wipe: settings.buddy_wipe,
        ..CardPost::default()
    }
}

/// Why the buddy is awake while everything is up to date.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Up {
    /// It has no aura yet, and noticed.
    Missing,
    /// It is late, and both are night owls.
    Late,
}

pub struct BuddyUi {
    /// Back after a long while: Home sums it up until "Okay".
    pub welcome: bool,
    /// Thaw & Order and the trophies, as the shell last worked them out.
    pub talk: crate::shell::games::room::talk::Shown,
    /// Time in its games: the day, when last seen playing, how long so far.
    together: Option<(String, Instant, Duration)>,
    hatch: hatch::Hatch,
    /// The four questions, while they are asked.
    quiz: Option<quiz::Quiz>,
    /// The aura was just found: show it before going back to Home.
    found: bool,
    /// "How we met" is open (from its menu).
    how_we_met: bool,
    /// Its page asks "really?" before the one reroll.
    rerolling: bool,
    /// The part of its page shown.
    pub(super) tab: page::Tab,
    /// The whole guestbook is open over its page.
    all_guests: bool,
    up: Option<Up>,
    pub mood: Mood,
    /// Who came in last: they stand beside it while it waves.
    visitor: Option<Friend>,
    /// Something failed, and nothing has worked since.
    broke: bool,
    /// Its menu is open: it is awake and listens.
    chatting: bool,
    voice: talk::Voice,
    jam: jam::Jam,
    /// The visit whose guest it has said something about.
    welcomed: Option<String>,
    /// A visitor is by the igloo: the buddy stays up for it.
    guest_over: bool,
    /// It has told of its last outing (`take_told_home`).
    told_home: bool,
    /// Friends who are here now and have a name.
    here: Vec<talk::Guest>,
    /// It has opened a Master's envelope.
    enveloped: bool,
    /// Can the player see the window, and since when can't they.
    open: bool,
    closed: Option<Instant>,
    petted: Option<Instant>,
    /// Ellie Mae, on Home.
    keeper: ellie::Keeper,
    /// Home's village.
    pub(crate) village: village::View,
    /// The names to pick another from, while the player does.
    rename: Option<Wheel>,
    /// When the running work began.
    working_since: Option<Instant>,
    /// When it first told that the server sleeps, for as long as it does.
    server_told: Option<Instant>,
    /// When Play was last pressed.
    played: Option<Instant>,
    /// The game runs: when it was last seen, and for how long since the last
    /// full minute.
    playing: Option<(Instant, Duration)>,
    /// For the year's longest sitting.
    sitting: year::Sitting,
    /// Growth points it just got.
    gained: Option<(u32, Instant)>,
    /// It was fed since Banada started: glad, and wide awake.
    happy: bool,
    /// The scene for a new Starborn, while it plays: when it began and when
    /// it was last drawn.
    reveal: Option<(Instant, Instant)>,
    /// Treats in its jar: which tricks it knows.
    jar: u32,
    /// The player's last input in the window, the time as of this frame, and
    /// whether the window is away in the tray. For dozing.
    last_input: Instant,
    now: Instant,
    hidden: bool,
    /// Looked up every frame: the hour, days together and its temper.
    hour: u16,
    days: u32,
    temper: Temper,
    /// Its own number: which habit when.
    habit_seed: u32,
    /// The moments it has told of, and whether each habit is still new.
    moments: Vec<(Moment, bool)>,
    /// The habit of a moment just told, and since when it shows it.
    show_off: Option<(u8, Option<f64>)>,
    /// The little ice rink is out: its short walk is a glide towards it.
    rink: bool,
    /// It was just woken from a doze: it stretches.
    woke: Option<Instant>,
    /// Its page shows the ice around the newly unlocked stage break, since
    /// then.
    thaw: Option<Instant>,
    /// Home should scroll to its Updates list (the player said yes to several).
    pub show_updates: bool,
    /// Home's Arrange mode, while it is on.
    pub arranging: Option<village::arrange::Arranging>,
    /// Windows' "Animation effects" switch, looked up now and then.
    motion: (bool, Option<Instant>),
    /// Debug builds: `BANADA_BUDDY_PREVIEW`.
    #[cfg(debug_assertions)]
    preview: Option<Mood>,
    /// `menu` in it: open the buddy's menu.
    #[cfg(debug_assertions)]
    preview_menu: bool,
    /// `talk` in it: speak up even though the window isn't in front.
    #[cfg(debug_assertions)]
    preview_talk: bool,
    /// `jam` in it: music is on.
    #[cfg(debug_assertions)]
    preview_jam: bool,
    /// `asleep` or `potter` in it: asleep or not, whatever the time.
    #[cfg(debug_assertions)]
    preview_asleep: Option<bool>,
    /// `potter-N` in it: habit N, held at one moment (in its lengths).
    #[cfg(debug_assertions)]
    preview_habit: Option<(u8, f32)>,
}

impl Default for BuddyUi {
    fn default() -> Self {
        BuddyUi {
            welcome: false,
            talk: Default::default(),
            together: None,
            hatch: Default::default(),
            quiz: None,
            found: false,
            how_we_met: false,
            rerolling: false,
            tab: Default::default(),
            all_guests: false,
            up: None,
            mood: Mood::UpToDate,
            rink: false,
            visitor: None,
            broke: false,
            chatting: false,
            voice: Default::default(),
            jam: Default::default(),
            guest_over: false,
            told_home: false,
            welcomed: None,
            here: Vec::new(),
            enveloped: false,
            open: false,
            closed: None,
            petted: None,
            keeper: Default::default(),
            village: Default::default(),
            rename: None,
            working_since: None,
            server_told: None,
            played: None,
            playing: None,
            sitting: Default::default(),
            gained: None,
            happy: false,
            reveal: None,
            jar: 0,
            last_input: Instant::now(),
            now: Instant::now(),
            hidden: false,
            hour: 12,
            days: 2,
            temper: Temper::Brave,
            habit_seed: 0,
            moments: Vec::new(),
            show_off: None,
            woke: None,
            thaw: None,
            show_updates: false,
            arranging: None,
            motion: (true, None),
            #[cfg(debug_assertions)]
            preview: None,
            #[cfg(debug_assertions)]
            preview_menu: false,
            #[cfg(debug_assertions)]
            preview_talk: false,
            #[cfg(debug_assertions)]
            preview_jam: false,
            #[cfg(debug_assertions)]
            preview_asleep: None,
            #[cfg(debug_assertions)]
            preview_habit: None,
        }
    }
}

impl BuddyUi {
    /// The buddy was wiped: whatever was open about it is closed, and the
    /// next one gets a fresh block of ice.
    pub fn start_over(&mut self) {
        let new = BuddyUi::default();
        (self.hatch, self.quiz, self.found) = (new.hatch, new.quiz, new.found);
        (self.how_we_met, self.rerolling, self.rename, self.thaw) = (false, false, None, None);
        (self.happy, self.jar, self.gained, self.welcomed) = (false, 0, None, None);
        (self.moments, self.show_off, self.woke) = (Vec::new(), None, None);
    }

    /// The ice is open, but the buddy has no name yet.
    pub fn just_met(&self, settings: &SettingsStore) -> bool {
        self.door(settings.get()) == Door::Hatch && self.hatch.out()
    }

    /// What the player finds now: signing in, the ice, or Banada.
    pub fn door(&self, settings: &Settings) -> Door {
        let begun = settings.buddy.met.is_some()
            || self.quiz.as_ref().is_some_and(quiz::Quiz::begun)
            || self.hatch.begun();
        door(settings, begun)
    }

    /// Is something on that needs the whole window (`first_meeting`)?
    pub fn has_the_window(&self, settings: &SettingsStore) -> bool {
        self.door(settings.get()) == Door::Hatch
            || has_buddy(settings.get()) && (self.quiz.is_some() || self.found)
    }

    /// The first meeting, instead of every page: the questions, the ice, and
    /// a name. For a buddy that was here before the questions, only those and
    /// the aura that comes of them.
    pub fn first_meeting(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut SettingsStore,
        taken: &[Species],
    ) {
        let moves = self.moves();
        let hatched = !settings.get().buddy.name.is_empty();
        if self.found {
            self.found = !found(ui, settings.get(), moves);
            return;
        }
        if hatched && !needs_aura(settings.get()) {
            // Answered on another PC meanwhile.
            self.quiz = None;
            ui.ctx().request_repaint();
            return;
        }
        if hatched || settings.get().buddy.met.is_none() {
            let dressed = of(settings.get());
            let who = if hatched {
                quiz::For::Hatched(&dressed)
            } else {
                quiz::For::Egg
            };
            if let Some(done) = self.quiz.get_or_insert_default().show(ui, &who, moves) {
                self.quiz = None;
                self.found = hatched && matches!(done, quiz::Done::Answered(_));
                settings.update(|s| s.buddy.met = Some(met(&seed(s), done, hatched, taken)));
                ui.ctx().request_repaint();
            }
            return;
        }
        let roll = seed(settings.get());
        match self.hatch.show(ui, settings.get(), &roll, taken, moves) {
            Some(hatch::Step::Thawed(species)) => settings.update(|s| {
                let buddy = Buddy {
                    species,
                    aura: None,
                    ..of(s).buddy
                };
                if let Some(met) = &mut s.buddy.met {
                    met.own = Some(buddy);
                    s.buddy.chosen = true;
                }
                // Or the same account's earlier roll would stand.
            }),
            Some(hatch::Step::Named(name)) => settings.update(|s| {
                s.buddy.style(|b| b.name = name);
                s.buddy.since = crate::services::local_date();
                // `style` has just put the time there.
                s.buddy.hatched_at = s.buddy.styled;
                // Not for one who was here before a reset (`had_one_before`).
                s.buddy.gradual = s.buddy.gradual.or(Some(true));
                s.buddy.told_open = 0;
                // Mr. Walrus shows a new buddy's friend round.
                s.buddy.tour = Some(Default::default());
            }),
            None => {}
        }
    }

    /// The player did something that helps it grow.
    pub fn did(&mut self, deed: &Deed, settings: &mut SettingsStore, notes: &mut Notifications) {
        if !has_buddy(settings.get()) {
            return;
        }
        let points = growth::did(deed, settings, notes, &crate::services::local_date());
        self.gain(points);
    }

    /// Check my PC finished (`growth::checked`).
    pub fn checked(
        &mut self,
        checkup: &Checkup,
        settings: &mut SettingsStore,
        notes: &mut Notifications,
    ) {
        if has_buddy(settings.get()) {
            growth::checked(checkup, settings, notes, &crate::services::local_date());
        }
    }

    /// A slide in Snow Run ended.
    pub fn slid(&mut self, metres: u32, settings: &mut SettingsStore, notes: &mut Notifications) {
        if metres >= growth::SLIDE {
            self.did(&Deed::Slide, settings, notes);
        }
    }

    fn gain(&mut self, points: u32) {
        if points > 0 {
            self.gained = Some((points, Instant::now()));
        }
    }

    /// The player just did something on one of the buddy's games.
    pub fn at_play(&mut self, settings: &mut SettingsStore, notes: &mut Notifications) {
        /// A longer pause than this wasn't playing.
        const PAUSE: Duration = Duration::from_secs(30);
        let now = Instant::now();
        let today = crate::services::local_date();
        let (day, seen, spent) = self
            .together
            .take()
            .unwrap_or_else(|| (today.clone(), now, Duration::ZERO));
        let gap = now.duration_since(seen);
        let spent = if day != today {
            Duration::ZERO
        } else if gap < PAUSE {
            spent + gap
        } else {
            spent
        };
        if spent >= growth::TOGETHER {
            self.did(&Deed::Together, settings, notes);
        }
        self.together = Some((today, now, spent));
    }

    /// Time the game, a minute at a time.
    /// `pack`: the one being played, if any.
    fn watch_the_game(
        &mut self,
        pack: Option<&str>,
        settings: &mut SettingsStore,
        notes: &mut Notifications,
    ) {
        let Some(pack) = pack else {
            self.playing = None;
            self.sitting.stop();
            return;
        };
        self.sitting.playing(pack);
        const MINUTE: Duration = Duration::from_secs(60);
        let now = Instant::now();
        let (seen, mut spent) = self.playing.unwrap_or((now, Duration::ZERO));
        // A PC that slept wasn't playing.
        if now.duration_since(seen) > SAME_VISIT {
            self.sitting.stop();
        }
        spent += now.duration_since(seen).min(MINUTE);
        if spent >= MINUTE {
            spent -= MINUTE;
            let today = local_date();
            let points = growth::played_a_minute(settings, notes, &today);
            settings.update(|s| s.buddy.memories.played(pack, s.buddy.today_played, &today));
            if let Some(year) = year::year_of(&today) {
                let sitting = self.sitting.minute(pack, year);
                settings.note(year::Event::Minute {
                    pack: pack.to_owned(),
                    sitting,
                });
            }
            self.gain(points);
        }
        self.playing = Some((now, spent));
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

    /// True once after it has said what it had to tell from its last outing.
    pub fn take_told_home(&mut self) -> bool {
        std::mem::take(&mut self.told_home)
    }

    pub fn came_in(&mut self, friend: Option<&Friend>) {
        if self.visitor.as_ref() != friend {
            self.visitor = friend.cloned();
        }
    }

    /// Buddies came over, or this one went out: the visiting achievements.
    pub fn visited(
        &mut self,
        feats: &[Feat],
        settings: &mut SettingsStore,
        notes: &mut Notifications,
    ) {
        if has_buddy(settings.get())
            && feats
                .iter()
                .any(|f| !settings.get().buddy.feats.contains(f))
        {
            growth::achieve(feats, settings, notes);
        }
    }

    /// Who is here with the player right now.
    pub fn meet(&mut self, friends: &[Friend], settings: &mut SettingsStore) {
        let today = local_date();
        for f in friends.iter().filter(|f| f.here) {
            if settings.get().buddy.memories.is_new_today(&f.key, &today) {
                settings.update(|s| s.buddy.memories.met(&f.key, &f.owner, &today));
                settings.note(year::Event::Together {
                    key: f.key.clone(),
                    name: f.owner.clone(),
                });
            }
        }
        let pals = &settings.get().buddy.memories.pals;
        self.here = friends
            .iter()
            .filter(|f| f.here && !f.owner.is_empty())
            .map(|f| talk::Guest {
                who: f.owner.clone(),
                pal: f.card.name.clone(),
                days: pals.get(&f.key).map_or(0, |p| p.days),
            })
            .collect();
    }

    /// Notice the player coming in: a new day, or back after a while.
    fn visits(&mut self, open: bool, settings: &mut SettingsStore) {
        let was_open = std::mem::replace(&mut self.open, open);
        if !open {
            if was_open {
                self.closed = Some(Instant::now());
            }
            return;
        }
        let today = local_date();
        let new_day = settings.get().buddy.memories.seen != today;
        if !new_day && (was_open || self.closed.is_some_and(|at| at.elapsed() < SAME_VISIT)) {
            return;
        }
        settings.note(year::Event::Opened { hour: local_hour() });
        settings.update(|s| {
            let save = &mut s.buddy;
            // A chapter it was in the middle of is told from its start again.
            save.memories.story.beat = 0;
            if save.memories.visit(&today, local_hour()) {
                if MILESTONES.contains(&save.days) {
                    save.memories.news(&today, "days", &save.days.to_string());
                }
                // The day it moved in, a year or more later.
                if days_between(&save.since, &today) > 300 && save.since.get(4..) == today.get(4..)
                {
                    save.memories.news(&today, "year", &today[..4]);
                }
            }
        });
        self.voice.visit(Instant::now());
    }

    /// Say something: `what` picks the words from what it knows.
    fn talk(
        &mut self,
        settings: &mut SettingsStore,
        owner: &str,
        what: impl FnOnce(&talk::Scene, &mut Memories, &mut talk::Dice) -> Option<String>,
    ) {
        let mut here = self.here.clone();
        if !here.is_empty() {
            // Not always about the same friend.
            let first = self.voice.dice.roll(here.len());
            here.rotate_left(first);
        }
        let scene = talk::Scene {
            enveloped: self.enveloped,
            ..talk::Scene::of(settings.get(), owner, here)
        };
        let mut memories = settings.get().buddy.memories.clone();
        let words = what(&scene, &mut memories, &mut self.voice.dice);
        let telling = memories.story.beat > 0;
        settings.update(|s| s.buddy.memories = memories);
        if let Some(words) = words {
            self.voice.say(words, Instant::now());
            // In the middle of a chapter the next beat follows soon.
            if telling {
                self.voice.goes_on();
            }
        }
    }

    /// Every frame, also in the tray: the mood, the time played, and what was
    /// achieved.
    /// `open` = the player can see the window.
    pub fn poll(
        &mut self,
        facts: &Facts,
        features: &[Box<dyn Feature>],
        settings: &mut SettingsStore,
        notes: &mut Notifications,
        open: bool,
    ) {
        self.mood = mood(self.broke, facts);
        #[cfg(debug_assertions)]
        if let Some(mood) = self.preview {
            self.mood = mood;
        }
        let answers = settings.get().buddy.met.as_ref().and_then(|m| m.answers);
        self.up = if needs_aura(settings.get()) {
            Some(Up::Missing)
        } else {
            answers
                .filter(|a| a.night_owl() && lines::is_night(local_hour()))
                .map(|_| Up::Late)
        };
        if !facts.server_asleep && self.mood != Mood::ServerAsleep {
            self.server_told = None;
        }
        match facts.working {
            Some(_) => self.working_since = self.working_since.or_else(|| Some(Instant::now())),
            None => self.working_since = None,
        }
        if !has_buddy(settings.get()) {
            return;
        }
        // A buddy that was already here keeps everything.
        if settings.get().buddy.gradual.is_none() {
            settings.update(|s| s.buddy.gradual = Some(false));
        }
        if open {
            growth::another_day(settings, notes, &local_date());
            if let Some(moment) = growth::next_moment(settings, notes, &local_date()) {
                // It does the new thing right away.
                self.show_off = Some((potter::of(moment), None));
            }
            self.announce_openings(settings, notes);
        }
        self.look_at(settings.get());
        self.visits(open, settings);
        if settings.get().buddy.version != env!("CARGO_PKG_VERSION") {
            // Banada itself was updated (not: this is the first time it looks).
            if !settings.get().buddy.version.is_empty() {
                self.did(&Deed::Brought("banada".into()), settings, notes);
            }
            settings.update(|s| s.buddy.version = env!("CARGO_PKG_VERSION").into());
        }
        let pack = features.iter().find_map(|f| f.played());
        let runs = pack.is_some();
        self.watch_the_game(pack.as_deref(), settings, notes);
        let players = features.iter().filter_map(|f| match f.game_server() {
            Some(GameServer::Awake { players }) => Some(players),
            _ => None,
        });
        let playing = runs || self.played.is_some_and(|at| at.elapsed() < PLAYING_FOR);
        let seen: Vec<Feat> = [
            (Feat::Unpacked, features.iter().any(|f| f.has_installed())),
            (
                Feat::FullIgloo,
                playing && players.max().unwrap_or(0) >= PARTY,
            ),
            (Feat::NightWatch, open && facts.server_asleep),
        ]
        .into_iter()
        .filter_map(|(feat, now)| now.then_some(feat))
        .collect();
        growth::achieve(&seen, settings, notes);
    }

    /// What dozing and pottering go by.
    fn look_at(&mut self, settings: &Settings) {
        let save = &settings.buddy;
        (self.hour, self.days, self.temper) = (local_hour(), save.days, of(settings).buddy.temper);
        self.habit_seed = line_id(&settings.install_id);
        self.moments = Moment::ALL
            .into_iter()
            .filter_map(|m| {
                let i = save.moments_told.iter().position(|w| w == m.word())?;
                let came = save.moment_days.get(i).copied().unwrap_or(0);
                Some((m, save.days.saturating_sub(came) < potter::NEW_FOR))
            })
            .collect();
    }

    /// Every frame: the time, and whether the window is away in the tray,
    /// which counts as nobody here from the moment it went.
    pub fn clock(&mut self, now: Instant, hidden: bool) {
        self.now = now;
        if hidden && !self.hidden {
            self.last_input = now;
        }
        self.hidden = hidden;
    }

    /// Every frame with a window: the player's pointer and keys in it.
    pub fn watch_input(&mut self, ctx: &egui::Context) {
        use egui::Event::*;
        let input = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    PointerMoved(_)
                        | PointerButton { .. }
                        | MouseWheel { .. }
                        | Key { .. }
                        | Text(_)
                        | Paste(_)
                        | Copy
                        | Cut
                        | Touch { .. }
                        | Zoom(_)
                )
            })
        });
        self.notice(Instant::now(), input);
        // Looked at again when it would doze off, if nothing else repaints.
        if let Some(left) = self.doze_after().checked_sub(self.idle()) {
            ctx.request_repaint_after(left + Duration::from_millis(100));
        }
    }

    fn notice(&mut self, now: Instant, input: bool) {
        self.now = now;
        if !input {
            return;
        }
        // Night sleep isn't broken by the mouse, so only a doze ends here.
        let dozing = self.asleep() && !self.bedtime();
        self.last_input = now;
        if dozing {
            self.woke = Some(now);
        }
    }

    fn idle(&self) -> Duration {
        self.now.saturating_duration_since(self.last_input)
    }

    fn first_day(&self) -> bool {
        self.days <= 1
    }

    /// Late at night. Not on its first day: a buddy just hatched is awake.
    fn bedtime(&self) -> bool {
        lines::is_night(self.hour) && !self.first_day()
    }

    fn doze_after(&self) -> Duration {
        match self.temper {
            _ if self.first_day() => FIRST_DAY_DOZES_AFTER,
            Temper::Sleepy => SLEEPY_DOZES_AFTER,
            _ => DOZE_AFTER,
        }
    }

    /// Say so, once, when something new has opened.
    fn announce_openings(&mut self, settings: &mut SettingsStore, notes: &mut Notifications) {
        let save = &settings.get().buddy;
        let Some((told, news)) = Opened::news(save) else {
            return;
        };
        let name = save.name.clone();
        let quiet = save.memories.quiet;
        for new in news {
            notes.push(
                crate::services::notify::Level::Success,
                new.title(&name),
                new.words(),
            );
            if !quiet {
                self.voice.say(new.said().to_owned(), Instant::now());
            }
        }
        settings.update(|s| s.buddy.told_open = told);
    }

    /// What plays on this PC. Returns how soon to call this again.
    pub fn hear(&mut self, playing: Option<Playing>) -> Option<Duration> {
        #[cfg(debug_assertions)]
        let playing = playing.or(self.preview_jam.then(|| Playing {
            title: "Night Drive".into(),
            artist: "The Floes".into(),
            tellable: false,
        }));
        self.jam.hear(Instant::now(), playing.as_ref())
    }

    /// Does it dance? Trouble, work and a visitor at the door come first.
    fn jams(&self) -> bool {
        self.jam.on() && (talk::calm(self.mood) || matches!(self.mood, Mood::Update(_)))
    }

    /// From the Pantry: fed today, and how full the jar is.
    pub fn treats(&mut self, happy: bool, jar: u32) {
        (self.happy, self.jar) = (happy, jar);
    }

    /// From the Levels page: it has opened a Master's envelope.
    pub fn enveloped(&mut self, open: bool) {
        self.enveloped = open;
    }

    /// Does Windows want things to move? (Settings, Accessibility, Animation effects.)
    pub fn moves(&mut self) -> bool {
        if self
            .motion
            .1
            .is_none_or(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.motion = (crate::services::animations_on(), Some(Instant::now()));
        }
        self.motion.0
    }

    /// What the sidebar says it is doing.
    fn doing(&self) -> &'static str {
        match (self.mood, self.up) {
            _ if self.jams() => "Dancing",
            (Mood::UpToDate | Mood::ServerAsleep, _) if self.happy => "Happy",
            (Mood::UpToDate | Mood::ServerAsleep, Some(Up::Late)) => "Up late",
            (Mood::UpToDate, Some(Up::Missing)) => "Awake",
            (Mood::UpToDate, _) if self.asleep() => "Asleep",
            (Mood::UpToDate, _) if self.first_day() => "Exploring",
            (mood, _) => mood.word(),
        }
    }

    /// Time for a slide: the server sleeps, or the work is a long one.
    fn offers_a_slide(&self) -> bool {
        if shelved_page(Page::SnowRun) {
            return false;
        }
        match self.mood {
            Mood::ServerAsleep => true,
            Mood::Installing(_) => self
                .working_since
                .is_some_and(|at| at.elapsed() > LONG_WORK),
            _ => false,
        }
    }

    /// Do its mood's words show? The sleeping server is told once, or the
    /// buddy would say nothing else for as long as the server is off.
    fn tells(&mut self) -> bool {
        self.mood != Mood::ServerAsleep
            || self.server_told.get_or_insert_with(Instant::now).elapsed() < TELLS_OF_SERVER
    }

    /// Dozing: nothing to do, nothing to say, no treat to be glad about,
    /// nothing keeps it up, and it is late or nobody has been here a while.
    fn asleep(&self) -> bool {
        #[cfg(debug_assertions)]
        if let Some(forced) = self.preview_asleep {
            return forced;
        }
        !self.guest_over
            && self.mood == Mood::UpToDate
            && self.up.is_none()
            && !self.happy
            && !self.jams()
            && !self.chatting
            && !self.voice.speaking()
            && self.show_off.is_none()
            && self.reveal.is_none()
            && (self.bedtime() || self.idle() >= self.doze_after())
    }

    /// Its small talk on Home right now, if any. `focused`: the player looks
    /// at Banada.
    fn small_talk(
        &mut self,
        ctx: &egui::Context,
        focused: bool,
        settings: &mut SettingsStore,
        owner: &str,
        guest: Option<&Staying>,
    ) -> Option<String> {
        let now = Instant::now();
        let mut words = self.voice.saying(now, self.chatting).map(str::to_owned);
        let may = focused
            && talk::calm(self.mood)
            && self.up != Some(Up::Missing)
            && self.playing.is_none()
            && settings.get().buddy_may_chat();
        // Nothing else of its own gets between the beats of a chapter.
        let telling = settings.get().buddy.memories.story.beat > 0;
        // Somebody came over: a word about them, once, after the hello.
        let welcome = guest.filter(|g| {
            may && !telling && !self.voice.greets() && self.welcomed.as_ref() != Some(&g.id)
        });
        if let (None, Some(guest)) = (&words, welcome) {
            self.welcomed = Some(guest.id.clone());
            let friend = talk::Guest {
                who: guest.who.clone(),
                pal: guest.card.name.clone(),
                days: 0,
            };
            let here = std::mem::replace(&mut self.here, vec![friend]);
            self.talk(settings, owner, |scene, m, dice| {
                talk::pick(For::Visitor, scene, m, None, dice)
            });
            self.here = here;
            self.voice.spoke(now, of(settings.get()).buddy.temper);
            words = self.voice.saying(now, true).map(str::to_owned);
        }
        if words.is_none() && may {
            if let Some(hello) = self.voice.speaks_up(now, of(settings.get()).buddy.temper) {
                self.talk(settings, owner, |scene, m, dice| {
                    talk::speak(hello, scene, m, dice)
                });
                words = self.voice.saying(now, true).map(str::to_owned);
            } else if let Some(song) = (self.jams() && !telling && !self.voice.greets())
                .then(|| self.jam.remark(now))
                .flatten()
            {
                self.talk(settings, owner, |scene, m, dice| {
                    talk::about_song(song, scene, m, dice)
                });
                self.voice.spoke(now, of(settings.get()).buddy.temper);
                words = self.voice.saying(now, true).map(str::to_owned);
            }
        }
        if words.is_some() || may {
            if let Some(wait) = self.voice.wait(now) {
                ctx.request_repaint_after(wait);
            }
        }
        words
    }

    // ------------------------------------------------------------- Home ---

    /// A moment was just told: the new habit starts when the buddy is next
    /// seen at rest, once. Without movement there is nothing to show.
    fn show_off_at(&mut self, time: f64, moves: bool) {
        let Some((habit, from)) = self.show_off else {
            return;
        };
        match from {
            _ if !moves => self.show_off = None,
            // A habit that needs room waits for the visitor to leave.
            None if self.mood == Mood::UpToDate
                && !self.jams()
                && potter::with_room(habit, self.guest_over, 0) == habit =>
            {
                self.show_off = Some((habit, Some(time)));
            }
            Some(from) if time - from >= potter::EVERY => self.show_off = None,
            _ => {}
        }
    }

    /// The trick from the treat jar, `t` of the way through it.
    fn trick(&self, time: f64, t: f32, size: f32) -> Act {
        let known = Trick::known(self.jar).count();
        let (shift, pose) = tricks::at(Trick::ALL[(time / 21.0) as usize % known], t);
        Act {
            x: shift.x * size,
            lift: -shift.y * size,
            angle: pose.angle,
            scale: pose.scale,
            turned: pose.flip,
            next: 1.0 / 30.0,
            ..Act::default()
        }
    }

    /// Habit `habit`, `since` seconds after it began. `rest`: seconds until
    /// the next one.
    fn habit(habit: u8, since: f32, size: f32, rest: f64) -> Act {
        let len = potter::length(habit);
        if since < len {
            let (shift, pose, extra) = potter::at(habit, since / len);
            return Act {
                x: shift.x * size,
                lift: -shift.y * size,
                angle: pose.angle,
                scale: pose.scale,
                turned: pose.flip,
                extra,
                next: 1.0 / 30.0,
                ..Act::default()
            };
        }
        let (extra, fades) = potter::left(habit, since - len);
        Act {
            extra,
            next: if fades { 0.1 } else { rest },
            ..Act::default()
        }
    }

    /// Up to date and awake: a habit now and then, and every third 7 seconds
    /// a trick, if the treat jar taught it one.
    fn potter(&self, time: f64, d: &Dressed, size: f32) -> Act {
        #[cfg(debug_assertions)]
        if let Some((habit, at)) = self.preview_habit {
            return Act {
                next: 60.0,
                ..Self::habit(habit, at * potter::length(habit), size, 60.0)
            };
        }
        // It listens while its menu is open, and holds still for a scene.
        if self.chatting || self.reveal.is_some() {
            return Act::default();
        }
        if let Some((habit, Some(from))) = self.show_off {
            let since = (time - from) as f32;
            return Self::habit(habit, since, size, (potter::EVERY - (time - from)).max(0.1));
        }
        let tricks = self.jar >= Trick::ALL[0].at();
        let every = if self.first_day() {
            potter::EVERY_AT_FIRST
        } else {
            potter::EVERY
        };
        let (slot, at) = ((time / every) as u64, time % every);
        let habit = potter::with_room(
            potter::pick(&self.moments, slot, self.habit_seed),
            self.guest_over,
            slot,
        );
        // A trick has 1.5 of every 21 seconds, from the 14th. A habit that
        // would run into one is left out.
        let to_window = |from: f64| (14.0 - from).rem_euclid(21.0);
        let (length, trick) = (f64::from(potter::length(habit)), f64::from(tricks::LENGTH));
        let start = to_window(time - at);
        let clash = tricks && (start < length || start > 21.0 - trick);
        let rest = every - at;
        let mut act = if clash {
            Act {
                next: rest,
                ..Act::default()
            }
        } else {
            Self::habit(habit, at as f32, size, rest)
        };
        if self.rink && habit == potter::SHUFFLE {
            act = act.glide(at as f32 / potter::length(habit));
        }
        // What only its species does, now and then between the habits.
        let since = time % 21.0 - 4.0;
        let special = buddy3d::length(d, Play::Special);
        if act.extra.is_none()
            && (0.0..special).contains(&since)
            && at - since >= length
            && at - since + special <= every
        {
            act.play = Some((Play::Special, since));
        }
        if tricks {
            if to_window(time) > 21.0 - trick {
                // What the habit before it left stays.
                let t = (21.0 - to_window(time)) / trick;
                return Act {
                    extra: act.extra,
                    ..self.trick(time, t as f32, size)
                };
            }
            act.next = act.next.min(to_window(time).max(0.01));
        }
        act
    }

    /// The moment it turns Starborn, once: how far the scene on Home is (0 to
    /// 1), or `None` when there is nothing to play. It waits to be looked at;
    /// left halfway, it starts over. Without animations there is only the
    /// line.
    fn reveal_at(
        &mut self,
        settings: &mut SettingsStore,
        focused: bool,
        moves: bool,
    ) -> Option<f32> {
        let save = &settings.get().buddy;
        if save.night.is_none() || save.night_played {
            self.reveal = None;
            return None;
        }
        let now = Instant::now();
        let going = self
            .reveal
            .filter(|(_, seen)| now.duration_since(*seen) < REVEAL_GAP);
        if going.is_none() && !focused {
            return None;
        }
        let began = going.map_or(now, |(began, _)| began);
        let t = now.duration_since(began).as_secs_f32() / REVEAL.as_secs_f32();
        if moves && t < 1.0 {
            self.reveal = Some((began, now));
            return Some(t);
        }
        self.reveal = None;
        let line = REVEAL_LINES[self.voice.dice.roll(REVEAL_LINES.len())];
        self.voice.say(line.to_owned(), now);
        settings.update(|s| s.buddy.night_played = true);
        None
    }

    /// Where it is in its little act right now. Between tricks nothing
    /// moves, so the app isn't kept busy.
    /// `size`: how large it is drawn.
    fn act(&self, time: f64, d: &Dressed, size: f32) -> Act {
        if self.jams() {
            return jam::act(time, d, size);
        }
        const FRAME: f64 = 1.0 / 30.0;
        let mut act = Act::default();
        // `t` runs 0 to 1 over `len` seconds, once every `every` seconds.
        let beat = |every: f64, len: f64| -> Result<f32, f64> {
            let at = time % every;
            if at < len {
                Ok((at / len) as f32)
            } else {
                Err(every - at)
            }
        };
        // A move, once every `every` seconds.
        let once = |play: Play, every: f64| {
            Some((play, time % every)).filter(|(_, at)| *at < buddy3d::length(d, play))
        };
        match self.mood {
            Mood::Installing(_) => {
                // Back and forth along the line.
                let t = (time / 9.0).fract() as f32;
                let there = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
                act.x = -40.0 + 110.0 * there;
                act.away = t < 0.5;
                act.play = Some((Play::Walk, time));
                act.next = FRAME;
            }
            Mood::UpToDate if self.asleep() => {
                act.play = Some((Play::Sleep, time));
                act.next = 0.1;
            }
            Mood::FriendIn => {
                // Turned to the visitor, waving.
                act.away = true;
                act.play = once(Play::Wave, 4.0);
            }
            Mood::Broke => act.play = (time % 5.0 < 1.5).then_some((Play::Shiver, time)),
            Mood::UpToDate => return self.potter(time, d, size),
            // Every third time a trick from the treat jar, if it knows one.
            _ if self.jar >= Trick::ALL[0].at() && (time / 7.0) as u64 % 3 == 2 => {
                match beat(7.0, f64::from(tricks::LENGTH)) {
                    Ok(t) => act = self.trick(time, t, size),
                    Err(wait) => act.next = wait,
                }
            }
            _ => {
                act.play = once(
                    if ((time / 7.0) as u64).is_multiple_of(2) {
                        Play::Happy
                    } else {
                        Play::Special
                    },
                    7.0,
                )
            }
        }
        act
    }

    // ---------------------------------------------------- Sidebar and menu ---

    /// On its patch of snow at the foot of the signpost: `tall` high, its feet
    /// at `foot`, with what it holds and what it just gained. How it is doing
    /// is its tip, and a click opens its page.
    pub fn on_the_snow(
        &mut self,
        ui: &mut egui::Ui,
        settings: &SettingsStore,
        foot: Pos2,
        tall: f32,
    ) -> Option<Nav> {
        let dressed = of(settings.get());
        let rect = Rect::from_min_max(
            foot - vec2(tall * 0.55, tall),
            foot + vec2(tall * 0.55, tall * 0.06),
        )
        .intersect(ui.max_rect());
        let response = ui.interact(
            rect,
            ui.scope_id().with("buddy-on-the-snow"),
            Sense::click(),
        );
        let painter = ui.painter();
        let asleep = self.asleep();
        // A young one is smaller, but never a dot.
        let tall = tall * dressed.relative_size().clamp(0.72, 1.0);
        // What it holds is on its right.
        let beside = matches!(
            self.mood,
            Mood::Update(_) | Mood::FriendIn | Mood::ServerAsleep
        );
        let at = foot - vec2(if beside { tall * 0.14 } else { 0.0 }, 0.0);
        let time = ui.input(|i| i.time);
        let play = (asleep && self.moves()).then_some((Play::Sleep, time));
        art::paint_buddy(
            painter,
            &dressed,
            standing(&dressed, at, tall),
            tall,
            Pose {
                play,
                ..Pose::default()
            },
        );
        paint_prop(
            painter,
            self.mood,
            self.visitor.as_ref(),
            at,
            tall,
            tall / 100.0 * 0.8,
            asleep,
        );
        let save = &settings.get().buddy;
        let mut words = format!(
            "{} · {} · day {}",
            save.name,
            self.doing().to_lowercase(),
            save.days.max(1)
        );
        if let Some((points, at)) = self.gained.filter(|(_, at)| at.elapsed() < GAIN_SHOWS) {
            ui.ctx()
                .request_repaint_after(GAIN_SHOWS.saturating_sub(at.elapsed()));
            words = format!("{} grew +{points}", save.name);
            painter.text(
                rect.right_top(),
                Align2::RIGHT_TOP,
                format!("+{points}"),
                kit::mono_bold(14.0),
                kit::pal::mint(),
            );
        }
        kit::beside(response, &words)
            .clicked()
            .then_some(Nav::Go(Page::Buddy))
    }

    /// Clicking the buddy on Home: its name, hats, its page, and the games.
    fn menu(
        &mut self,
        response: &Response,
        settings: &mut SettingsStore,
        igloo: &IglooSave,
        owner: &str,
    ) -> Option<Nav> {
        let mut nav = None;
        let shown = egui::Popup::from_toggle_button_response(response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(300.0)
            .show(|ui| {
                ui.set_width(300.0);
                // In a short window the menu scrolls, clear of the window buttons.
                let room = ui.ctx().content_rect().height() - 72.0;
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| {
                        ui.add_space(space::S);
                        let dressed = of(settings.get());
                        let save = settings.get().buddy.clone();
                        let b = dressed.buddy;
                        // "Penguin · nosy · grown", not "grown penguin" after "Penguin".
                        let age = match dressed.stage {
                            _ if dressed.night => "starborn",
                            s if s < Stage::Grown => dressed.stage_name(s),
                            s => s.label(),
                        };
                        ui.label(
                            RichText::new(&save.name)
                                .font(text_strong(17.0))
                                .color(kit::pal::warm_white()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · {}",
                                dressed.animal(),
                                b.temper.label().to_lowercase(),
                                age.to_lowercase()
                            ))
                            .color(kit::pal::muted()),
                        );
                        ui.add_space(space::S);
                        ui.horizontal(|ui| {
                            if kit::small_button(ui, &format!("Pet {}", save.name), true) {
                                self.pet(settings, owner);
                            }
                            let quiet = save.memories.quiet;
                            if kit::small_button(
                                ui,
                                if quiet { "You can talk" } else { "Shh" },
                                true,
                            ) {
                                self.hush(!quiet, settings, owner);
                            }
                        });
                        ui.add_space(space::S);

                        kit::mono_label(ui, "Name", 11.0, kit::accent(), 0.2);
                        // Low, so the hats stay in sight.
                        self.name_picker(ui, settings, 3);
                        ui.add_space(space::S);

                        kit::mono_label(ui, "Hats", 11.0, kit::accent(), 0.2);
                        for hat in Hat::ALL {
                            if hat_row(
                                ui,
                                hat,
                                save.hats.contains(&hat),
                                dressed.hat == Some(hat),
                                dressed.stage,
                            ) {
                                games::swap_hat(settings, hat);
                            }
                        }
                        ui.add_space(space::M);
                        games::shells(ui, igloo);
                        ui.add_space(space::XS);
                        ui.horizontal_wrapped(|ui| {
                            let about = format!("All about {}", save.name);
                            let opened = Opened::of(&save);
                            let pages = games::PLACES
                                .iter()
                                .filter(|(page, ..)| opened.has(*page))
                                .map(|(page, name, _)| (*page, *name))
                                .chain([(Page::Buddy, about.as_str())]);
                            for (page, name) in pages {
                                if kit::small_button(ui, name, true) {
                                    nav = Some(Nav::Go(page));
                                    ui.close();
                                }
                            }
                        });
                        // Nothing to tell when the questions were skipped.
                        if save.met.as_ref().is_some_and(|m| m.answers.is_some()) {
                            ui.add_space(space::XS);
                            if kit::small_button(ui, "How we met", true) {
                                self.how_we_met = true;
                                ui.close();
                            }
                        }
                        ui.add_space(space::S);
                    });
            });
        if shown.is_none() && !egui::Popup::is_any_open(&response.ctx) {
            self.rename = None;
        }
        nav
    }

    fn pet(&mut self, settings: &mut SettingsStore, owner: &str) {
        self.petted = Some(Instant::now());
        self.voice.answered();
        settings.note(year::Event::Pet);
        settings.update(|s| s.buddy.memories.pets = s.buddy.memories.pets.saturating_add(1));
        self.talk(settings, owner, |scene, m, dice| {
            talk::pick(For::Pet, scene, m, None, dice)
        });
    }

    /// Be quiet (it still says when there is something to act on), or talk again.
    fn hush(&mut self, quiet: bool, settings: &mut SettingsStore, owner: &str) {
        settings.update(|s| s.buddy.memories.quiet = quiet);
        let what_for = if quiet { For::Shh } else { For::TalkAgain };
        self.talk(settings, owner, |scene, m, dice| {
            talk::pick(what_for, scene, m, None, dice)
        });
    }

    /// The tray icon's words for how things are.
    pub fn tray_line(&self, name: &str) -> String {
        match self.mood {
            Mood::Update(n) => format!("{name}: {} waiting", kit::plural(n, "update")),
            Mood::Installing(_) => format!("{name} is keeping an eye on the work"),
            Mood::FriendIn => format!(
                "{name} is waving: {} is online",
                self.visitor.as_ref().map_or("a friend", lineup::owner)
            ),
            Mood::ServerAsleep => format!(
                "{name} is {}: the server is off",
                if self.jams() { "dancing" } else { "on watch" }
            ),
            Mood::Broke => format!("{name} is worried: something broke"),
            Mood::UpToDate => match self.up {
                Some(Up::Missing) => format!("{name} has a few questions for you"),
                _ if self.jams() => format!("{name} is dancing: all up to date"),
                _ if self.happy => format!("{name} is happy: all up to date"),
                Some(Up::Late) => format!("{name} is up late with you: all up to date"),
                None if self.asleep() => format!("{name} is asleep: all up to date"),
                None => format!("{name} is pottering about: all up to date"),
            },
        }
    }

    /// `do story <n>` and the page's tests: its first `n` chapters are heard.
    #[cfg(any(test, feature = "ui-testing"))]
    pub(in crate::shell) fn test_tell(&mut self, settings: &mut SettingsStore, n: usize) {
        let species = of(settings.get()).buddy.species;
        settings.update(|s| {
            s.buddy.memories.story = crate::services::memories::StoryAt {
                species: format!("{species:?}"),
                heard: n,
                ..crate::services::memories::StoryAt::default()
            }
        });
    }

    /// Debug builds: `BANADA_BUDDY_PREVIEW="update elder fox toque"` shows a
    /// mood, stage, species, hat or aura shape without waiting for it;
    /// `talk` its hello; `jam` its dance; `door`, `cracked` or `out` a step of the first
    /// meeting; `q1`, `q2`, `q3`, `q3-day`, `q4`, `q4-hand` or `q4-late` a
    /// question before it (after `missing`: one for a buddy without its
    /// aura); `names` the wheel on its page. `answered` answers the
    /// questions, `found` and `howwemet` show what came of them. `asleep` is
    /// it asleep; `potter` awake, and `potter-1` to `potter-9` one habit, held
    /// mid-movement (`potter-8@1.5`: half its length after it); `moments` all
    /// four, told. It changes the settings of the copy it runs in.
    #[cfg(debug_assertions)]
    pub fn preview_from_env(&mut self, settings: &mut SettingsStore) {
        let Ok(words) = std::env::var("BANADA_BUDDY_PREVIEW") else {
            return;
        };
        let mut buddy = Buddy {
            aura: None,
            ..of(settings.get()).buddy
        };
        let mut save = settings.get().buddy.clone();
        save.name = "Biscuit".into();
        let id = settings.get().install_id.clone();
        save.met = Some(met(&id, quiz::Done::Skipped, true, &[]));
        for word in words.split_whitespace() {
            match word {
                "menu" => self.preview_menu = true,
                "talk" => self.preview_talk = true,
                "jam" => {
                    (self.preview_jam, self.preview_talk) = (true, true);
                    self.preview = self.preview.or(Some(Mood::UpToDate));
                }
                "names" => self.rename = Some(names::wheel(&save.name)),
                "asleep" => {
                    (self.preview, self.preview_asleep) = (Some(Mood::UpToDate), Some(true));
                    save.memories.quiet = true;
                }
                "potter" => {
                    (self.preview, self.preview_asleep) = (Some(Mood::UpToDate), Some(false))
                }
                "moments" => {
                    (save.days, save.extra) = (150, 500);
                    let today = crate::services::local_date();
                    for moment in Moment::ALL {
                        save.memories.happened(&today, "moment", moment.word());
                    }
                    save.moments_told = Moment::ALL.map(|m| m.word().to_owned()).to_vec();
                    save.moment_days = vec![0; Moment::ALL.len()];
                }
                _ if word.starts_with("potter-") => {
                    let (habit, at) = word["potter-".len()..]
                        .split_once('@')
                        .unwrap_or((&word["potter-".len()..], ""));
                    if let Ok(habit) = habit.parse::<u8>() {
                        // Where each shows best.
                        let shows = [0.45, 0.3, 0.25, 0.3, 0.55, 0.55, 0.6, 0.55, 0.55];
                        let at = at
                            .parse()
                            .ok()
                            .or_else(|| shows.get(usize::from(habit).wrapping_sub(1)).copied());
                        if let Some(at) = at {
                            (self.preview, self.preview_asleep, self.preview_habit) =
                                (Some(Mood::UpToDate), Some(false), Some((habit, at)));
                            // Nothing it says gets in the way.
                            save.memories.quiet = true;
                        }
                    }
                }
                "update" => self.preview = Some(Mood::Update(2)),
                "installing" => self.preview = Some(Mood::Installing(Some(0.43))),
                "friend" => self.preview = Some(Mood::FriendIn),
                "server" => self.preview = Some(Mood::ServerAsleep),
                "broke" => self.preview = Some(Mood::Broke),
                "door" | "cracked" | "out" => {
                    save.name.clear();
                    self.hatch.skip_to(word);
                }
                "answered" | "found" | "howwemet" => {
                    // The board's answers.
                    let answers = banada_core::quiz::Answers {
                        pull: 2,
                        banana: 2,
                        hour: 5,
                        grab: banada_core::quiz::Grab::Hand,
                        grab_ms: 1800,
                    };
                    save.met = Some(met(&id, quiz::Done::Answered(answers), true, &[]));
                    self.found = word == "found";
                    self.how_we_met = word == "howwemet";
                }
                "missing" => save.met = None,
                // The reroll's two buddies, side by side.
                "offer" => {
                    save.reroll = Some(Reroll {
                        offer: Species::Seal,
                        done: false,
                    })
                }
                // A few weeks in, for its page.
                "lived" => {
                    (
                        save.days,
                        save.extra,
                        save.brought,
                        save.played,
                        save.fish,
                        save.slides,
                    ) = (14, 58, 7, 640, 83, 21);
                    (save.best, save.today_extra) = (1412, 6);
                    save.today = vec!["brought:pack".into(), "tool:check-pc".into()];
                    save.tools = vec!["check-pc".into(), "send".into()];
                    save.hats = vec![Hat::Toque, Hat::Goggles];
                    save.last_day = crate::services::local_date();
                }
                _ => {
                    if let Some(stage) = Stage::ALL
                        .into_iter()
                        .find(|s| s.label().eq_ignore_ascii_case(word))
                    {
                        save.days = stage.from_day() + 12;
                    } else if let Some(hat) = Hat::ALL
                        .into_iter()
                        .find(|h| h.label().eq_ignore_ascii_case(word))
                    {
                        save.hats = vec![hat];
                        save.wearing = Some(hat);
                    } else if let Some(quiz) = quiz::Quiz::preview(word) {
                        self.quiz = Some(quiz);
                        if save.met.take().is_some() {
                            save.name.clear();
                        }
                    } else if let Some(shape) = banada_core::aura::Shape::ALL
                        .iter()
                        .find(|s| s.word() == word)
                    {
                        buddy.aura = Some(
                            Aura {
                                shape: *shape,
                                ..Aura::of(&id)
                            }
                            .tidy(),
                        );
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

/// What a UI-testing build's commands (`shell::test_control`) and a pretend
/// friend change. Each goes the way the app itself would.
impl BuddyUi {
    #[cfg(feature = "ui-testing")]
    pub fn test_thaw(&mut self) {
        self.hatch.thaw = true;
    }

    /// Have this buddy, through the owner's testing editor's change
    /// (`BuddySave::edit`), and leave the first meeting behind.
    pub fn test_make(
        &mut self,
        settings: &mut SettingsStore,
        species: Species,
        stage: Stage,
        hat: Option<Hat>,
    ) {
        let id = settings.get().install_id.clone();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let buddy = Buddy {
            species,
            ..of(settings.get()).buddy
        };
        let buddy = Buddy {
            aura: buddy.aura.or_else(|| Some(Aura::of(&id))),
            ..buddy
        };
        let edit = banada_core::buddy::Edit {
            name: settings
                .get()
                .buddy
                .name
                .is_empty()
                .then(|| "Biscuit".to_owned()),
            buddy: Some(buddy),
            set_stage: true,
            stage: Some(stage),
            hats: hat.map(|h| vec![h.word().to_owned()]),
            wearing: hat.map(|h| h.word().to_owned()),
            purse: None,
            night: None,
            worn: None,
        };
        settings.update(|s| {
            s.buddy.edit(&edit, now);
            s.buddy
                .met
                .get_or_insert_with(|| met(&id, quiz::Done::Skipped, true, &[]));
        });
        (self.quiz, self.found) = (None, false);
    }

    #[cfg(feature = "ui-testing")]
    /// Days of Banada's own count, each counted the way a new day is. The
    /// buddy moved in long enough ago for them to fit.
    pub fn test_skip_days(settings: &mut SettingsStore, notes: &mut Notifications, days: u32) {
        settings.update(|s| s.buddy.since = "2000-01-01".into());
        let today = crate::services::local_date();
        for _ in 0..days {
            settings.update(|s| s.buddy.last_day.clear());
            growth::another_day(settings, notes, &today);
        }
    }
}

/// A buddy that hatched before the questions, in the aura they gave it.
/// True once the player has seen it.
fn found(ui: &mut egui::Ui, settings: &Settings, moves: bool) -> bool {
    let Some(answers) = settings.buddy.met.as_ref().and_then(|m| m.answers) else {
        return true;
    };
    let dressed = of(settings);
    let scene = met::Scene {
        eyebrow: "What was missing",
        title: "It has an aura now",
        dressed: &dressed,
        answers: &answers,
        words: "\"That's it! That's what I was missing.\"",
        grown: 1.0,
        time: alive(ui, &dressed, moves),
        foot: 72.0,
    };
    met::screen(ui, &scene, |ui| {
        ui.horizontal(|ui| {
            kit::mono_label(
                ui,
                "One of a kind, like everyone's.",
                11.0,
                kit::pal::muted(),
                0.2,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                kit::primary_button(ui, "Back to Banada →", true)
            })
            .inner
        })
        .inner
    })
}

/// The igloo on Home, in the 420 x 210 the board gives it from `at`. Returns
/// its height. Both are in the scene's own units, drawn `k` times as large.
fn paint_igloo(painter: &egui::Painter, at: Pos2, awake: bool, k: f32) -> f32 {
    let height = 420.0 * 190.0 / 404.0;
    art::paint_igloo(
        painter,
        Rect::from_min_size(
            at + vec2(0.0, (210.0 - height) / 2.0) * k,
            vec2(420.0, height) * k,
        ),
        awake,
    );
    height
}

impl Act {
    /// The short walk the other way, towards the rink, without the waddle.
    /// `t`: how far through it.
    fn glide(mut self, t: f32) -> Act {
        if t < 1.0 {
            // It faces where it goes: there first, then back.
            (self.x, self.angle, self.turned) = (-self.x, 0.0, t > 0.5);
        }
        self
    }
}

/// How large Home's scene is drawn in a window this high: full size from the
/// usual 800 up, down to 0.6 at the smallest, so what follows it is in sight.
pub fn scene_scale(window_height: f32) -> f32 {
    ((window_height - 440.0) / 360.0).clamp(0.6, 1.0)
}

/// The top of Home while nobody stands at the door.
pub fn empty_scene(ui: &mut egui::Ui, k: f32) {
    if k >= 1.0 {
        ui.add_space(space::M);
    }
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 250.0 * k), Sense::hover());
    let at = pos2(row.center().x - 210.0 * k, row.top() + 40.0 * k);
    let height = paint_igloo(ui.painter(), at, false, k);
    art::paint_snooze(
        ui.painter(),
        Rect::from_min_size(
            at + vec2(0.0, (210.0 - height) / 2.0) * k,
            vec2(420.0, height) * k,
        ),
    );
}

/// One moment of the buddy's little act on Home.
struct Act {
    x: f32,
    lift: f32,
    angle: f32,
    scale: Vec2,
    /// Looking away from the igloo.
    away: bool,
    /// Turned around by a trick.
    turned: bool,
    /// The move it makes, and how far into it. `None`: it just stands.
    play: Option<(Play, f64)>,
    /// What a habit brought out.
    extra: Option<potter::Extra>,
    /// Seconds until it moves again.
    next: f64,
}

impl Default for Act {
    fn default() -> Self {
        Act {
            x: 0.0,
            lift: 0.0,
            angle: 0.0,
            scale: Vec2::splat(1.0),
            away: false,
            turned: false,
            play: None,
            extra: None,
            next: 60.0,
        }
    }
}

/// The buddy of whoever just came in.
fn arrived(visitor: Option<&Friend>) -> Dressed {
    // Before anyone came in (the moods list): the board's fox.
    let fox = || {
        Dressed::plain(Buddy {
            species: Species::Fox,
            glow: Glow::Violet,
            accent: Glow::Amber,
            temper: Temper::Nosy,
            aura: None,
        })
    };
    visitor.map_or_else(fox, |f| Dressed {
        crown: f.crown || f.night_crown,
        star: f.night_crown,
        ..Dressed::from_card(&f.card)
    })
}

/// Where the drawing's bottom middle goes so the buddy stands on `ground`:
/// its feet are a little above its drawing's edge.
pub fn standing(_: &Dressed, ground: Pos2, size: f32) -> Pos2 {
    ground + vec2(0.0, art::feet(size))
}

/// What it holds or shows beside itself, placed as on the moods board
/// (there around a buddy of 100). `ground`: where it stands; `prop`: 1 for
/// the board's sizes, less where the buddy is small.
fn paint_prop(
    painter: &egui::Painter,
    mood: Mood,
    visitor: Option<&Friend>,
    ground: Pos2,
    size: f32,
    prop: f32,
    asleep: bool,
) {
    let k = size / 100.0;
    let (x, ground) = (ground.x, ground.y);
    match mood {
        Mood::UpToDate if asleep => {
            let job = kit::spaced_job(
                "Z Z Z",
                kit::mono((16.0 * prop).max(8.0)),
                kit::pal::muted(),
                0.3,
            );
            let galley = painter.layout_job(job);
            painter.galley(
                pos2(x + 2.0 * k, ground - 88.0 * k - galley.size().y),
                galley,
                kit::pal::muted(),
            );
        }
        Mood::Update(_) => {
            art::paint_parcel(
                painter,
                Rect::from_min_size(
                    pos2(x + 33.0 * k, ground - 32.0 * prop),
                    Vec2::splat(40.0 * prop),
                ),
            );
        }
        Mood::FriendIn => {
            let pal = arrived(visitor);
            let foot = standing(&pal, pos2(x + 48.0 * k, ground), 64.0 * k);
            art::paint_buddy(painter, &pal, foot, 64.0 * k, Pose::default());
        }
        Mood::ServerAsleep => {
            art::paint_lantern(
                painter,
                Rect::from_min_size(
                    pos2(x + 33.0 * k, ground - 39.0 * prop),
                    vec2(34.0, 48.0) * prop,
                ),
            );
        }
        Mood::Broke => {
            let galley = painter.layout_no_wrap(
                "!".to_owned(),
                kit::mono((11.0 * prop).max(9.0)),
                kit::pal::amber(),
            );
            let rect = Rect::from_min_size(
                pos2(x + 40.0 * k, ground - 87.0 * k),
                vec2(26.0, 22.0) * prop.max(0.55),
            );
            kit::paint::neon_rect(painter, rect, 1.0, kit::pal::amber(), 0.35);
            painter.galley(
                rect.center() - galley.size() / 2.0,
                galley,
                kit::pal::amber(),
            );
        }
        Mood::UpToDate | Mood::Installing(_) => {}
    }
}

/// "Send to Thomas", or without a name to put there.
fn send_to(owner: &str) -> String {
    if owner == "the owner" {
        "Send a report".to_owned()
    } else {
        format!("Send to {owner}")
    }
}

/// The mint box with its pointer: the one place Banada says "I". Its
/// bottom edge stays put and it grows upwards from there. True when its
/// link (or, with `whole`, the box itself) was clicked.
pub fn speech_tag(
    ui: &mut egui::Ui,
    area: Rect,
    tip: Pos2,
    words: &str,
    link: Option<&str>,
    whole: bool,
) -> bool {
    let inner = area.width() - 24.0;
    let painter = ui.painter().clone();
    let galley = painter.layout(words.to_owned(), text(14.0), kit::pal::text(), inner);
    let link_h = if link.is_some() { 24.0 } else { 0.0 };
    let height = galley.size().y + link_h + 20.0;
    let rect = Rect::from_min_max(
        pos2(area.left(), area.bottom() - height),
        area.right_bottom(),
    );
    let mut clicked = false;
    let mut line = kit::pal::mint();
    if whole {
        let response = ui
            .interact(rect, ui.scope_id().with("buddy-says"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Yes please");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
        if response.hovered() {
            line = kit::accent();
        }
        clicked = response.clicked();
    }
    painter.rect_filled(rect, kit::radius::BUTTON, kit::look().ground);
    kit::paint::neon_rect(&painter, rect, 1.0, line, 0.5);
    let top = pos2(tip.x, rect.bottom());
    painter.add(egui::Shape::line(
        vec![top - vec2(8.0, 0.0), tip, top + vec2(8.0, 0.0)],
        Stroke::new(1.0, line),
    ));
    let at = rect.min + vec2(12.0, 10.0);
    let words_h = galley.size().y;
    painter.galley(at, galley, kit::pal::text());
    if let Some(link) = link {
        let row = Rect::from_min_size(at + vec2(0.0, words_h + 4.0), vec2(inner, 20.0));
        let mut row_ui = ui.new_child(egui::UiBuilder::new().max_rect(row));
        clicked |= kit::link(&mut row_ui, link, kit::accent(), true);
    }
    clicked
}

/// Where a hat's row says how it is earned.
const NOTE_AT: f32 = 136.0;

/// A hat in the menu: worn, earned or how to earn it. True when clicked.
fn hat_row(ui: &mut egui::Ui, hat: Hat, earned: bool, worn: bool, stage: Stage) -> bool {
    let wearable = earned && stage > Stage::Hatchling;
    let sense = if wearable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), sense);
    let painter = ui.painter();
    if wearable && response.hovered() {
        painter.rect_filled(
            rect,
            kit::radius::BUTTON,
            kit::accent().gamma_multiply(0.05),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, kit::look().line_soft),
    );
    let icon = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(28.0));
    art::paint_hat(painter, icon, hat, earned);
    let (name, note): (Color32, String) = match (earned, wearable, worn) {
        (_, _, true) => (kit::pal::warm_white(), "Wearing it".into()),
        (true, true, _) => (kit::pal::warm_white(), "Put it on".into()),
        (true, false, _) => (
            kit::pal::warm_white(),
            "Earned · fits once it's grown".into(),
        ),
        (false, ..) => (kit::pal::muted(), hat.how().into()),
    };
    painter.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        hat.label(),
        text_strong(14.0),
        name,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            wearable,
            worn,
            format!("{}: {note}", hat.label()),
        )
    });
    let color = if worn {
        kit::pal::mint()
    } else {
        kit::pal::muted()
    };
    // Past the longest name, on a second line where the row is narrow.
    let room = rect.width() - NOTE_AT;
    let note = painter.layout(note.clone(), text(13.0), color, room);
    painter.galley(
        pos2(rect.left() + NOTE_AT, rect.center().y - note.size().y / 2.0),
        note,
        color,
    );
    response.on_hover_text(hat.how()).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::quiz::{Answers, Grab};

    fn store() -> SettingsStore {
        let (mut store, _) = SettingsStore::open(None);
        store.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
        });
        store
    }

    #[test]
    fn a_wipe_takes_the_buddy_once_and_the_next_roll_is_new() {
        let mut s = Settings {
            install_id: "0123456789abcdef0123456789abcdef".into(),
            ..Settings::default()
        };
        s.buddy = BuddySave {
            name: "Pixel".into(),
            days: 40,
            best: 900,
            hats: vec![Hat::Toque],
            wear: Some(Item::BowTie),
            ..BuddySave::default()
        };
        s.buddy.memories.quiet = true;
        let before = seed(&s);
        let first = Wipe {
            number: 1,
            at: 500,
            everything: 0,
        };
        assert_eq!(wipe(&mut s, &first), Some(true));
        assert_eq!(
            (
                s.buddy.name.as_str(),
                s.buddy.days,
                s.buddy.best,
                s.buddy.wear
            ),
            ("", 0, 900, Some(Item::BowTie))
        );
        assert!(s.buddy.hats.is_empty() && s.buddy.memories.quiet);
        assert_ne!(seed(&s), before);
        s.buddy.name = "Bolt".into();
        s.buddy.hatched_at = 600;
        assert_eq!(wipe(&mut s, &first), None, "only once");
        // It hatched after the second one, while the site was off.
        assert_eq!(
            wipe(
                &mut s,
                &Wipe {
                    number: 2,
                    at: 550,
                    everything: 0
                }
            ),
            Some(false)
        );
        // Slept through a full wipe and a plain one: still a full one.
        assert_eq!(
            wipe(
                &mut s,
                &Wipe {
                    number: 4,
                    at: 700,
                    everything: 3
                }
            ),
            Some(true)
        );
        assert_eq!((s.buddy.best, s.buddy.wear, s.buddy_wipe), (0, None, 4));
    }

    #[test]
    fn what_matters_most_shows() {
        let facts = |updates, working, server_asleep| Facts {
            updates,
            working,
            server_asleep,
            friend_in: false,
        };
        assert_eq!(
            mood(
                false,
                &Facts {
                    friend_in: true,
                    ..facts(0, None, true)
                }
            ),
            Mood::FriendIn
        );
        assert_eq!(
            mood(
                false,
                &Facts {
                    friend_in: true,
                    ..facts(1, None, true)
                }
            ),
            Mood::Update(1)
        );
        assert_eq!(mood(false, &facts(0, None, false)), Mood::UpToDate);
        assert_eq!(mood(false, &facts(0, None, true)), Mood::ServerAsleep);
        assert_eq!(mood(false, &facts(2, None, true)), Mood::Update(2));
        assert_eq!(mood(true, &facts(2, None, true)), Mood::Broke);
        assert_eq!(
            mood(true, &facts(2, Some(Some(0.5)), true)),
            Mood::Installing(Some(0.5))
        );
    }

    #[test]
    fn the_scene_plays_once_and_only_while_looked_at() {
        let mut settings = store();
        let mut ui = BuddyUi::default();
        assert_eq!(ui.reveal_at(&mut settings, true, true), None);
        settings.update(|s| s.buddy.night = Some(5));
        // Not looked at: it waits.
        assert_eq!(ui.reveal_at(&mut settings, false, true), None);
        assert!(!settings.get().buddy.night_played && !ui.voice.speaking());
        let t = ui.reveal_at(&mut settings, true, true).unwrap();
        assert!(t < 0.1 && !settings.get().buddy.night_played);
        let began = Instant::now().checked_sub(REVEAL).unwrap();
        ui.reveal = Some((began, Instant::now()));
        assert_eq!(ui.reveal_at(&mut settings, true, true), None);
        assert!(settings.get().buddy.night_played && ui.voice.speaking());
        assert_eq!(ui.reveal_at(&mut settings, true, true), None, "once");
        // Without animations: only the line.
        let mut ui = BuddyUi::default();
        settings.update(|s| s.buddy.night_played = false);
        assert_eq!(ui.reveal_at(&mut settings, true, false), None);
        assert!(settings.get().buddy.night_played && ui.voice.speaking());
    }

    #[test]
    fn a_hatchling_is_too_small_for_hats() {
        let mut settings = store();
        settings.update(|s| {
            s.buddy.hats = vec![Hat::Lantern];
            s.buddy.wearing = Some(Hat::Lantern);
        });
        assert_eq!(of(settings.get()).hat, None);
        settings.update(|s| (s.buddy.days, s.buddy.extra) = (12, 80));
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
    fn an_account_brings_its_own_buddy_and_signing_out_hides_it() {
        let mut settings = store();
        assert_eq!(
            post(settings.get(), None).keep,
            None,
            "only an account's is kept on the site"
        );
        assert_eq!(key(settings.get()), pick_key(&settings.get().install_id));
        let me = crate::services::account::somebody("sam");
        settings.update(|s| s.account = Some(me.clone()));
        assert_eq!(of(settings.get()).buddy, me.buddy);
        assert_eq!(
            (key(settings.get()), picked_under(settings.get())),
            (me.key.clone(), me.pick_key.clone())
        );
        assert_eq!(post(settings.get(), None).keep.unwrap().name, "Biscuit");
        settings.update(|s| s.skip_usage_id = true);
        assert_eq!(
            post(settings.get(), Some(Doing::Playing)),
            CardPost::default(),
            "usage off: nothing goes out"
        );
        settings.update(|s| {
            (
                s.account,
                s.sign_in_needed,
                s.sign_in_ready,
                s.skip_usage_id,
            ) = (None, true, true, false)
        });
        assert!(!has_buddy(settings.get()));
        assert_eq!(card(settings.get()), None);
    }

    #[test]
    fn the_owners_pick_wins() {
        let mut settings = store();
        let own = of(settings.get()).buddy;
        let done = quiz::Done::Answered(Answers {
            pull: 2,
            banana: 2,
            hour: 5,
            grab: Grab::Hand,
            grab_ms: 1800,
        });
        settings.update(|s| s.buddy.met = Some(met(&s.install_id, done, false, &[])));
        let mine = settings.get().buddy.met.clone().unwrap();
        // A pick without an aura leaves the player's own.
        let species = *Species::ALL.iter().find(|s| **s != own.species).unwrap();
        settings.update(|s| s.buddy.pick = Some(Buddy { species, ..own }));
        assert_eq!(
            of(settings.get()).buddy,
            Buddy {
                species,
                aura: Some(mine.aura),
                ..own
            }
        );
        let pick = Buddy {
            species,
            aura: Some(Aura::of("somebody else")),
            ..own
        };
        settings.update(|s| s.buddy.pick = Some(pick));
        assert_eq!(of(settings.get()).buddy, pick);
        // And back.
        settings.update(|s| s.buddy.pick = None);
        assert_eq!(
            of(settings.get()).buddy,
            Buddy {
                aura: Some(mine.aura),
                ..mine.own.unwrap()
            }
        );
    }

    fn still() -> BuddyUi {
        BuddyUi {
            motion: (false, Some(Instant::now())),
            ..Default::default()
        }
    }

    /// Clicks `at` in the window that `first_meeting` draws in.
    fn click(pal: &mut BuddyUi, settings: &mut SettingsStore, ctx: &egui::Context, at: Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![],
        ] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 764.0))),
                events,
                ..Default::default()
            };
            let mut drawn = ctx.run_ui(input, |ui| {
                if pal.has_the_window(settings) {
                    pal.first_meeting(ui, settings, &[]);
                }
            });
            drawn.textures_delta.clear();
        }
    }

    /// Where the quiz draws "Next" and "Skip, surprise me".
    const NEXT: Pos2 = pos2(982.0, 706.0);
    const SKIP: Pos2 = pos2(290.0, 706.0);

    #[test]
    fn a_buddy_from_before_the_questions_only_gets_its_aura() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for skip in [false, true] {
            let mut settings = store();
            settings.update(|s| (s.buddy.days, s.buddy.hats) = (40, vec![Hat::Toque]));
            let before = settings.get().clone();
            let mut pal = still();
            assert!(needs_aura(&before) && !pal.has_the_window(&settings));
            assert_eq!(of(&before).buddy, Buddy::of(&before.install_id));
            // "Help it look".
            pal.quiz = Some(Default::default());
            if skip {
                click(&mut pal, &mut settings, &ctx, SKIP);
            } else {
                for _ in 0..3 {
                    click(&mut pal, &mut settings, &ctx, NEXT);
                }
                // The first card, then "There it is" and "Back to Banada".
                click(&mut pal, &mut settings, &ctx, pos2(330.0, 400.0));
                click(&mut pal, &mut settings, &ctx, NEXT);
                assert!(pal.found);
                click(&mut pal, &mut settings, &ctx, pos2(960.0, 700.0));
            }
            assert!(!pal.has_the_window(&settings) && !needs_aura(settings.get()));
            let save = &settings.get().buddy;
            let met = save.met.clone().unwrap();
            assert_eq!((met.answers.is_none(), met.own), (skip, None));
            // Nothing else changed.
            assert_eq!(
                of(settings.get()).buddy,
                Buddy {
                    aura: Some(met.aura),
                    ..of(&before).buddy
                }
            );
            assert_eq!(
                crate::services::settings::BuddySave {
                    met: None,
                    ..save.clone()
                },
                before.buddy
            );
            if skip {
                assert_eq!(met.aura, Aura::of(&before.install_id));
            }
        }
    }

    #[test]
    fn whoever_skips_gets_a_buddy_that_is_kept() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = store();
        let id = settings.get().install_id.clone();
        settings.update(|s| {
            s.buddy.name.clear();
            s.account = Some(crate::services::account::somebody(&id));
        });
        let mut pal = still();
        assert!(pal.has_the_window(&settings) && !needs_aura(settings.get()));
        click(&mut pal, &mut settings, &ctx, SKIP);
        let hatched = Buddy::of_among(&id, &[]);
        assert_eq!(
            settings.get().buddy.met.as_ref().and_then(|m| m.own),
            Some(hatched)
        );
        assert_eq!(
            of(settings.get()).buddy,
            Buddy {
                aura: Some(Aura::of(&id)),
                ..hatched
            }
        );
        // On to the ice, also after a restart.
        assert!(pal.quiz.is_none() && pal.has_the_window(&settings));
        let mut again = still();
        click(&mut again, &mut settings, &ctx, Pos2::ZERO);
        assert!(again.quiz.is_none());
    }

    #[test]
    fn the_buddy_that_hatched_goes_with_the_account_but_the_answers_dont() {
        use crate::services::account::{know, somebody};
        let done = || {
            quiz::Done::Answered(Answers {
                pull: 2,
                banana: 2,
                hour: 5,
                grab: Grab::Hand,
                grab_ms: 777,
            })
        };
        let mut desk = store();
        desk.update(|s| {
            s.account = Some(somebody("sam"));
            s.buddy.met = Some(met(&seed(s), done(), false, &[]));
        });
        let sent = post(desk.get(), None).keep.unwrap();
        assert!(!serde_json::to_string(&sent).unwrap().contains("777"));
        assert_eq!(talk::Scene::of(desk.get(), "", Vec::new()).traits.len(), 4);
        // The laptop has the same one, and isn't asked again.
        let mut laptop = store();
        laptop.update(|s| {
            (s.install_id, s.buddy.name) =
                ("fedcba9876543210fedcba9876543210".into(), String::new())
        });
        let me = || banada_core::account::Me {
            keep: Some(sent.clone()),
            ..somebody("sam")
        };
        laptop.update(|s| know(s, me()));
        assert_eq!(of(laptop.get()).buddy, of(desk.get()).buddy);
        assert!(!needs_aura(laptop.get()) && !still().has_the_window(&laptop));
        assert!(laptop.get().buddy.met.as_ref().unwrap().answers.is_none());
        assert!(talk::Scene::of(laptop.get(), "", Vec::new())
            .traits
            .is_empty());
        // The desk keeps its answers when it hears its own again.
        let before = desk.get().buddy.met.clone();
        desk.update(|s| know(s, me()));
        assert_eq!(desk.get().buddy.met, before);
        // Two players on one PC with the same answers still differ.
        assert_eq!(seed(store().get()), store().get().install_id);
        assert_ne!(seed(desk.get()), desk.get().install_id);
    }

    #[test]
    fn another_pc_may_answer_first() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut settings = store();
        let mut pal = still();
        pal.quiz = Some(Default::default());
        settings.update(|s| s.buddy.met = Some(met("elsewhere", quiz::Done::Skipped, true, &[])));
        click(&mut pal, &mut settings, &ctx, SKIP);
        assert!(!pal.has_the_window(&settings));
        assert_eq!(
            settings.get().buddy.met.as_ref().unwrap().aura,
            Aura::of("elsewhere")
        );
    }

    #[test]
    fn a_card_tells_nothing_about_the_questions() {
        let mut settings = store();
        let done = quiz::Done::Answered(Answers {
            pull: -3,
            banana: 11,
            hour: 0,
            grab: Grab::Rod,
            grab_ms: 777,
        });
        settings.update(|s| s.buddy.met = Some(met(&s.install_id, done, false, &[])));
        let sent = serde_json::to_value(card(settings.get()).unwrap()).unwrap();
        let mut fields: Vec<_> = sent
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        fields.sort_unstable();
        assert_eq!(
            fields,
            ["accent", "aura", "best", "days", "extra", "glow", "name", "species", "temper"]
        );
        assert!(!sent.to_string().contains("777"));
    }

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn it_is_awake_by_day_and_asleep_at_night() {
        let mut pal = still();
        assert!(!pal.asleep());
        assert_eq!(
            (pal.doing(), pal.tray_line("Biscuit")),
            (
                "Pottering",
                "Biscuit is pottering about: all up to date".to_owned()
            )
        );
        for (hour, asleep) in [(21, false), (22, true), (3, true), (4, false)] {
            pal.hour = hour;
            assert_eq!(pal.asleep(), asleep, "at {hour}");
        }
        pal.hour = 23;
        assert_eq!(
            (pal.doing(), pal.tray_line("Biscuit")),
            ("Asleep", "Biscuit is asleep: all up to date".to_owned())
        );
        // Night owls keep it up.
        pal.up = Some(Up::Late);
        assert!(!pal.asleep());
        assert_eq!(pal.doing(), "Up late");
    }

    #[test]
    fn it_dozes_when_nobody_has_been_here_a_while() {
        let mut pal = still();
        let start = Instant::now();
        pal.notice(start, true);
        pal.notice(start + 9 * MINUTE, false);
        assert!(!pal.asleep());
        pal.notice(start + 10 * MINUTE, false);
        assert!(pal.asleep());
        // A move of the mouse wakes it, with a stretch.
        pal.notice(start + 11 * MINUTE, true);
        assert!(!pal.asleep() && pal.woke.is_some());
        // A sleepy one dozes sooner.
        pal.temper = Temper::Sleepy;
        pal.notice(start + 14 * MINUTE, false);
        assert!(!pal.asleep());
        pal.notice(start + 15 * MINUTE, false);
        assert!(pal.asleep());
    }

    #[test]
    fn night_sleep_is_not_broken_by_the_mouse() {
        let mut pal = still();
        pal.hour = 23;
        pal.notice(Instant::now(), true);
        assert!(pal.asleep() && pal.woke.is_none());
        // Its menu does.
        pal.chatting = true;
        assert!(!pal.asleep());
    }

    #[test]
    fn it_is_awake_on_its_first_day() {
        let mut pal = still();
        let start = Instant::now();
        (pal.days, pal.hour, pal.temper) = (1, 23, Temper::Sleepy);
        pal.notice(start, true);
        pal.notice(start + 19 * MINUTE, false);
        assert!(!pal.asleep());
        assert_eq!(pal.doing(), "Exploring");
        pal.notice(start + 20 * MINUTE, false);
        assert!(pal.asleep());
    }

    #[test]
    fn the_tray_counts_as_nobody_from_when_it_went_there() {
        let mut pal = still();
        let start = Instant::now();
        pal.notice(start, true);
        pal.clock(start + 9 * MINUTE, true);
        pal.clock(start + 18 * MINUTE, true);
        assert!(!pal.asleep());
        pal.clock(start + 19 * MINUTE, true);
        assert!(pal.asleep());
    }

    #[test]
    fn it_potters_in_the_picture_and_shows_off_a_new_habit_once() {
        let mut pal = BuddyUi {
            habit_seed: 3,
            ..Default::default()
        };
        let d = of(store().get());
        let acts: Vec<Act> = (0..6000)
            .map(|i| pal.act(f64::from(i) / 30.0, &d, 100.0))
            .collect();
        assert!(acts.iter().all(|a| (-40.0..=70.0).contains(&a.x)));
        assert!(acts.iter().any(|a| a.x > 20.0) && acts.iter().any(|a| a.angle.abs() > 0.1));
        // Between habits it is still, and nothing repaints until the next.
        let still_for = acts.iter().map(|a| a.next).fold(0.0, f64::max);
        assert!(still_for > 6.0, "{still_for}");
        pal.show_off = Some((potter::of(Moment::Snowball), None));
        pal.hour = 23;
        assert!(!pal.asleep(), "it stays up for that");
        pal.show_off_at(5.0, true);
        assert!(matches!(
            pal.act(6.0, &d, 100.0).extra,
            Some(potter::Extra::Snowball { .. })
        ));
        pal.show_off_at(5.0 + potter::EVERY, true);
        assert!(pal.show_off.is_none() && pal.asleep());
    }

    #[test]
    fn a_habit_and_a_trick_dont_cut_each_other_off() {
        let pal = BuddyUi {
            jar: Trick::ALL[0].at(),
            habit_seed: 9,
            ..Default::default()
        };
        let d = of(store().get());
        let mut before = Act::default();
        for i in 0..30_000 {
            let act = pal.act(f64::from(i) / 30.0, &d, 100.0);
            assert!(
                (act.x - before.x).abs() < 6.0 && (act.lift - before.lift).abs() < 25.0,
                "a jump at {}",
                f64::from(i) / 30.0
            );
            before = act;
        }
    }

    #[test]
    fn a_moment_is_shown_right_away() {
        let (mut settings, mut notes) = (store(), Notifications::default());
        settings.update(|s| s.buddy.days = 60);
        let mut pal = still();
        pal.poll(
            &Facts {
                updates: 0,
                working: None,
                server_asleep: false,
                friend_in: false,
            },
            &[],
            &mut settings,
            &mut notes,
            true,
        );
        assert_eq!(pal.show_off, Some((potter::of(Moment::Snowball), None)));
        assert_eq!(pal.moments, [(Moment::Snowball, true)]);
    }

    #[test]
    fn trouble_comes_before_dancing() {
        let mut pal = still();
        pal.hour = 23;
        let song = || {
            Some(Playing {
                title: "Night Drive".into(),
                artist: "The Floes".into(),
                tellable: false,
            })
        };
        assert!(pal.asleep());
        pal.hear(song());
        assert!(pal.jams() && !pal.asleep());
        assert_eq!(pal.doing(), "Dancing");
        for (mood, dances) in [
            (Mood::Update(1), true),
            (Mood::Installing(None), false),
            (Mood::FriendIn, false),
            (Mood::ServerAsleep, true),
            (Mood::Broke, false),
        ] {
            pal.mood = mood;
            assert_eq!(pal.jams(), dances, "{mood:?}");
        }
    }

    #[test]
    fn a_sleeping_server_is_told_once_and_changes_little() {
        let mut pal = still();
        let (mut settings, mut notes) = (store(), Notifications::default());
        let mut look = |pal: &mut BuddyUi, server_asleep| {
            pal.poll(
                &Facts {
                    updates: 0,
                    working: None,
                    server_asleep,
                    friend_in: false,
                },
                &[],
                &mut settings,
                &mut notes,
                false,
            );
        };
        look(&mut pal, true);
        assert_eq!(pal.mood, Mood::ServerAsleep);
        assert!(pal.tells() && !pal.asleep() && talk::calm(pal.mood));
        pal.server_told = Instant::now().checked_sub(TELLS_OF_SERVER);
        look(&mut pal, true);
        assert!(!pal.tells(), "told already");
        // It woke up and went to sleep again: news.
        look(&mut pal, false);
        look(&mut pal, true);
        assert!(pal.tells());
    }

    #[test]
    fn it_says_hello_once_a_visit_and_likes_being_petted() {
        let mut settings = store();
        let mut pal = BuddyUi::default();
        let ctx = egui::Context::default();
        pal.visits(true, &mut settings);
        pal.visits(true, &mut settings);
        assert_eq!(settings.get().buddy.memories.visits, 1);
        // A moment in the tray is still the same visit.
        pal.visits(false, &mut settings);
        pal.visits(true, &mut settings);
        assert_eq!(settings.get().buddy.memories.visits, 1);

        // Not at once, and not while the player looks elsewhere.
        assert_eq!(
            pal.small_talk(&ctx, true, &mut settings, "Thomas", None),
            None
        );
        pal.voice
            .visit(Instant::now().checked_sub(Duration::from_secs(5)).unwrap());
        assert_eq!(
            pal.small_talk(&ctx, false, &mut settings, "Thomas", None),
            None
        );
        pal.hour = 23;
        assert!(pal.asleep());
        let hello = pal.small_talk(&ctx, true, &mut settings, "Thomas", None);
        assert!(hello.is_some() && !pal.asleep());
        assert_eq!(
            pal.small_talk(&ctx, true, &mut settings, "Thomas", None),
            hello,
            "it stays to be read"
        );

        pal.pet(&mut settings, "Thomas");
        assert_eq!(settings.get().buddy.memories.pets, 1);
        assert_ne!(
            pal.small_talk(&ctx, true, &mut settings, "Thomas", None),
            hello
        );

        // Quiet: not a word by itself, but it still answers a pat.
        let mut pal = BuddyUi::default();
        settings.update(|s| s.buddy.memories.quiet = true);
        pal.voice
            .visit(Instant::now().checked_sub(Duration::from_secs(5)).unwrap());
        assert_eq!(
            pal.small_talk(&ctx, true, &mut settings, "Thomas", None),
            None
        );
        pal.pet(&mut settings, "Thomas");
        assert!(pal
            .small_talk(&ctx, true, &mut settings, "Thomas", None)
            .is_some());
    }

    #[test]
    fn what_it_achieves_is_news_and_then_a_memory() {
        let mut settings = store();
        let mut notes = Notifications::default();
        growth::another_day(&mut settings, &mut notes, "2027-03-01");
        growth::achieve(&[Feat::Unpacked], &mut settings, &mut notes);
        let m = &settings.get().buddy.memories;
        assert_eq!(m.news, [("feat".to_owned(), "unpacked".to_owned())]);
        assert_eq!(m.old_moments("2027-04-01").count(), 1);
    }
}
