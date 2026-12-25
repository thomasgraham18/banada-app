//! The About tab: the moods it has, the skins it has opened, and the one
//! reroll.

use banada_core::{
    buddy::{Species, Stage},
    skins,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{Arrangement, Button, Fit, Part, Sheet},
    mono_bold,
    sprite::{Play, Pose},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense, Vec2};

use super::{super::*, heading, Me};
use crate::shell::buddy::{skin_price, skins_open};

#[derive(Default)]
pub struct AboutView {
    /// The mood card that was clicked, and when.
    moved: Option<(usize, f64)>,
    /// The animal kept, said until the page is left.
    settled: Option<Species>,
}

/// A mood card's height, and in the small arrangement.
const CARD: f32 = 324.0;
const SMALL_CARD: f32 = 230.0;
/// How long a clicked mood plays.
const PLAYS: f64 = 4.0;
/// The widest the card about another animal gets.
const UNDER: f32 = 1120.0;
/// Its button.
const SHOW: Vec2 = vec2(190.0, 58.0);

pub(super) const MOODS: [Mood; 6] = [Mood::UpToDate, Mood::Update(1), Mood::Installing(Some(0.43)), Mood::ServerAsleep, Mood::FriendIn, Mood::Broke];

/// Returns how far down the page reaches, in units.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(buddy: &mut BuddyUi, ui: &mut egui::Ui, sheet: &Sheet, me: &Me, settings: &mut SettingsStore, taken: Option<&[Species]>, top: f32) -> f32 {
    let fit = sheet.fit;
    let width = sheet.size.x;
    let small = sheet.arrangement == Arrangement::Small;
    let painter = ui.painter().clone();
    let title = "One buddy, six moods";
    let rect = fit.title(&painter, width / 2.0, top + 70.0, Align::Center, 72.0, width, title);
    ui.interact(rect, ui.scope_id().with("moods-title"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));

    let (columns, gap) = if small { (2, 16.0) } else { (3, 24.0) };
    let rows = MOODS.len() / columns;
    let each = (width - gap * (columns - 1) as f32) / columns as f32;
    let first = top + 126.0;
    // The two animals need more room under the cards.
    let under = if matches!(settings.get().buddy.reroll, Some(Reroll { done: false, .. })) { 540.0 } else { 340.0 };
    let tall = if small { SMALL_CARD } else { ((sheet.size.y - first - under) / rows as f32).clamp(250.0, CARD) };
    for i in 0..MOODS.len() {
        let at = Rect::from_min_size(pos2((i % columns) as f32 * (each + gap), first + (i / columns) as f32 * (tall + gap)), vec2(each, tall));
        mood(buddy, ui, fit, at, i, small, me);
    }
    let mut y = first + rows as f32 * (tall + gap) - gap + 40.0;

    let sleeps = "It sleeps when it's late, or when you've been away from the window a while.";
    y += fit.two_lines(&painter, width / 2.0, y, Align::Center, text, 23.0, kit::pal::text(), width, sleeps) + 56.0;

    if skins_open(&settings.get().buddy) > 0 {
        y = wardrobe(buddy, ui, fit, y, width, small, me, settings) + 56.0;
    }

    let save = &settings.get().buddy;
    let other = !save.chosen && reroll_shows(buddy, settings.get(), taken);
    if !other {
        // The last line's middle, or the skins' foot, is 56 above.
        return y - 36.0;
    }
    // In a card in the middle like the moods, its words no wider than they read well.
    let wide = if small { width } else { width.min(UNDER) };
    let x = (width - wide) / 2.0;
    let top = y - 30.0;
    let (under, over) = (ui.painter().add(egui::Shape::Noop), 34.0);
    let foot = reroll(buddy, ui, fit, x + over, top + over, wide - 2.0 * over, me, settings, taken) + over - 6.0;
    let edge = egui::Stroke::new(fit.len(1.5).max(1.0), kit::look().line);
    ui.painter().set(under, egui::Shape::Rect(egui::epaint::RectShape::stroke(fit.rect(x, top, wide, foot - top), fit.len(20.0), edge, egui::StrokeKind::Inside)));
    foot + 10.0
}

fn mood(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, at: Rect, i: usize, small: bool, me: &Me) {
    let mood = MOODS[i];
    let (x, y, w, h) = (at.left(), at.top(), at.width(), at.height());
    let now = std::mem::discriminant(&mood) == std::mem::discriminant(&buddy.mood);
    let (name, color) = mood.on_the_board();
    let rect = fit.rect(x, y, w, h);
    let response = ui.interact(rect, ui.scope_id().with(("mood", i)), Sense::click());
    let said = format!("{name}: {}{}", mood.explained(), if now { " Right now" } else { "" });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, now, &said));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let time = ui.input(|input| input.time);
    if response.clicked() {
        buddy.about.moved = Some((i, time));
        ui.ctx().request_repaint();
    }
    let moves = buddy.moves() && kit::smooth::watched(ui.ctx());
    let since = buddy.about.moved.filter(|(at, from)| moves && *at == i && time - from < PLAYS).map(|(_, from)| time - from);
    let painter = ui.painter().clone();
    if now {
        fit.card(&painter, rect, 20.0, 2.0, color, 0.9);
    } else {
        fit.card(&painter, rect, 20.0, 1.5, if response.hovered() { color } else { kit::look().line }, 0.0);
    }

    let art_wide = w * if small { 0.42 } else { 0.46 } - 14.0;
    // Its own age, so that no look to come is given away; what it holds keeps
    // the grown one's places, clear of a small one.
    let d = me.dressed;
    let pal = arrived(buddy.visitor.as_ref());
    let placed = Placed::new(mood, art_wide, h, drawn_wide(&d), drawn_wide(&pal), d.relative_size().clamp(0.68, 1.0));
    let size = fit.len(placed.size);
    let (rest, played) = match mood {
        Mood::UpToDate => (Play::Idle, Play::Happy),
        Mood::Update(_) => (Play::Idle, Play::Wave),
        Mood::Installing(_) => (Play::Walk, Play::Happy),
        Mood::ServerAsleep => (Play::Idle, Play::Shiver),
        Mood::FriendIn => (Play::Wave, Play::Happy),
        Mood::Broke => (Play::Shiver, Play::Wave),
    };
    let mut across = placed.foot;
    // Each at its own moment, and what isn't standing about only now and then.
    let own = time + i as f64 * 1.7;
    let resting = match rest {
        _ if !moves => (rest, 0.4),
        Play::Wave | Play::Shiver if own % 6.0 < PLAYS => (rest, own % 6.0),
        _ => (Play::Idle, own),
    };
    let mut pose = Pose { play: Some(since.map_or(resting, |t| (played, t))), ..Pose::default() };
    // It paces while that is what goes on, or when asked to.
    let paces = matches!(mood, Mood::Installing(_)) && moves && (now || since.is_some());
    if paces {
        let turn = (time / 5.0 * std::f64::consts::TAU) as f32;
        across += art_wide * PACES * turn.sin();
        (pose.flip, pose.play) = (turn.cos() < 0.0, Some((Play::Walk, time)));
    }
    if moves {
        kit::smooth::next(ui.ctx());
    }
    let ground = y + h - 24.0;
    let left = x + 14.0;
    let foot = fit.pos(left + across, ground);
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    art::paint_buddy(&clip, &d, standing(&d, foot, size), size, pose);
    let beside = fit.pos(left + placed.beside, ground);
    match mood {
        Mood::Update(_) => sticker::stand(&clip, beside + vec2(0.0, fit.len(4.0)), fit.len(placed.prop), Sticker::SignFiles, Pose::default()),
        Mood::ServerAsleep => sticker::stand(&clip, beside + vec2(0.0, fit.len(4.0)), fit.len(placed.prop), Sticker::Lantern, Pose::default()),
        Mood::FriendIn => {
            // They look at each other.
            let size = fit.len(placed.prop);
            art::paint_buddy(&clip, &pal, standing(&pal, beside, size), size, Pose { flip: true, ..Pose::default() });
        }
        Mood::Broke => {
            fit.text(&clip, left + placed.beside, y + h * 0.24, Align::Center, mono_bold, h * 0.25, color, "!");
        }
        Mood::UpToDate | Mood::Installing(_) => {}
    }
    if let Mood::Installing(Some(done)) = mood {
        fit.progress(&painter, fit.rect(left + art_wide * 0.04, ground + 9.0, art_wide * 0.92, 6.0), done, kit::pal::cyan());
    }

    let tx = x + 14.0 + art_wide + if small { 10.0 } else { 18.0 };
    let room = x + w - tx - if small { 14.0 } else { 26.0 };
    let (name_size, words_size) = if small { (26.0, 21.0) } else { (32.0, 25.0) };
    let more = fit.second_line(&painter, text_strong, name_size, room, name);
    let words = painter.layout(mood.explained().to_owned(), text(fit.size(words_size)), kit::pal::text_body(), fit.len(room));
    let lines = words.size().y / fit.k;
    let all = name_size * 1.2 + more + 10.0 + lines + if now { 40.0 } else { 0.0 };
    let from = y + ((h - all) / 2.0).max(8.0);
    fit.two_lines(&painter, tx, from + name_size * 0.6, Align::Min, text_strong, name_size, kit::pal::text(), room, name);
    let below = from + name_size * 1.2 + more + 10.0;
    painter.galley(fit.pos(tx, below), words, kit::pal::text_body());
    if now {
        fit.label(&painter, tx, below + lines + 28.0, Align::Min, 19.0, color, "Right now");
    }
}

/// How far it paces to either side, of the picture's part of the card.
const PACES: f32 = 0.05;

/// Where a mood's picture goes in its part of the card, `wide` units: all of
/// it inside, whatever the animal, and as large as that allows.
#[derive(Debug)]
pub(super) struct Placed {
    /// The buddy's size, and where its feet are from the left.
    pub size: f32,
    pub foot: f32,
    /// How large what stands beside it is, and where its middle is.
    pub prop: f32,
    pub beside: f32,
}

/// How far a buddy reaches to the left and right of its feet, of the size it
/// is painted at.
pub(super) fn drawn_wide(d: &Dressed) -> (f32, f32) {
    let k = (0.92 / kit::buddy3d::tall(d)).min(1.0);
    let (left, right) = kit::buddy3d::wide(d);
    (left * k, right * k)
}

impl Placed {
    /// `own` and `pal`: how far the two reach (`drawn_wide`); `relative`: its
    /// age's size.
    pub fn new(mood: Mood, wide: f32, high: f32, own: (f32, f32), pal: (f32, f32), relative: f32) -> Placed {
        // For its outline, and a tail that swings.
        const AIR: f32 = 0.05;
        let own = (own.0 + AIR, own.1 + AIR);
        let paces = matches!(mood, Mood::Installing(_));
        let own = if paces { (own.0.max(own.1), own.0.max(own.1)) } else { own };
        // What stands beside it: its height, how far to its left and right.
        let (prop, before, after) = match mood {
            Mood::Update(_) => (0.36, 0.17, 0.17),
            Mood::ServerAsleep => (0.5, 0.16, 0.18),
            Mood::FriendIn => (0.46, 0.46 * pal.1, 0.46 * (pal.0 + AIR)),
            Mood::Broke => (0.0, 0.04, 0.08),
            Mood::UpToDate | Mood::Installing(_) => (0.0, 0.0, 0.0),
        };
        // Clear of the words beside it.
        let room = wide - 14.0 - if paces { 2.0 * PACES * wide } else { 0.0 };
        let all = relative * (own.0 + own.1) + before + after;
        let grown = (wide.min(high * 0.8) * 0.93).min(room / all);
        let start = (wide - 14.0 - grown * all) / 2.0;
        let foot = start + grown * relative * own.0;
        Placed { size: grown * relative, foot, prop: grown * prop, beside: foot + grown * (relative * own.1 + before) }
    }
}

/// A skin card's height.
const SKIN_CARD: f32 = 330.0;

/// The cards of the skins when `open` of them are, each with its name. The
/// special ones are a secret until they are open: one that isn't has no name,
/// picture or hint, and with none open there are no cards. Only the second,
/// which is bought, stands as a plain block of ice with its price once the
/// first is open, or nobody would ever find it.
pub(super) fn skin_cards(open: u8) -> Vec<(u8, &'static str)> {
    if open == 0 {
        return Vec::new();
    }
    let mut cards = vec![(0, "Own colours")];
    cards.extend((1..=open).zip(skins::NAMES));
    if open == 1 {
        cards.push((2, "Something in the ice"));
    }
    cards
}

/// The skins, each shown on this buddy as an elder. Returns their foot.
#[allow(clippy::too_many_arguments)]
fn wardrobe(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, small: bool, me: &Me, settings: &mut SettingsStore) -> f32 {
    let save = &settings.get().buddy;
    let (open, chosen) = (skins_open(save), save.skin);
    heading(ui, fit, 0.0, y, kit::accent(), "Skins");
    let (columns, gap) = if small { (2, 16.0) } else { (4, 24.0) };
    let each = (width - gap * (columns - 1) as f32) / columns as f32;
    let top = y + 30.0;

    let elder = me.dressed.stage == Stage::Elder;
    let worn = if elder && chosen <= open { chosen } else { 0 };
    let price = skin_price(me.igloo);
    let mut picked = None;
    let cards = skin_cards(open);
    let count = cards.len();
    for (i, (skin, name)) in cards.into_iter().enumerate() {
        let at = Rect::from_min_size(pos2((i % columns) as f32 * (each + gap), top + (i / columns) as f32 * (SKIN_CARD + gap)), vec2(each, SKIN_CARD));
        let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
        let owned = skin == 0 || (elder && skin <= open);
        let wearing = worn == skin;
        let sealed = skin > open;
        let buyable = sealed && elder;
        let usable = (owned && !wearing) || (buyable && me.igloo.shells >= price);
        let what = match () {
            () if wearing => "Wearing it".to_owned(),
            () if owned => "Click to wear".to_owned(),
            () if sealed && buddy.buying_skin => format!("Click again to spend {} shells", price.words()),
            () if sealed => format!("{} shells", price.words()),
            () => String::new(),
        };
        let response = ui.interact(rect, ui.scope_id().with(("skin", skin)), if usable { Sense::click() } else { Sense::hover() });
        let said = format!("{name}: {what}");
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, usable, wearing, &said));
        let painter = ui.painter().clone();
        if wearing {
            fit.card(&painter, rect, 20.0, 2.0, kit::pal::cyan(), 0.9);
        } else {
            fit.card(&painter, rect, 20.0, 1.5, if usable && response.hovered() { kit::pal::cyan() } else { kit::look().line }, 0.0);
        }
        // As the elder it is worn by.
        let shown = Dressed { stage: Stage::Elder, look: skin, hat: None, wear: None, crown: false, ..me.dressed };
        let size = fit.len((each * 0.7).min(170.0));
        let middle = at.center().x;
        if sealed {
            kit::sealed::paint_frozen(&painter, me.dressed.buddy, Rect::from_center_size(fit.pos(middle, at.top() + 116.0), vec2(size, size)), kit::sealed::Signal::still(0), 0.0, 0.0);
        } else {
            art::paint_buddy(&painter.with_clip_rect(rect.intersect(painter.clip_rect())), &shown, standing(&shown, fit.pos(middle, at.top() + 200.0), size), size, Pose::default());
        }
        let room = each - 24.0;
        fit.words(&painter, middle, at.top() + 234.0, Align::Center, text_strong, 26.0, 0.0, kit::pal::text(), room, name);
        let mut job = egui::text::LayoutJob::simple(what, text(fit.size(21.0)), kit::pal::muted(), fit.len(room));
        job.halign = Align::Center;
        painter.galley(fit.pos(middle, at.top() + 258.0), painter.layout_job(job), kit::pal::muted());
        if usable && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            if owned {
                picked = Some(skin);
            } else {
                buddy.pay_skin = buddy.buying_skin;
                buddy.buying_skin = !buddy.buying_skin;
                ui.ctx().request_repaint();
            }
        }
    }
    if let Some(skin) = picked {
        settings.update(|s| s.buddy.style(|b| b.skin = skin));
        ui.ctx().request_repaint();
    }
    let rows = count.div_ceil(columns) as f32;
    top + rows * (SKIN_CARD + gap) - gap
}

/// Is there anything to say about another animal? Somebody who picked from
/// three shapes has had their say.
fn reroll_shows(buddy: &BuddyUi, settings: &Settings, taken: Option<&[Species]>) -> bool {
    match settings.buddy.reroll {
        Some(Reroll { done, .. }) => !done || buddy.about.settled.is_some(),
        // Only with the site's word on what is free, and only when it will
        // hear of it (usage on).
        None => taken.is_some() && !settings.skip_usage_id,
    }
}

/// Words that wrap, from `y` down, and where they end.
#[allow(clippy::too_many_arguments)]
fn paragraph(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, size: f32, color: Color32, words: &str) -> f32 {
    let galley = ui.painter().layout(words.to_owned(), text(fit.size(size)), color, fit.len(width));
    let at = fit.pos(x, y);
    let tall = galley.size().y / fit.k;
    ui.interact(Rect::from_min_size(at, galley.size()), ui.scope_id().with(("words", words)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.painter().galley(at, galley, color);
    y + tall
}

/// A violet outline button.
fn violet(ui: &mut egui::Ui, fit: Fit, rect: Rect, words: &str) -> bool {
    let parts = [Part::Words(words)];
    fit.button(ui, fit.rect(rect.left(), rect.top(), rect.width(), rect.height()), &Button::outline(words, &parts, kit::pal::violet())).clicked()
}

/// The one reroll: another free animal, and the player keeps either one.
/// Gone for good once chosen. Returns its foot.
#[allow(clippy::too_many_arguments)]
fn reroll(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, me: &Me, settings: &mut SettingsStore, taken: Option<&[Species]>) -> f32 {
    let save = &settings.get().buddy;
    let (name, d) = (save.name.clone(), &me.dressed);
    let words_at = y + 30.0;
    match save.reroll {
        Some(Reroll { done: true, .. }) => {
            let Some(kept) = buddy.about.settled else { return y };
            heading(ui, fit, x, y, kit::pal::mint(), "Settled");
            let words = format!("The {} is {name}, for good.", kept.label().to_lowercase());
            paragraph(ui, fit, x, words_at, width, 26.0, kit::pal::text(), &words)
        }
        Some(Reroll { offer, .. }) => {
            heading(ui, fit, x, y, kit::pal::violet(), "Which one is yours?");
            let words = format!("Keep either one as {name}. The other goes back for somebody else, and this can't be done again.");
            let top = paragraph(ui, fit, x, words_at, width, 25.0, kit::pal::text(), &words) + 16.0;
            let new = Dressed { buddy: Buddy { species: offer, ..d.buddy }, ..*d };
            let each = ((width - 30.0) / 2.0).min(460.0);
            let mut choice = None;
            for (i, (who, is_new)) in [(d, false), (&new, true)].into_iter().enumerate() {
                let left = x + i as f32 * (each + 30.0);
                let middle = left + each / 2.0;
                let painter = ui.painter().clone();
                let size = fit.len(170.0 * (0.4 + 0.6 * who.relative_size().min(1.0)));
                art::paint_buddy(&painter, who, standing(who, fit.pos(middle, top + 164.0), size), size, Pose::default());
                fit.neon_line(&painter, left, left + each, top + 168.0, 3.0, kit::pal::violet());
                let animal = who.buddy.species.label();
                let line = if is_new { format!("New: {animal}") } else { format!("Now: {animal}") };
                fit.words(&painter, middle, top + 194.0, Align::Center, text_strong, 21.0, 0.0, kit::pal::muted(), each, &line);
                let button = Rect::from_min_size(pos2(left, top + 216.0), vec2(each, 56.0));
                if violet(ui, fit, button, &format!("Keep the {}", animal.to_lowercase())) {
                    choice = Some(is_new);
                }
            }
            if let Some(is_new) = choice {
                settings.update(|s| {
                    let save = &mut s.buddy;
                    save.reroll = Some(Reroll { offer, done: true });
                    if is_new {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                        save.made = Made { at: now.max(save.made.at + 1), buddy: Some(new.buddy), ..save.made };
                    }
                });
                buddy.about.settled = Some(if is_new { offer } else { d.buddy.species });
                ui.ctx().request_repaint();
            }
            top + 272.0
        }
        None => {
            let Some(taken) = taken else { return y };
            let Some(offer) = Species::reroll(&seed(settings.get()), d.buddy.species, taken) else {
                heading(ui, fit, x, y, kit::pal::violet(), "Not your animal?");
                return paragraph(ui, fit, x, words_at, width, 25.0, kit::pal::text(), "No other animal is free to try right now.");
            };
            heading(ui, fit, x, y, kit::pal::violet(), "Not your animal? Try another");
            let words = format!("You get this once, ever. You'll see one other animal next to {name} and keep whichever you like.");
            // The button beside the words, or under them where that is too narrow.
            let beside = width > 700.0;
            let foot = paragraph(ui, fit, x, words_at, if beside { width - SHOW.x - 40.0 } else { width }, 25.0, kit::pal::text(), &words);
            let at = if beside { pos2(x + width - SHOW.x, (y - 8.0 + foot - SHOW.y) / 2.0) } else { pos2(x, foot + 16.0) };
            if violet(ui, fit, Rect::from_min_size(at, SHOW), "Show me") {
                settings.update(|s| s.buddy.reroll = Some(Reroll { offer, done: false }));
                ui.ctx().request_repaint();
            }
            foot.max(at.y + SHOW.y)
        }
    }
}

impl Mood {
    /// Its name on the moods board, and its colour there.
    fn on_the_board(self) -> (&'static str, Color32) {
        match self {
            Mood::UpToDate => ("All up to date", kit::pal::mint()),
            Mood::Update(_) => ("Update waiting", kit::pal::amber()),
            Mood::Installing(_) => ("Installing", kit::pal::cyan()),
            Mood::ServerAsleep => ("Server is off", kit::pal::amber()),
            Mood::FriendIn => ("Friend came in", kit::pal::violet()),
            Mood::Broke => ("Something broke", kit::pal::amber()),
        }
    }

    fn explained(self) -> &'static str {
        match self {
            Mood::UpToDate => "Pottering by the door. Nothing needs you.",
            Mood::Update(_) => "Turns up with a parcel and waits politely.",
            Mood::Installing(_) => "Paces the progress line until it is done.",
            Mood::ServerAsleep => "Holds a lantern and carries on as ever.",
            Mood::FriendIn => "Waves when someone else opens Banada.",
            Mood::Broke => "Looks worried and offers to send a report.",
        }
    }
}
