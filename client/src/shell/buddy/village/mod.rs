//! Home's village: the player's igloo, their buddy and what is theirs
//! (`yard`), the friends around them (`friends`, who has which plot: `order`),
//! and what the group builds (`sites`), all on the ground of `banada_ui::scene`.

pub mod arrange;
mod friends;
pub mod order;
mod sites;
mod yard;

use crate::services::place_sounds;
use banada_ui::tip::Tip as _;
use std::time::Duration;

use banada_core::{song::Song, village::{Decor, Goal, Project}};
use banada_ui::{
    self as kit,
    scene::{self, spots::Spot, Alive, Backdrop, Built, Dusting, Growth, Layout, Stage},
    sticker::Sticker, wares,
    Item,
};
use eframe::egui::{self, vec2, Rect};

use super::{
    at_home::{AtDoor, Stand},
    lineup, village_row, BuddyUi, Opened,
};
use crate::{
    games::{save::IglooSave, yard as rules},
    services::{
        friends::{Friends, Sent},
        pc,
        settings::SettingsStore,
        stall::Shelf,
        weather,
        village::{Burst, BURST_SECS},
    },
    shell::{games as games_ui, Nav, Page},
};

/// What the village keeps between frames.
#[derive(Default)]
pub struct View {
    backdrop: Backdrop,
    alive: Alive,
    /// The snow on the player's own buddy.
    dusting: Dusting,
}

impl View {
    /// The ground last asked for has been made.
    pub fn ready(&self) -> bool {
        self.backdrop.ready()
    }
}

/// What it is shown from.
pub struct Seen<'a> {
    pub igloo: &'a IglooSave,
    pub owner: &'a str,
    pub friends: &'a Friends,
    pub stall: &'a Shelf,
    /// What plays here, for the player's own card.
    pub song: Option<Song>,
    /// Somebody is playing music: the village's bandstand.
    pub playing: bool,
    /// A firework going off over the village.
    pub burst: Option<Burst>,
}

/// What Mr. Walrus says of the village's lantern.
const WHO_HUNG_IT: &str = "No idea who hung that. I do know it stays lit. Don't ask how I know.";

/// What Home writes over the village: each tells where it is by this name.
pub const WORDS: [&str; 3] = ["home heading", "home news", "home arrange button"];

/// Note where one of `WORDS` is.
pub fn keep_clear(ui: &egui::Ui, what: &'static str, rect: Rect) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(what), rect));
}

fn who_hung_it(ui: &egui::Ui, lamp: Rect) {
    let response = ui.interact(lamp, ui.scope_id().with("lantern"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Lantern"));
    response.note_on_click(kit::pal::amber(), "Mr. Walrus", WHO_HUNG_IT, kit::walrus::font(13.0), kit::walrus::ink());
}

/// Who has which plot, with the list of them brought up to date.
pub fn plots(settings: &mut SettingsStore, friends: &Friends) -> order::Plots {
    let others: Vec<(&str, bool)> = friends.others().iter().map(|f| (f.key.as_str(), f.here)).collect();
    let mut kept = settings.get().village_plots.clone();
    let numbers = order::settle(&mut kept, &others, friends.lineup(), &crate::services::local_date());
    if kept != settings.get().village_plots {
        settings.update(|s| s.village_plots = kept);
    }
    order::arrange(&numbers)
}

/// The sender of the firework going off, by their buddy's name.
pub fn firework_from(seen: &Seen, me: &str, my_buddy: &str) -> Option<String> {
    let by = &seen.burst.as_ref()?.by;
    if by == me {
        return Some(my_buddy.to_owned());
    }
    seen.friends.others().iter().find(|f| f.key == *by).map(|f| f.card.name.clone())
}

fn names_id() -> egui::Id {
    egui::Id::unique("village-names")
}

/// How far down the words over the village may go, between `across`, before
/// they run onto a friend's name; as the village was last drawn.
pub fn names_under(ctx: &egui::Context, across: std::ops::RangeInclusive<f32>) -> f32 {
    let names: Vec<Rect> = ctx.data(|d| d.get_temp(names_id())).unwrap_or_default();
    let under = names.iter().filter(|r| r.right() > *across.start() && r.left() < *across.end());
    under.map(Rect::top).fold(f32::INFINITY, f32::min)
}

/// The village laid out by `layout`, with its clicks.
///
/// `picture`: a picture of it alone, for the reveal: nothing answers, the
/// player's own buddy isn't in it, and no name is put over these.
pub fn show(ui: &mut egui::Ui, buddy: &mut BuddyUi, settings: &mut SettingsStore, seen: &Seen, plots: &order::Plots, layout: &Layout, picture: Option<&[Rect]>) -> Option<Nav> {
    let mut view = std::mem::take(&mut buddy.village);
    let moves = buddy.moves();
    let time = village_row::clock(ui, moves);
    let now = crate::shell::now_secs();
    let today = crate::services::local_date();
    let (igloo, village) = (seen.igloo, &seen.igloo.village);
    let others = seen.friends.others();
    let awake = lineup::anyone_here(others);
    let goal = seen.friends.site().goal();
    let can_go = Opened::of(&settings.get().buddy).has(Page::SnowMarket);
    let waving = |visit: &str| -> Option<Sent> { seen.friends.waving(visit) };
    let crowned = |key: &str| seen.friends.crowned(key);
    let door = AtDoor { igloo, owner: seen.owner, awake, waving: &waving, crowned: &crowned };

    // The buddy first: what it does decides what else is shown.
    let pal = layout.to_screen(scene::PAL.group, scene::PAL.x, scene::PAL.y);
    let stand = Stand::of(pal, scene::PAL.width * layout.per_unit(scene::PAL.y));
    let moment = picture.is_none().then(|| buddy.at_home(ui, settings, &door, stand));

    let wake = ui.ctx().clone();
    let you = lineup::you(settings.get(), igloo, seen.friends.rides(), || pc::card(move || wake.request_repaint()), seen.song.clone(), now);
    let talk = buddy.talk.clone();
    let crowns = (seen.friends.crown(), seen.friends.tusk(), seen.friends.night_crown());
    let places = lineup::people(you.as_ref(), others, village, seen.friends.site(), crowns, &talk, now);
    let first = usize::from(you.is_some());

    let residents = settings.get().buddy.residents.clone();
    let things = games_ui::stall_on_hand(seen.stall);
    let standing = rules::standing(igloo, &things);
    // Arrange's own state, for as long as this frame takes it.
    let mut arranging = if picture.is_none() { buddy.arranging.take() } else { None };
    let held = arranging.as_ref().and_then(|a| a.held().cloned());
    let yard = yard::Yard {
        igloo,
        stall: seen.stall,
        standing: &standing,
        held: held.as_ref(),
        residents: &residents,
        glow: super::of(settings.get()).buddy.glow,
        time,
        moves,
    };
    scene::set_scenery(village.scenery);
    let built = Built {
        growth: match village.built.len() {
            0 => Growth::Start,
            n if n >= Project::ALL.len() => Growth::Full,
            _ => Growth::Half,
        },
        pond: standing.iter().any(|(_, at)| matches!(at, Spot::FishingHole | Spot::IceRink)),
        moon: village.uses(Decor::Moon),
        harbour_path: village.raised.contains(&Goal::Harbour) || goal.is_some_and(|g| g.0 == Goal::Harbour),
    };
    // Potato, a picture for the reveal and Arrange keep the village as it was.
    let lively = picture.is_none() && arranging.is_none() && kit::smooth::graphics() != kit::smooth::Graphics::Potato;
    let frame = if lively {
        let pointer = ui.input(|i| i.pointer.latest_pos()).filter(|p| layout.scene.contains(*p));
        let air = weather::air(ui.ctx(), settings.get().weather_town.as_ref());
        view.alive.frame(layout, air, time, pointer)
    } else {
        Default::default()
    };
    let shift = |at: egui::Pos2| at + frame.depth.at(at.y);
    view.backdrop.paint_alive(ui.painter(), layout, built, if awake { 1.0 } else { 0.35 }, &frame);
    // By day the sky is the sun's.
    if frame.air.day != scene::Daytime::Day {
        moon(ui, layout, igloo, frame.depth.at(layout.scene.top()), time);
    }

    let (swing, swinging) = sites::bell(seen.friends.came_at());
    let painter = ui.painter().clone();
    let mut stage = Stage::new(layout);
    stage.time = time;
    stage.live(frame);
    stage.clear = picture.map_or_else(Vec::new, <[Rect]>::to_vec);
    let raising = sites::add(&mut stage, village, seen.friends.site(), swing, goal);
    let mut in_village = Vec::new();
    let mut igloos = Vec::new();
    // The one lantern: at the igloo of whoever it waits for, else on the square.
    let friends: Vec<(&str, bool)> = others.iter().map(|f| (f.key.as_str(), f.here)).collect();
    let holder = order::lantern(&settings.get().village_plots, &friends, &today);
    let at_plot = holder.and_then(|friend| {
        let &(plot, _) = plots.drawn.iter().find(|p| p.1 == friend)?;
        let plot = layout.plots.get(plot).copied()?;
        Some((friend, plot))
    });
    let lamp = match at_plot {
        Some((_, plot)) => stage.lantern(plot.buddy, (plot.buddy.x - plot.igloo.x).signum()),
        None => stage.lantern(scene::LANTERN, 1.0),
    };
    let back = holder.filter(|&i| {
        let kept = settings.get().village_plots.iter().find(|p| p.key == others[i].key);
        kept.is_some_and(|p| p.back == today)
    });
    for &(plot, friend) in &plots.drawn {
        let Some(plot) = layout.plots.get(plot).copied() else { continue };
        let kept = settings.get().village_plots.iter().find(|p| p.key == others[friend].key);
        let away = order::away_words(kept.map_or("", |p| &p.here), &today);
        let who = first + friend;
        in_village.push(friends::add(ui, &mut stage, &painter, who, &places[who], plot, &away, back == Some(friend), moves));
        igloos.push(layout.rect(plot.igloo, vec2(84.0, 44.0)));
    }
    let rest: Vec<usize> = plots.rest.iter().map(|f| first + f).collect();
    let more = layout.plots.last().filter(|_| !rest.is_empty()).map(|plot| friends::add_more(&mut stage, *plot, rest.len()));
    yard.paths(&mut stage, &igloos);
    stage.home(awake);
    if let Some(arranging) = &arranging {
        arrange::ground(&mut stage, arranging, &yard, &things, ui.input(|i| i.pointer.interact_pos()));
    }
    yard.add(&mut stage);
    let foot = moment.as_ref().map_or(pal, |m| m.now().0);
    if let Some(moment) = &moment {
        let (x, up) = moment.along();
        place_sounds::home(ui.ctx(), igloo.uses(Item::Campfire), x, up);
        // Off at its spot it stands in the snow; anything else shakes it off.
        let away = moment.now().0.distance(pal) >= 2.0;
        let mut dust = view.dusting.frame(&frame, away || moment.stirring());
        if away {
            // What flies off does so where it stood.
            dust.lying = 0.0;
        }
        stage.stand_buddy(moment.dressed, scene::PAL, moment.now().1, dust, !moment.lies(), |painter, _| moment.paint(painter));
    }
    if let Some(me) = places.first().filter(|_| first == 1) {
        let name = stage.home_name(igloo.uses(Item::PaperStar));
        let line = home_line(me, &settings.get().buddy.name, awake, igloo.uses(Item::Campfire));
        in_village.push(friends::add_you(&mut stage, &painter, 0, me, name, line));
    }
    let home = stage.home_rect();
    let placed = stage.paint(&painter);
    ui.ctx().data_mut(|d| d.insert_temp(names_id(), friends::names(&in_village, &placed)));

    if village.built(Project::GreatSpruce) {
        let at = scene::project(Project::GreatSpruce);
        let tree = layout.rect(at, scene::project_sticker(Project::GreatSpruce).size());
        friends::baubles(&painter, tree.translate(frame.depth.at(tree.bottom())), &places);
    }
    let bandstand = seen.playing && village.built(Project::Bandstand);
    if bandstand {
        sites::bandstand_notes(&painter, layout, time);
    }
    let (lantern, sparkler, cocoa) = yard::once(places.first().filter(|_| first == 1));
    yard.front(&painter, layout, shift(foot), stand.k, lantern, sparkler && moment.is_some(), cocoa);
    // A burst also plays while the window isn't focused; with movement off it
    // stands still until its time is up.
    if let Some(burst) = &seen.burst {
        let sky = Rect::from_center_size(layout.scene.center_top() + vec2(0.0, layout.scene.height() * 0.16), vec2(300.0, 200.0) * (layout.scale * 1.6).max(0.5));
        village_row::paint_burst(&painter, sky, burst.since, moves.then(|| ui.input(|i| i.time)));
        let next = if moves { village_row::FRAME } else { f64::from((BURST_SECS - burst.since).max(0.1)) };
        ui.ctx().request_repaint_after(Duration::from_secs_f64(next));
    }

    // What is clicked: the group's sites, the friends, then the player's own.
    // While arranging, only the yard answers.
    let still = arranging.is_none() && picture.is_none();
    let mut nav = if picture.is_none() { sites::after(ui, raising, &placed, can_go && still) } else { None };
    // What the buddy's words must not cover: the names, the friends, the page's
    // sign, and the words and button the page puts over the village.
    let mut signs = friends::kept_clear(&in_village, &placed);
    signs.push(layout.sign());
    signs.extend(ui.data(|d| WORDS.map(|what| d.get_temp::<Rect>(egui::Id::unique(what)))).into_iter().flatten());
    let mut clicked = friends::after(ui, in_village, &places, &placed, still);
    if still {
        who_hung_it(ui, lamp.translate(frame.depth.at(lamp.center().y)));
        yard.name_older(ui, layout);
    }
    if let Some(more) = more.filter(|_| still) {
        clicked = friends::more(ui, more, &rest, &places, &placed).or(clicked);
    }
    // The shell draws the card, over whichever page asks.
    if let Some(key) = clicked {
        lineup::ask_card(ui.ctx(), &key);
    }

    // What moves by itself is drawn again while somebody looks.
    if time.is_some() {
        let smoke = others.iter().any(|f| f.here);
        if swinging || bandstand || smoke || yard.moving() {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(village_row::FRAME));
        }
        if let Some(wait) = yard.next_wave() {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
    }

    // Snow, sparks and a view on its way want the next frame.
    if frame.moving() {
        kit::smooth::next(ui.ctx());
        if kit::smooth::drawn(ui.ctx()) {
            crate::services::log::info("Home is slow on this PC: Medium now goes without the light and shadows");
        }
    }

    let Some(moment) = moment else {
        buddy.village = view;
        return None;
    };
    // Ellie Mae's rounds are on the clear snow left of the bear's door; with
    // things set out before her she keeps behind them, by the bear's side.
    let taken = standing.iter().any(|(_, at)| matches!(at, Spot::Sled | Spot::Chair | Spot::Campfire));
    let (x, y) = if taken { (262.0, 1095.0) } else { (435.0, 1112.0) };
    let rounds = layout.to_screen(scene::Group::Yard, x, y);
    let k = stand.k * 0.62;
    // Her rounds begin 40 units in from the left of her own stage.
    let keeper = Stand { foot: shift(egui::pos2(rounds.x + k * (524.0 - 40.0), rounds.y)), k };
    let igloo_box = banada_ui::buddy::igloo_box(home);
    match &mut arranging {
        Some(arranging) => nav = arrange::show(ui, arranging, &yard, &things, layout, &placed, can_go).or(nav),
        None => nav = buddy.after_home(ui, settings, &door, moment, keeper, layout.scene, &signs, igloo_box).or(nav),
    }
    buddy.arranging = arranging;
    buddy.village = view;
    nav
}

/// The line under "Your place".
fn home_line(me: &lineup::Place, buddy: &str, awake: bool, fire: bool) -> String {
    if let Some(cocoa) = lineup::cocoa_line(&me.cocoa) {
        return cocoa;
    }
    match (&me.song, awake, fire) {
        (Some(song), ..) => format!("Listening to {}", song.title),
        (None, true, true) => format!("{buddy} has the fire going"),
        (None, true, false) => format!("{buddy} is up and about"),
        (None, false, _) => format!("{buddy} is at home"),
    }
}

/// The moon that was bought, where the sky's own light for it is, in its finish.
fn moon(ui: &egui::Ui, layout: &Layout, igloo: &IglooSave, by: egui::Vec2, time: Option<f64>) {
    if !igloo.village.uses(Decor::Moon) {
        return;
    }
    let middle = layout.scene.min + by + scene::moon(layout).to_vec2() * layout.scale;
    let coat = crate::games::finishes::shown(&igloo.finishes, crate::games::finishes::Thing::Decor(Decor::Moon));
    kit::finish::paint(ui.painter(), coat, time, |painter| wares::paint_around(painter, Sticker::Moon, middle, 104.0 * layout.scale, 1.0));
}
