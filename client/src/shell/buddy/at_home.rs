//! The player's buddy on Home, beside the bear: its habits, its menu, what it
//! says, and who stands with it (whoever just came in, a visitor, Ellie Mae).
//!
//! It is drawn twice a frame: `at_home` decides what it does, `Moment::paint`
//! draws it in its turn among what stands in the village, and `after_home` puts
//! the things to click and read on top.
//!
//! Its own sums are in the units of the buddy's little stage, where it is 92
//! tall and stands at `HOME_X`; `Stand` says where that is on screen.

use crate::services::voices::{self, Line};
use banada_core::buddy::Species;
use super::*;

/// Where it stands on screen, and points to a unit of its stage.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stand {
    pub foot: Pos2,
    pub k: f32,
}

impl Stand {
    /// Where its stage's left edge is.
    fn left(self) -> f32 {
        self.foot.x - HOME_X * self.k
    }

    /// The square its drawing takes where it is `tall` points high.
    pub fn of(foot: Pos2, tall: f32) -> Stand {
        Stand { foot, k: tall / (SIZE_AT_HOME * 0.92) }
    }

    /// Its drawing's side.
    pub fn square(self) -> f32 {
        SIZE_AT_HOME * self.k
    }
}

/// What Home knows that the buddy doesn't.
pub struct AtDoor<'a> {
    pub igloo: &'a IglooSave,
    pub owner: &'a str,
    /// A friend is here.
    pub awake: bool,
    /// How a wave at a visit stands.
    pub waving: &'a dyn Fn(&str) -> Option<Sent>,
    pub crowned: &'a dyn Fn(&str) -> bool,
}

/// The buddy in this frame.
pub struct Moment {
    pub dressed: Dressed,
    stand: Stand,
    mood: Mood,
    company: Company,
    guest: Option<Staying>,
    visitor: Option<Friend>,
    act: Act,
    reveal: Option<f32>,
    time: Option<f64>,
    jams: Option<Option<f64>>,
    asleep: bool,
    /// What it says of its own accord.
    small_talk: Option<String>,
    pick: u32,
}

impl Moment {
    /// Where its feet are now, and how large it is drawn.
    pub fn now(&self) -> (Pos2, f32) {
        let Stand { foot, k } = self.stand;
        let drawn = SIZE_AT_HOME * self.dressed.relative_size() * k;
        (pos2(foot.x + self.act.x * k, foot.y - self.act.lift * k) + self.laid(drawn), drawn)
    }

    /// How far its feet are from where it stood while it lies in the snow, or is
    /// on its way there.
    fn laid(&self, drawn: f32) -> Vec2 {
        if self.act.lies == 0.0 {
            return Vec2::ZERO;
        }
        let (angle, back) = potter::LAID;
        (potter::LAID_AT - banada_ui::buddy3d::lying(&self.dressed, angle, back).center().to_vec2()) * drawn * self.act.down()
    }

    /// It lies in the snow, or is on its way down or up.
    pub fn lies(&self) -> bool {
        self.act.lies > 0.0
    }

    /// It is doing more than standing there.
    pub fn stirring(&self) -> bool {
        self.act.lifted || self.act.play.is_some_and(|(play, _)| play != Play::Idle)
    }

    /// How far along its stage it has wandered, and how far off the ground.
    pub fn along(&self) -> (f32, f32) {
        (self.act.x, self.act.lift)
    }

    /// The buddy and what it holds, without anything that is clicked.
    pub fn paint(&self, painter: &egui::Painter) {
        let Stand { foot: home, k } = self.stand;
        let ground = home.y;
        let x = home.x + self.act.x * k;
        let drawn = SIZE_AT_HOME * self.dressed.relative_size() * k;
        let at = |x: f32| self.stand.left() + x * k;
        if let Mood::Installing(progress) = self.mood {
            // The line it paces.
            let line = Rect::from_min_max(pos2(at(446.0), ground - 1.5), pos2(at(640.0), ground + 1.5));
            painter.rect_filled(line, 0, kit::look().track);
            let lit = line.width() * progress.unwrap_or(0.0).clamp(0.0, 1.0);
            if lit > 0.0 {
                kit::paint::neon_line(painter, vec![line.left_center(), line.left_center() + vec2(lit, 0.0)], 3.0, kit::pal::cyan());
            }
        }
        let act = &self.act;
        let pose = Pose {
            // It faces the igloo.
            flip: act.away == act.turned,
            alpha: if self.asleep { 0.85 } else { 1.0 },
            angle: act.angle,
            lies: act.lies,
            scale: act.scale,
            play: act.play,
            lifted: act.lifted,
            up: act.lift * k,
            dance: act.dance,
            emote: None,
            room: None,
            busy: act.habit.is_some() || act.angle != 0.0,
        };
        let foot = standing(&self.dressed, pos2(x, ground - act.lift * k) + self.laid(drawn), drawn);
        // The angel it made lies under it; the rest is in front.
        let extra = |under: bool| {
            if let Some(extra) = act.extra.filter(|e| matches!(e, potter::Extra::Angel(_)) == under) {
                let home = if under { home + potter::LAID_AT * drawn } else { home };
                potter::paint(painter, extra, home, pos2(x, ground), drawn, act.turned, banada_ui::buddy3d::eyes(&self.dressed));
            }
        };
        extra(true);
        match self.reveal {
            Some(t) => art::paint_reveal(painter, &self.dressed, foot, self.stand.square(), pose, self.time, t),
            None => art::paint_stage(painter, &self.dressed, foot, self.stand.square(), pose, self.time),
        }
        extra(false);
        // A parcel stays on the ground while its owner dances.
        let prop_x = if self.jams.is_some() { home.x } else { x };
        match self.company.arrival {
            // Whoever just came in stands beside it, looking at it.
            Some((x, own)) => {
                let pal = arrived(self.visitor.as_ref());
                let foot = standing(&pal, pos2(at(x), ground), own * k);
                art::paint_buddy(painter, &pal, foot, own * k, Pose { flip: true, ..Pose::default() });
            }
            None => paint_prop(painter, self.mood, self.visitor.as_ref(), pos2(prop_x, ground), drawn, k, self.asleep),
        }
        if let Some(time) = self.jams {
            jam::paint_notes(painter, &self.dressed, home, drawn, time);
        }
    }
}

/// How fast it falls (points of its stage a second, each second), and how fast it walks back.
const FALLS: f32 = 1500.0;
const WALKS: f32 = 55.0;

/// The buddy away from its place, since the mouse lifted it: in the hand, then
/// falling, then walking back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Carried {
    /// How far aside it is, and how high.
    x: f32,
    lift: f32,
    /// The mouse still has it.
    held: bool,
    /// How fast it falls; how long it has been on its way back.
    fast: f32,
    back: f32,
}

impl Carried {
    /// Where it is `passed` seconds later. `None`: back in its place.
    fn on(mut self, passed: f32) -> Option<Carried> {
        if self.held {
            return Some(self);
        }
        if self.lift > 0.0 {
            self.fast += FALLS * passed;
            self.lift = (self.lift - self.fast * passed).max(0.0);
            return Some(self);
        }
        self.back += passed;
        // It lands and gathers itself first.
        if self.back > 0.6 {
            self.x -= self.x.signum() * (WALKS * passed).min(self.x.abs());
        }
        (self.x != 0.0 || self.back < 0.6).then_some(self)
    }

    fn act(self) -> Act {
        let walks = !self.held && self.lift <= 0.0 && self.back > 0.6;
        Act { x: self.x, lift: self.lift, lifted: self.held, away: walks && self.x < 0.0, play: walks.then_some((Play::Walk, f64::from(self.back - 0.6))), next: 0.0, ..Act::default() }
    }
}

impl BuddyUi {
    /// What the buddy does this frame, standing at `stand`.
    pub fn at_home(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, door: &AtDoor, stand: Stand) -> Moment {
        let moves = self.moves();
        let dressed = Dressed { crown: (door.crowned)(""), ..of(settings.get()) };
        let size = SIZE_AT_HOME * dressed.relative_size();
        let guest = door.igloo.guests.first().filter(|_| !settings.get().skip_visits).cloned();
        let company = company(self.mood, size, guest.as_ref().map(|g| Dressed::from_card(&g.card).relative_size() * visit::SIZE));
        self.rink = door.igloo.uses(Item::IceRink);

        let time = ui.input(|i| i.time);
        let focused = ui.input(|i| i.focused);
        let pick = self.voice.words_for(self.mood);
        #[cfg(debug_assertions)]
        let focused = focused || self.preview_talk || self.preview_habit.is_some();
        let reveal = self.reveal_at(settings, focused, moves);
        self.guest_over = guest.is_some();
        // Back from an outing: it says so, once, when it is looked at.
        if let Some(line) = door.igloo.home_line.as_ref().filter(|_| focused && reveal.is_none() && !self.voice.speaking()) {
            if settings.get().buddy_may_chat() {
                self.voice.tell(line.clone(), Instant::now());
            }
            self.told_home = true;
        }
        // Quiet while the scene plays.
        let small_talk = match reveal {
            Some(_) => None,
            None => self.small_talk(ui.ctx(), focused, settings, door.owner, guest.as_ref()),
        };
        let mut act = Act::default();
        // Its news waits until it is looked at; without movement there is nothing to show.
        if focused || !moves {
            self.show_off_at(time, moves);
        }
        let moving = moves && kit::smooth::watched(ui.ctx());
        if moving {
            act = self.act(time, &dressed, size);
            if let Some(t) = self.petted.map(|at| at.elapsed().as_secs_f32() / PETTED.as_secs_f32()).filter(|t| *t < 1.0) {
                act = Act { play: Some((Play::Happy, f64::from(t * PETTED.as_secs_f32()))), ..Act::default() };
            }
            if let Some(since) = self.woke.map(|at| at.elapsed().as_secs_f64()).filter(|t| *t < buddy3d::length(&dressed, Play::Wake)) {
                act = Act { play: Some((Play::Wake, since)), ..Act::default() };
            }
            let passed = ui.input(|i| i.stable_dt).min(0.05);
            self.carried = self.carried.filter(|_| reveal.is_none()).and_then(|c| c.on(passed));
            if let Some(carried) = self.carried {
                act = carried.act();
            }
            if act.dance.is_some() {
                // As often as the Graphics setting draws movement.
                kit::smooth::next(ui.ctx());
            } else {
                ui.ctx().request_repaint_after(Duration::from_secs_f64(act.next));
            }
        }
        if !moving {
            self.carried = None;
        }
        if reveal.is_some() {
            ui.ctx().request_repaint();
        }
        Moment {
            time: alive(ui, &dressed, moves),
            jams: self.jams().then(|| moving.then_some(time)),
            asleep: self.asleep(),
            dressed,
            stand,
            mood: self.mood,
            company,
            guest,
            visitor: self.visitor.clone(),
            act,
            reveal,
            small_talk,
            pick,
        }
    }

    /// What is clicked and read at the buddy, over the painted village: the
    /// visitor's button, Ellie Mae, its menu and its speech tag. Nothing is
    /// written outside `bounds`, nor over `sign`.
    #[allow(clippy::too_many_arguments)]
    pub fn after_home(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, door: &AtDoor, moment: Moment, keeper_at: Stand, bounds: Rect, sign: Rect, igloo: Rect) -> Option<Nav> {
        let moves = self.moves();
        let mut nav = None;
        let Stand { foot: home, k } = moment.stand;
        let ground = home.y;
        let dressed = moment.dressed;
        if let Some(guest) = &moment.guest {
            let now = crate::shell::now_secs();
            let wave = match door.igloo.guestbook.iter().find(|e| e.id == guest.id) {
                Some(entry) if !visits::waveable(entry, now) => visit::Wave::Yes(entry.waved.then_some(Sent::Ok)),
                Some(_) if settings.get().appear_offline => visit::Wave::Hidden,
                Some(_) => visit::Wave::Yes((door.waving)(&guest.id)),
                None => visit::Wave::No,
            };
            let left = moment.stand.left();
            if visit::paint(ui, guest, (door.crowned)(&guest.from), &dressed, moment.mood, pos2(left, ground), moment.company.guest * k, moves, self.jams().then(|| self.beats()), k, &wave) {
                nav = Some(Nav::Wave(guest.id.clone()));
            }
        }

        let keeper = self.keeper.show(ui, keeper_at.left(), keeper_at.foot.y, keeper_at.k, 0.0, moves);

        // The buddy is a button: its card.
        let (foot, drawn) = moment.now();
        let feet = if self.carried.is_some() { foot.y } else { ground };
        let hit = Rect::from_min_max(pos2(foot.x - drawn * 0.45, feet - drawn * 0.9), pos2(foot.x + drawn * 0.45, feet + 4.0));
        let response = ui.interact(hit, ui.scope_id().with("buddy"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &settings.get().buddy.name));
        // It can be picked up; let go, it falls and walks back to its place.
        if response.dragged_by(egui::PointerButton::Primary) && moves && moment.reveal.is_none() {
            let was = self.carried.unwrap_or(Carried { x: moment.act.x, lift: moment.act.lift, ..Carried::default() });
            let by = response.drag_delta() / k;
            let room = |side: f32| (side - home.x) / k;
            let half = drawn * 0.5;
            let (left, right) = (room(bounds.left() + half), room(bounds.right() - half));
            let high = (ground - bounds.top() - drawn).max(0.0) / k;
            self.carried = Some(Carried { x: (was.x + by.x).clamp(left.min(0.0), right.max(0.0)), lift: (was.lift - by.y).clamp(0.0, high), held: true, ..Carried::default() });
            ui.ctx().request_repaint();
        } else if let Some(carried) = &mut self.carried {
            carried.held = false;
        }
        #[cfg(debug_assertions)]
        if std::mem::take(&mut self.preview_menu) {
            lineup::ask_card(ui.ctx(), "");
        }
        #[cfg(debug_assertions)]
        if let Some(side) = self.preview_side.take() {
            lineup::ask_card(ui.ctx(), "");
            super::face::turn(ui.ctx(), "", side, &settings.get().buddy.name);
        }
        if response.clicked() {
            lineup::ask_card(ui.ctx(), "");
        }
        let save = &settings.get().buddy;
        let answers = save.met.as_ref().and_then(|m| m.answers);

        // What it says. Asleep, it says nothing.
        let mut tagged = false;
        // Its pointer ends just over the speaker's head, wherever it is and
        // however small.
        let head = ground - drawn * HEAD;
        let tag = |x: f32, head: f32| {
            let area = tag_area(bounds, sign, pos2(x, head - POINTER));
            (area, pos2(x.clamp(area.left() + 12.0, area.right() - 12.0), head))
        };
        let (area, tip) = tag(foot.x, head);
        let mood = moment.mood;
        let (time, species) = (ui.input(|i| i.time), dressed.buddy.species);
        let voice = voices::of(species);
        let guest_penguin = moment.guest.as_ref().is_some_and(|g| Dressed::from_card(&g.card).buddy.species == Species::Penguin);
        voices::home(species == Species::Penguin || guest_penguin, time);
        if let Some(said) = keeper {
            // She keeps the place: while she speaks, the buddy waits.
            tagged = true;
            voices::tag(voices::ELLIE, said.line, Line::Chatter, time);
            let (area, tip) = tag(said.head.x, said.head.y);
            speech_tag(ui, area, tip, said.line, None, false);
        } else if let Some(words) = &moment.small_talk {
            tagged = true;
            let line = match (std::mem::take(&mut self.greeting), mood) {
                (true, _) => Line::Hello,
                (false, Mood::ServerAsleep) => Line::Asleep,
                _ => Line::Chatter,
            };
            voices::tag(voice, words, line, time);
            speech_tag(ui, area, tip, words, None, false);
        } else if moment.reveal.is_some() {
            tagged = true;
        } else if self.up == Some(Up::Missing) && !matches!(mood, Mood::Installing(_) | Mood::Broke) {
            tagged = true;
            if speech_tag(ui, area, tip, lines::MISSING, Some("Help it look"), true) {
                self.quiz = Some(Default::default());
            }
        } else if mood != Mood::UpToDate && self.tells() {
            let turn = match (mood, self.working_since) {
                (Mood::Installing(_), Some(at)) => (at.elapsed().as_secs() / NEW_WORDS.as_secs()) as u32,
                _ => 0,
            };
            let visitor = moment.visitor.as_ref().map_or(("A friend", "Their buddy"), |f| (lineup::owner(f), f.card.name.as_str()));
            let words = lines::say(mood, &dressed, door.owner, moment.pick.wrapping_add(turn), visitor, answers.as_ref());
            let link = match mood {
                Mood::Broke => Some(send_to(door.owner)),
                _ if self.offers_a_slide() => Some("Go for a slide".to_owned()),
                _ => None,
            };
            tagged = true;
            let line = match mood {
                Mood::Update(_) => Some(Line::Packs),
                Mood::Installing(_) => Some(Line::Installing),
                Mood::FriendIn => Some(Line::FriendIn),
                Mood::Broke => Some(Line::Broke),
                Mood::ServerAsleep => Some(Line::Asleep),
                Mood::UpToDate => None,
            };
            if let Some(line) = line {
                // Its words change as it works: the kind of news is what is new.
                voices::tag(voice, &format!("{line:?}"), line, time);
            }
            if speech_tag(ui, area, tip, &words, link.as_deref(), matches!(mood, Mood::Update(_))) {
                nav = match mood {
                    Mood::Broke => Some(Nav::Go(Page::CheckPc)),
                    Mood::Update(_) => Some(Nav::BringUpdates),
                    _ => Some(Nav::Go(Page::SnowRun)),
                };
            }
        }
        // The sleeping igloo's Z's go where a speech tag would be.
        if !door.awake && !tagged {
            art::paint_snooze(ui.painter(), igloo);
        }
        nav
    }
}

/// The room a speech tag has: its bottom at `point`, centred on it where it
/// can be, inside `bounds` and clear of `sign`.
fn tag_area(bounds: Rect, sign: Rect, point: Pos2) -> Rect {
    let half = TAG_WIDE / 2.0;
    let mut right = bounds.right() - 8.0;
    // The box grows upwards: under the sign's side it keeps left of it.
    if point.y - TAG_HIGH < sign.bottom() {
        right = right.min(sign.left() - 8.0);
    }
    let middle = point.x.min(right - half).max(bounds.left() + 8.0 + half);
    Rect::from_min_max(pos2(middle - half, bounds.top()), pos2(middle + half, point.y))
}

/// Where the buddy stands on its own stage.
const HOME_X: f32 = 524.0;
/// Between it and whoever stands beside it.
const BESIDE: f32 = 4.0;
/// How large it is on its stage.
const SIZE_AT_HOME: f32 = 92.0;
/// How high its head is, and so where the speech tag points, for each point
/// of its size; how long that pointer is; the tag's width, and the most
/// height one takes.
const HEAD: f32 = 0.82;
const POINTER: f32 = 22.0;
const TAG_WIDE: f32 = 192.0;
const TAG_HIGH: f32 = 130.0;

/// Where those around the buddy stand on its stage.
#[derive(Clone, Copy, Debug)]
struct Company {
    /// Whoever just came in: the middle and the size of their buddy.
    arrival: Option<(f32, f32)>,
    /// The middle of a visiting buddy.
    guest: f32,
}

/// `size`: the buddy at home, as drawn; `guest`: the visitor, if one is over.
fn company(mood: Mood, size: f32, guest: Option<f32>) -> Company {
    let arrival = (mood == Mood::FriendIn).then(|| {
        let own = (size * 0.82).max(58.0);
        (HOME_X + size / 2.0 + BESIDE + own / 2.0, own)
    });
    // What it holds beside itself, as far as that reaches (`paint_prop`).
    let k = size / 100.0;
    let held = match mood {
        Mood::Update(_) => 33.0 * k + 40.0,
        Mood::ServerAsleep => 33.0 * k + 34.0,
        Mood::Broke => 40.0 * k + 26.0,
        _ => 0.0,
    };
    let own = guest.unwrap_or(0.0);
    let guest_x = match mood {
        // On the other side: it paces, or somebody just took this one.
        Mood::Installing(_) => 436.0,
        Mood::FriendIn => 420.0,
        _ => (HOME_X + held.max(size / 2.0) + BESIDE + own / 2.0).max(598.0),
    };
    Company { arrival, guest: guest_x }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn let_go_it_falls_lands_and_walks_back_to_its_place() {
        let held = Carried { x: -90.0, lift: 120.0, held: true, ..Carried::default() };
        assert_eq!(held.on(1.0), Some(held));
        assert!(held.act().lifted);
        let (mut now, mut seconds, mut landed) = (Some(Carried { held: false, ..held }), 0.0, None);
        while let Some(c) = now {
            assert!((-90.0..=0.0).contains(&c.x) && c.lift >= 0.0);
            if c.lift == 0.0 {
                landed.get_or_insert(seconds);
            }
            if c.act().play.is_some() {
                assert!(c.lift == 0.0 && c.act().away, "it looks where it walks");
            }
            seconds += 1.0 / 60.0;
            now = c.on(1.0 / 60.0);
        }
        assert!((0.3..0.6).contains(&landed.unwrap()) && (2.0..3.5).contains(&seconds), "{landed:?} {seconds}");
    }

    #[test]
    fn whoever_is_beside_the_buddy_never_stands_on_it() {
        for size in [60.0, 92.0, 120.0] {
            let with = company(Mood::FriendIn, size, Some(80.0));
            let (x, own) = with.arrival.unwrap();
            assert!(x - own / 2.0 >= HOME_X + size / 2.0 + BESIDE - 0.1, "the arrival is beside it");
            assert!(with.guest + 40.0 <= HOME_X - size / 2.0, "the visitor makes way");
            for mood in [Mood::UpToDate, Mood::Update(1), Mood::ServerAsleep, Mood::Broke] {
                let with = company(mood, size, Some(80.0));
                assert!(with.arrival.is_none() && with.guest - 40.0 >= HOME_X + size / 2.0, "{mood:?}");
            }
        }
    }

    #[test]
    fn a_speech_tag_stays_on_the_page_and_off_the_sign() {
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let sign = Rect::from_min_size(pos2(540.0, 10.0), vec2(240.0, 100.0));
        for x in [0.0, 400.0, 620.0, 900.0] {
            let area = tag_area(bounds, sign, pos2(x, 200.0));
            assert!(area.left() >= 0.0 && area.right() <= sign.left(), "{x}: {area:?}");
        }
        // Well under the sign it has the whole width.
        assert!(tag_area(bounds, sign, pos2(900.0, 500.0)).right() > sign.left());
    }
}
