//! The About tab: the moods it has, its face by the Windows clock, and the one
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
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Rect, Sense, Shape, Stroke};

use super::{super::*, heading, Me};
use crate::{
    services,
    shell::buddy::{skin_price, skins_open},
};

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
/// The most the notes under the moods take.
const UNDER: f32 = 2000.0;

const MOODS: [Mood; 6] = [Mood::UpToDate, Mood::Update(1), Mood::Installing(Some(0.43)), Mood::ServerAsleep, Mood::FriendIn, Mood::Broke];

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

    y = wardrobe(buddy, ui, fit, y, width, small, me, settings) + 56.0;

    let save = &settings.get().buddy;
    let other = !save.chosen && reroll_shows(buddy, settings.get(), taken);
    let all = width.min(UNDER);
    let left = (width - all) / 2.0;
    if small {
        let end = clock(ui, fit, left, y, all, me);
        if other {
            return reroll(buddy, ui, fit, 0.0, end + 34.0, width, me, settings, taken) + 10.0;
        }
        return end + 10.0;
    }
    let column = (all - 70.0) / 2.0;
    // Alone it stands in the middle.
    let x = if other { left } else { (width - column) / 2.0 };
    let mut end = clock(ui, fit, x, y, column, me);
    if other {
        end = end.max(reroll(buddy, ui, fit, left + column + 70.0, y, column, me, settings, taken));
    }
    end + 10.0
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
    let grown = fit.len(art_wide.min(h * 0.8));
    // Its own age, so that no look to come is given away; what it holds keeps
    // the grown one's places, clear of a small one.
    let d = me.dressed;
    let size = grown * 0.93 * d.relative_size().clamp(0.68, 1.0);
    let (rest, played) = match mood {
        Mood::UpToDate => (Play::Idle, Play::Happy),
        Mood::Update(_) => (Play::Idle, Play::Wave),
        Mood::Installing(_) => (Play::Walk, Play::Happy),
        Mood::ServerAsleep => (Play::Idle, Play::Shiver),
        Mood::FriendIn => (Play::Wave, Play::Happy),
        Mood::Broke => (Play::Shiver, Play::Wave),
    };
    let mut across = if mood == Mood::FriendIn { 0.34 } else { 0.46 };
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
        across += 0.13 * turn.sin();
        (pose.flip, pose.play) = (turn.cos() < 0.0, Some((Play::Walk, time)));
    }
    if moves {
        kit::smooth::next(ui.ctx());
    }
    let ground = y + h - 24.0;
    let foot = fit.pos(x + 24.0 + art_wide * across, ground);
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    art::paint_buddy(&clip, &d, standing(&d, foot, size), size, pose);
    let prop = grown * 0.8;
    match mood {
        Mood::ServerAsleep => {
            let lantern = Sticker::Lantern;
            sticker::stand(&clip, foot + vec2(prop * 0.5, 0.0), h * fit.k * 0.42, lantern, Pose::default());
        }
        Mood::Broke => {
            fit.text(&clip, x + 14.0 + art_wide * 0.84, y + h * 0.24, Align::Center, mono_bold, h * 0.25, color, "!");
        }
        _ => paint_prop(&clip, mood, buddy.visitor.as_ref(), foot, prop, prop / 100.0, false),
    }
    if let Mood::Installing(Some(done)) = mood {
        fit.progress(&painter, fit.rect(x + 14.0 + art_wide * 0.04, ground + 9.0, art_wide * 0.92, 6.0), done, kit::pal::cyan());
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

/// A skin card's height.
const SKIN_CARD: f32 = 330.0;

/// Its own colours and the three special skins, each shown on this buddy as an
/// elder, open or not yet. Returns its foot.
#[allow(clippy::too_many_arguments)]
fn wardrobe(buddy: &mut BuddyUi, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, small: bool, me: &Me, settings: &mut SettingsStore) -> f32 {
    heading(ui, fit, 0.0, y, kit::accent(), "Skins");
    let (columns, gap) = if small { (2, 16.0) } else { (4, 24.0) };
    let each = (width - gap * (columns - 1) as f32) / columns as f32;
    let top = y + 30.0;

    let save = &settings.get().buddy;
    let (open, chosen, guests) = (skins_open(save), save.skin, save.skin_guests);
    let elder = me.dressed.stage == Stage::Elder;
    let worn = if elder && chosen <= open { chosen } else { 0 };
    let price = skin_price(me.igloo);
    let mut picked = None;
    for skin in 0..=skins::NAMES.len() as u8 {
        let i = usize::from(skin);
        let at = Rect::from_min_size(pos2((i % columns) as f32 * (each + gap), top + (i / columns) as f32 * (SKIN_CARD + gap)), vec2(each, SKIN_CARD));
        let rect = fit.rect(at.left(), at.top(), at.width(), at.height());
        let owned = skin == 0 || (elder && skin <= open);
        let wearing = worn == skin;
        // The second is for sale once the first is open.
        let buyable = skin == 2 && elder && open == 1;
        let usable = (owned && !wearing) || (buyable && me.igloo.shells >= price);
        let name = i.checked_sub(1).map_or("Own colours", |n| skins::NAMES[n]);
        let what = match skin {
            _ if wearing => "Wearing it".to_owned(),
            _ if owned => "Click to wear".to_owned(),
            1 => format!("Opens after {} days as an Elder", skins::FIRST_AFTER_DAYS),
            2 if buyable && buddy.buying_skin => format!("Click again to spend {} shells", price.words()),
            2 => format!("{} shells, after the first", price.words()),
            _ => format!("Visits from {} friends, after the second ({} so far)", skins::GUESTS, guests.min(skins::GUESTS)),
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
        // As an elder, so a young one's owner sees what is coming.
        let shown = Dressed { stage: Stage::Elder, look: skin, hat: None, wear: None, crown: false, ..me.dressed };
        let size = fit.len((each * 0.7).min(170.0));
        let middle = at.center().x;
        art::paint_buddy(&painter.with_clip_rect(rect.intersect(painter.clip_rect())), &shown, standing(&shown, fit.pos(middle, at.top() + 200.0), size), size, Pose::default());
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
    let rows = (skins::NAMES.len() + 1).div_ceil(columns) as f32;
    top + rows * (SKIN_CARD + gap) - gap
}

/// Its face by the Windows clock, as a picture and in words. Returns its foot.
fn clock(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, me: &Me) -> f32 {
    let painter = ui.painter().clone();
    let name = &me.save.name;
    heading(ui, fit, x, y, kit::accent(), "Icon by the clock");
    let top = y + 30.0;
    let line = |w: f32| Stroke::new(fit.len(w).max(1.0), kit::look().line);
    let ink = kit::pal::text();
    painter.rect_stroke(fit.rect(x, top, 354.0, 84.0), fit.len(14.0), line(1.5), egui::StrokeKind::Inside);
    let mid = top + 42.0;
    fit.text(&painter, x + 34.0, mid, Align::Center, mono_bold, 24.0, ink, "^");
    let icon = fit.rect(x + 66.0, mid - 30.0, 60.0, 60.0);
    painter.rect_stroke(icon.expand(fit.len(7.0)), fit.len(9.0), Stroke::new(fit.len(2.0).max(1.0), kit::pal::cyan()), egui::StrokeKind::Inside);
    kit::buddy3d::paint_head(&painter, &me.dressed, icon, 1.0);
    painter.circle_filled(fit.pos(x + 126.0, mid + 28.0), fit.len(10.0), kit::pal::amber());
    // The wifi mark beside it.
    let base = fit.pos(x + 172.0, mid + 10.0);
    painter.circle_filled(base, fit.len(3.0), ink);
    for r in [11.0, 20.0] {
        let arc: Vec<_> = (0..=12).map(|i| base + egui::Vec2::angled((-135.0 + 90.0 * i as f32 / 12.0_f32).to_radians()) * fit.len(r)).collect();
        painter.add(Shape::line(arc, Stroke::new(fit.len(3.0).max(1.0), ink)));
    }
    let now = services::local_time_hm();
    let day = super::day_words(&services::local_date()).unwrap_or_default();
    fit.text(&painter, x + 330.0, mid - 13.0, Align::Max, mono_bold, 20.0, ink, &now);
    fit.text(&painter, x + 330.0, mid + 15.0, Align::Max, mono_bold, 20.0, ink, &day);
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(60));

    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = fit.len(width);
    let font = text(fit.size(25.0));
    let mut add = |words: &str, color: Color32| job.append(words, 0.0, egui::TextFormat::simple(font.clone(), color));
    add(&format!("{name}'s face is by the Windows clock. "), kit::pal::text());
    add("An amber dot", kit::pal::amber());
    add(&format!(" on it means an update is waiting.\nCan't see it? Click the ^ arrow by the clock, then drag {name} out."), kit::pal::text());
    let said = job.text.clone();
    let galley = painter.layout_job(job);
    let below = top + 106.0;
    let tall = galley.size().y / fit.k;
    let at = fit.pos(x, below);
    ui.interact(Rect::from_min_size(at, galley.size()), ui.scope_id().with("clock-words"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    painter.galley(at, galley, kit::pal::text());
    below + tall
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
            let top = paragraph(ui, fit, x, words_at, width, 25.0, kit::pal::text(), &words) + 16.0;
            if violet(ui, fit, Rect::from_min_size(pos2(x, top), vec2(190.0, 58.0)), "Show me") {
                settings.update(|s| s.buddy.reroll = Some(Reroll { offer, done: false }));
                ui.ctx().request_repaint();
            }
            top + 58.0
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
