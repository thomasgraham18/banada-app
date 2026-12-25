//! The page, drawn on a sheet (`kit::fit`): the pack's sign, its island (built
//! as far as the download is, with the friends who play standing on it), the
//! one button, and what there is to know about the pack at its side. The
//! questions open over it (`ask`). It only asks for `Action`s.
//!
//! Sizes are units: the approved drawing's, times 1.5.

use banada_ui::tip::Tip as _;
use std::time::Duration;

use banada_core::{
    buddy::{Doing, Friend},
    minecraft::MinecraftInfo,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::{
        parts::{self, Care, Fact, Glyph, Sign},
        Arrangement, Button, Fit, Part, Sheet, Under,
    },
    human_size,
    island::{self, Isle, Kind, Spot, Thing},
    mono_bold, pal,
    sprite::{Play, Pose},
    sticker::{self, Sticker},
    text, text_medium, text_strong, Theme,
};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Painter, Rect, Sense, Shape, Stroke, StrokeKind};

use super::{server_of, servers, setting_parts, sign, Action, Installed, Job, List, Minecraft, Pack, PRISM_TASK};
use crate::{
    features::{Cx, SignState},
    services::island_sounds,
    shell::buddy::{self, lineup},
};

/// What the page remembers for itself.
#[derive(Default)]
pub struct Show {
    isle: Isle,
    /// Whether the game ran when last looked.
    in_game: Option<bool>,
    /// When it started under the player's eyes: their buddy runs in.
    came: Option<f64>,
    /// The player's buddy is on the island.
    pub buddy_out: bool,
}

/// Friends on the island at the most.
const MOST: usize = 5;

/// Who stands on the island besides the player.
#[derive(Debug, Default, PartialEq)]
pub struct Crowd<'a> {
    pub friends: Vec<&'a Friend>,
    /// Others on the server, whom only its count knows.
    pub more: u32,
}

/// `joins`: the pack has a server. `in_game`: the player's own game runs, so
/// the server's count has them in it.
pub fn crowd<'a>(friends: &'a [Friend], server: Option<servers::State>, joins: bool, in_game: bool) -> Crowd<'a> {
    if !joins {
        return Crowd::default();
    }
    let friends: Vec<&Friend> = friends.iter().filter(|f| f.status == Some(Doing::Playing)).take(MOST).collect();
    let more = match server {
        Some(servers::State::Online(on)) => on.players.saturating_sub(friends.len() as u32 + u32::from(in_game)),
        _ => 0,
    };
    Crowd { friends, more }
}

const fn spot(x: usize, y: usize, w: f32, h: f32) -> Spot {
    Spot::new(x, y, w, h).from(0.96)
}

/// Where friends stand, in the order they take their places.
const SPOTS: [Spot; MOST] = [spot(5, 1, 118.0, 128.0), spot(1, 4, 100.0, 124.0), spot(2, 7, 100.0, 118.0), spot(2, 2, 100.0, 118.0), spot(5, 5, 96.0, 112.0)];
const SNOWMAN: Spot = spot(6, 4, 80.0, 96.0).low(8.0);
const ME: Spot = Spot::new(4, 6, 132.0, 120.0);

/// The trees, the flag and the fire, all of blocks: their pictures were drawn
/// for this island.
fn scenery(awake: bool) -> impl Iterator<Item = (Sticker, Thing)> {
    let thing = |who: &str, spot, gives| Thing { who: who.to_owned(), spot, gives };
    [
        (Sticker::BlockGreatSpruce, thing("great spruce", Spot::new(3, 0, 100.0, 140.0).low(5.0).from(0.55), Some(Kind::Wood))),
        (Sticker::BlockSpruce, thing("spruce", Spot::new(0, 3, 100.0, 112.0).low(5.0).from(0.6), Some(Kind::Wood))),
        (Sticker::BlockFlag, thing("flag", Spot::new(0, 5, 40.0, 80.0).low(5.0).from(0.7), None)),
    ]
    .into_iter()
    .chain(awake.then(|| (Sticker::BlockFireA, thing("fire", Spot::new(3, 3, 60.0, 56.0).low(6.0).from(0.9), Some(Kind::Lamp)))))
}

/// How the big button's place stands.
enum Press {
    /// Words only: loading, or nothing to press.
    Say(Vec<(String, Color32)>),
    Retry(String),
    Working { words: String, share: Option<f32>, left: Option<Duration>, then: Option<bool>, cancel: Option<u64>, status: String },
    Playing,
    Buttons(Buttons),
}

struct Buttons {
    /// The big one's words and the line under them.
    big: (&'static str, String),
    /// "Play the old one".
    old: Option<String>,
    enabled: bool,
    /// Comes with Prism: said, with the way to point at one.
    with_prism: bool,
}

/// Everything the page shows of the chosen pack.
struct Seen<'a> {
    i: Option<usize>,
    pack: Option<&'a Pack>,
    press: Press,
    /// Under the button: how the last thing went.
    said: Vec<(String, Color32)>,
    /// How much of the island stands.
    share: f32,
    awake: bool,
    state: Option<(String, Color32)>,
    crowd: Crowd<'a>,
    /// The player's buddy is on the island, and in the game.
    me: Option<Dressed>,
    playing: bool,
}

fn info(pack: &Pack) -> Option<&MinecraftInfo> {
    pack.info.as_ref().ok()
}

fn about_minutes(left: Duration) -> String {
    match left.as_secs() {
        0..=20 => "Nearly there".into(),
        s => format!("About {} min left", s.div_ceil(60)),
    }
}

fn look<'a>(mc: &'a Minecraft, cx: &'a Cx) -> Seen<'a> {
    let i = mc.shown();
    let pack = i.and_then(|i| mc.pack(i));
    let settings = cx.settings.get();
    let playing = pack.is_some_and(|p| mc.games.since(&p.folder()).is_some());
    let server = pack.and_then(server_of);
    let server_state = server.and_then(|s| mc.servers.get(s));
    let awake = server_state != Some(servers::State::Offline);
    let state = match (pack, server) {
        (Some(p), None) if p.info.is_ok() => Some(("Played on your own".to_owned(), pal::muted())),
        _ => server_state.map(|s| (s.text(), if awake { pal::mint() } else { pal::amber() })),
    };
    let crowd = crowd(cx.friends, server_state, server.is_some(), playing);
    let mut said = Vec::new();
    for message in [&mc.message].into_iter().flatten() {
        said.push((message.clone(), pal::amber()));
    }
    let ids = pack.map(|p| p.entry.id.as_str()).into_iter().chain([PRISM_TASK]);
    for id in ids {
        if let Some(problem) = mc.failed.get(id) {
            said.push((problem.clone(), pal::amber()));
        } else if let Some(done) = mc.done.get(id) {
            said.push((done.clone(), pal::mint()));
        }
    }
    let (press, share) = press(mc, cx, i, playing, awake, &mut said);
    let away = playing || matches!(press, Press::Working { .. } | Press::Retry(_)) || pack.is_some_and(|p| p.installed == Installed::No);
    let me = (away && buddy::has_buddy(settings)).then(|| buddy::of(settings));
    Seen { i, pack, press, said, share, awake, state, crowd, me, playing }
}

/// The button's place, and how much of the island stands meanwhile.
fn press(mc: &Minecraft, cx: &Cx, i: Option<usize>, playing: bool, awake: bool, said: &mut Vec<(String, Color32)>) -> (Press, f32) {
    let pack = i.and_then(|i| mc.pack(i));
    let (Some(i), Some(pack)) = (i, pack) else {
        let press = match &mc.list {
            List::Loading => Press::Say(vec![("Loading the Minecraft packs…".into(), pal::muted())]),
            List::Failed(message) => Press::Retry(message.clone()),
            List::Loaded(_) => Press::Say(vec![("No Minecraft packs yet.".into(), pal::muted())]),
        };
        return (press, 0.02);
    };
    let id = pack.entry.id.as_str();
    let whole = matches!(pack.installed, Installed::Yes { complete: true, .. });
    let chain = mc.pressed.as_ref().filter(|(held, _)| held == id).map(|(_, c)| c);
    let failed = chain.and_then(|c| c.failed.clone());
    let running = mc.running.iter().find(|r| r.pack == id);
    let getting = mc.running.iter().find(|r| r.job == Job::GetPrism);
    let checking = mc.checking.as_ref().is_some_and(|c| c.pack == id);
    let asking = mc.ask_close.as_ref().is_some_and(|a| a.pack == id) || mc.choice.as_ref().is_some_and(|c| c.pack == id);
    let working = !asking && (running.is_some() || getting.is_some() || checking || chain.is_some_and(|c| c.failed.is_none()));
    let meter = mc.meter.as_ref().filter(|_| mc.sign_pack().is_some_and(|s| s == i));
    let built = |share: Option<f32>, rest: f32| if whole { 1.0 } else { share.unwrap_or(rest) };
    if working {
        let facts = mc.facts_of(i);
        let (words, share, left) = match sign::state(&facts, chain, meter) {
            SignState::Working { words, share, left } => (words, share, left),
            _ => ("Getting ready".into(), None, None),
        };
        let task = running.or(getting).and_then(|r| cx.tasks.get(r.task));
        let share = share.or_else(|| task.and_then(|t| t.fraction));
        let press = Press::Working {
            words,
            share,
            left,
            then: chain.map(|c| c.start),
            cancel: task.filter(|t| t.cancellable).map(|t| t.id),
            status: task.map(|t| t.status.clone()).unwrap_or_default(),
        };
        return (press, built(share, 0.02));
    }
    if playing {
        return (Press::Playing, 1.0);
    }
    let prism = mc.prism.is_some();
    let server = server_of(pack);
    let size = if pack.bytes > 0 { format!("{}, ", human_size(pack.bytes)) } else { String::new() };
    let rest = match pack.installed {
        Installed::No => 0.02,
        _ => 0.5,
    };
    if let Some(why) = failed {
        // The page's own message says more than the sign's few words. With
        // something to play, the buttons stay and it stands under them.
        let full = mc.failed.get(id).or_else(|| mc.failed.get(PRISM_TASK));
        if !whole || full.is_none() {
            said.retain(|s| Some(&s.0) != full);
            return (Press::Retry(full.cloned().unwrap_or(why)), built(meter.and_then(sign::Meter::share), 0.3));
        }
    }
    if let Err(why) = &pack.info {
        said.insert(0, (why.clone(), pal::amber()));
        return (Press::Say(Vec::new()), built(None, rest));
    }
    let free = !asking && mc.loader.is_none();
    let mut buttons = Buttons { big: ("Play", String::new()), old: None, enabled: free, with_prism: false };
    match &pack.installed {
        Installed::No => {
            buttons.big = ("Get it and play", format!("{size}then it starts by itself"));
            buttons.with_prism = !prism && mc.looked;
        }
        Installed::Yes { complete: false, .. } => {
            said.insert(0, ("The install didn't finish.".into(), pal::amber()));
            buttons.big = ("Install again", "and play".into());
        }
        Installed::Damaged => {
            said.insert(0, ("Banada's record of this install can't be read. Installing again puts things right.".into(), pal::amber()));
            buttons.big = ("Install again", "and play".into());
        }
        Installed::Yes { version, .. } if pack.update_available() => {
            let get = pack.changes.as_ref().map(|c| format!("{} to download", human_size(c.bytes))).unwrap_or_default();
            buttons.big = ("Update and play", get);
            buttons.old = prism.then(|| version.clone());
        }
        Installed::Yes { .. } => {
            buttons.big = if !prism {
                buttons.with_prism = mc.looked;
                ("Play", "gets Prism Launcher first".into())
            } else {
                let how = match server {
                    Some(_) if !awake => "the game opens, the server isn't up",
                    Some(_) => "joins your friends",
                    None => "starts right away",
                };
                ("Play", how.into())
            };
        }
    }
    (Press::Buttons(buttons), if whole { 1.0 } else { rest })
}

/// The night sky and the sea behind the page, in the drawing's 1920 by 1080,
/// covering `place` from its foot.
pub fn sky(painter: &Painter, place: Rect) {
    if kit::theme() != Theme::Igloo {
        return;
    }
    let painter = painter.with_clip_rect(place.intersect(painter.clip_rect()));
    let k = (place.width() / 1920.0).max(place.height() / 1080.0);
    let at = |x: f32, y: f32| pos2(place.center().x + (x - 960.0) * k, place.bottom() + (y - 1080.0) * k);
    let rgb = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let shade = |from: f32, to: f32, top: u32, bottom: u32| {
        let mut mesh = egui::Mesh::default();
        for (y, color) in [(from, rgb(top)), (to, rgb(bottom))] {
            mesh.colored_vertex(at(-40.0, y), color);
            mesh.colored_vertex(at(1960.0, y), color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(Shape::mesh(mesh));
    };
    painter.rect_filled(place, 0.0, rgb(0x06_0a1d));
    shade(0.0, 384.0, 0x06_0a1d, 0x0d_1538);
    shade(384.0, 640.0, 0x0d_1538, 0x14_1f4f);
    shade(640.0, 1080.0, 0x15_225a, 0x0a_1133);
    // The mountains: each summit and its two feet, then the snow on two.
    let (hill, ridge) = (rgb(0x11_1b47), rgb(0x24_337a));
    let peaks = [[-20.0, 640.0, 190.0, 520.0, 400.0, 640.0], [260.0, 640.0, 520.0, 470.0, 800.0, 640.0], [700.0, 640.0, 900.0, 540.0, 1130.0, 640.0], [1080.0, 640.0, 1290.0, 530.0, 1520.0, 640.0], [1400.0, 640.0, 1660.0, 480.0, 1960.0, 640.0]];
    for [a, b, c, d, e, f] in peaks {
        painter.add(Shape::convex_polygon(vec![at(a, b), at(c, d), at(e, f)], hill, Stroke::NONE));
        painter.add(Shape::line(vec![at(a, b), at(c, d), at(e, f)], Stroke::new(2.0 * k, ridge)));
    }
    for [x, y] in [[520.0, 470.0], [1660.0, 480.0]] {
        painter.add(Shape::convex_polygon(vec![at(x, y), at(x + 42.0, y + 27.0), at(x - 4.0, y + 36.0), at(x - 50.0, y + 34.0)], ridge, Stroke::NONE));
    }
    for i in 0..70_u32 {
        let (x, y) = (((i * 379) % 1920) as f32, ((i * 197) % 460) as f32);
        // None behind the small words on the right, where they look like dirt.
        if x > 1400.0 && y > 100.0 {
            continue;
        }
        let color = if i % 4 != 0 { rgb(0xcf_e0ff) } else { rgb(0x7f_f0ff) };
        let size = if i % 5 != 0 { 1.3 } else { 2.2 };
        painter.circle_filled(at(x, y), size * k, color.gamma_multiply(0.7));
    }
    let light = rgb(0x7f_f0ff);
    painter.line_segment([at(-40.0, 640.0), at(1960.0, 640.0)], Stroke::new(2.0 * k, light.gamma_multiply(0.45)));
    for i in 0..34_u32 {
        let (x, y) = (((i * 283) % 1900) as f32, (664 + (i * 71) % 400) as f32);
        let wide = (40 + (i * 37) % 90) as f32;
        painter.line_segment([at(x, y), at(x + wide, y)], Stroke::new(2.5 * k, light.gamma_multiply(0.1 + (i % 4) as f32 * 0.05)));
    }
}

/// Wrapped words from `y` down, `align` about `x`. Returns how tall they are.
#[allow(clippy::too_many_arguments)]
fn para(painter: &Painter, fit: Fit, x: f32, y: f32, width: f32, align: Align, of: fn(f32) -> egui::FontId, size: f32, color: Color32, words: &str) -> f32 {
    let mut job = kit::spaced_job(words, fit.font(of, size), color, 0.0);
    job.halign = align;
    job.wrap.max_width = fit.len(width);
    job.wrap.max_rows = 6;
    let galley = painter.layout_job(job);
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(x, y), galley, color);
    tall
}

/// A column's small heading, with `side` at its right. Returns the y under it.
fn heading(painter: &Painter, fit: Fit, x: f32, y: f32, width: f32, words: &str, side: &str) -> f32 {
    let right = if side.is_empty() {
        x + width
    } else {
        let shown = fit.words(painter, x + width, y + 16.0, Align::Max, text_medium, 24.0, 0.0, pal::muted(), width / 2.0, side);
        x + width - shown.width() / fit.k - 18.0
    };
    fit.words(painter, x, y + 16.0, Align::Min, mono_bold, 25.0, 0.1, pal::cyan(), right - x, &words.to_uppercase());
    y + 50.0
}

/// Words that are pressed, with a drawing before them; `x` is their left,
/// middle or right by `align`. Returns where they went and whether pressed.
#[allow(clippy::too_many_arguments)]
fn link(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, align: Align, size: f32, glyph: Option<Glyph>, words: &str) -> (Rect, bool) {
    let painter = ui.painter().clone();
    let galley = painter.layout_no_wrap(words.to_owned(), fit.font(text_medium, size), pal::cyan());
    let icon = if glyph.is_some() { fit.len(42.0) } else { 0.0 };
    let total = vec2(icon + galley.size().x, galley.size().y.max(fit.len(40.0)));
    let rect = Align2([align, Align::Center]).anchor_size(fit.pos(x, y), total);
    let response = ui.interact(rect, ui.scope_id().with(("mc-link", words)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let over = response.hovered() || response.has_focus();
    let color = if over { Color32::WHITE } else { pal::cyan() };
    let color = if kit::look().light { kit::accent() } else { color };
    if let Some(glyph) = glyph {
        glyph.paint(&painter, fit, pos2(rect.left() + fit.len(16.0), rect.center().y), 31.0, color);
    }
    let text_at = pos2(rect.left() + icon, rect.center().y - galley.size().y / 2.0);
    if over {
        painter.hline(text_at.x..=rect.right(), text_at.y + galley.size().y, Stroke::new(1.0, color));
    }
    painter.galley_with_override_text_color(text_at, galley, color);
    (rect, response.on_hover_cursor(CursorIcon::PointingHand).clicked())
}

pub fn draw(mc: &Minecraft, show: &mut Show, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
    let sheet = Fit::page(ui);
    let Sheet { fit, size, arrangement, shown, .. } = sheet;
    let seen = look(mc, cx);
    if seen.playing && show.in_game == Some(false) {
        show.came = Some(ui.input(|i| i.time));
    }
    show.in_game = Some(seen.playing);
    show.buddy_out = seen.me.is_some();
    let wide = size.x;
    let full = arrangement == Arrangement::Full;
    header(ui, fit, wide, &seen, mc.loader.is_none(), action);
    const HEAD: f32 = 110.0;
    const SIDE: f32 = 600.0;
    // The drawing leaves a little room under the page.
    // In a low window the island gives way, so that the button always shows.
    let foot = size.y.min(shown.max(820.0)) - 30.0;
    let bottom = if full && wide > 3150.0 {
        // Very wide: the island in the middle, a column at each side.
        let gap = 105.0;
        let top = HEAD + 90.0;
        hero(show, ui, fit, Rect::from_min_max(pos2(SIDE + gap, HEAD), pos2(wide - SIDE - gap, foot)), &seen, false, action);
        news(mc, ui, fit, 0.0, top, SIDE, &seen, action);
        let x = wide - SIDE;
        let y = facts(ui, fit, x, top, SIDE, &seen);
        care(mc, ui, fit, x, y, SIDE, None, &seen, cx, action).max(foot)
    } else if full {
        let x = wide - SIDE;
        hero(show, ui, fit, Rect::from_min_max(pos2(0.0, HEAD), pos2(x - 72.0, foot)), &seen, false, action);
        let y = news(mc, ui, fit, x, HEAD + 27.0, SIDE, &seen, action);
        let y = facts(ui, fit, x, y, SIDE, &seen);
        care(mc, ui, fit, x, y, SIDE, Some(foot), &seen, cx, action).max(foot)
    } else {
        // The main thing first, a window high; the rest below it.
        let one = wide < 1200.0;
        let top = if one && wide < 900.0 { HEAD + 60.0 } else { HEAD };
        let tall = (size.y - top).max(645.0);
        hero(show, ui, fit, Rect::from_min_size(pos2(0.0, top), vec2(wide, tall)), &seen, true, action);
        let y = top + tall + 36.0;
        if one {
            let y = news(mc, ui, fit, 0.0, y, wide, &seen, action);
            let y = facts(ui, fit, 0.0, y, wide, &seen);
            care(mc, ui, fit, 0.0, y, wide, None, &seen, cx, action)
        } else {
            let side = (wide - 54.0) / 2.0;
            let left = news(mc, ui, fit, 0.0, y, side, &seen, action);
            let right = facts(ui, fit, side + 54.0, y, side, &seen);
            left.max(care(mc, ui, fit, side + 54.0, right, side, None, &seen, cx, action))
        }
    };
    let reach = vec2(ui.available_width(), fit.len(bottom) - if full { kit::space::XL } else { 0.0 });
    ui.allocate_rect(Rect::from_min_size(fit.origin, reach.max(vec2(0.0, 0.0))), Sense::hover());
    ask(mc, ui, action);
}

fn header(ui: &mut egui::Ui, fit: Fit, wide: f32, seen: &Seen, can_refresh: bool, action: &mut Option<Action>) {
    let painter = ui.painter().clone();
    let title = fit.title(&painter, 0.0, 48.0, Align::Min, 87.0, wide * 0.6, "Minecraft");
    let after = (title.right() - fit.origin.x) / fit.k + 33.0;
    // In a narrow page the state goes under the title.
    let low = wide < 900.0;
    if let Some((words, color)) = &seen.state {
        let (x, y) = if low { (6.0, 122.0) } else { (after, 56.0) };
        parts::state(&painter, fit, x, y, Align::Min, 25.5, *color, wide - x - if low { 0.0 } else { 240.0 }, words);
    }
    if can_refresh && link(ui, fit, wide, 52.0, Align::Max, 25.5, Some(Glyph::Again), "Check again").1 {
        *action = Some(Action::Refresh);
    }
}

/// The sign, the island and the button, in `place` (units).
fn hero(show: &mut Show, ui: &mut egui::Ui, fit: Fit, place: Rect, seen: &Seen, small: bool, action: &mut Option<Action>) {
    let painter = ui.painter().clone();
    let middle = place.center().x;
    let mut top = place.top();
    if let Some(pack) = seen.pack {
        let (letters, high, hang) = if small { (51.0, 90.0, 24.0) } else { (66.0, 120.0, 51.0) };
        let mut sign = Sign::new(&pack.entry.name, pal::mint(), letters);
        sign.chains = 0.18;
        let wide = sign.width(&painter, fit).max(360.0).min(place.width());
        sign.paint(&painter, fit, middle - wide / 2.0, top + hang, wide, high, hang);
        top += hang + high + 6.0;
    }
    let press_top = press_area(ui, fit, place, seen, action);
    let land = Rect::from_min_max(pos2(place.left(), top), pos2(place.right(), (press_top - 15.0).max(top + 150.0)));
    isle(show, ui, fit.rect(land.left(), land.top(), land.width(), land.height()), fit, seen);
}

/// What a thing on the island is drawn as.
enum Look {
    Scenery(Sticker),
    Snowman,
    Buddy(Dressed),
}

/// The island and everyone on it, fitted into `place` (points).
fn isle(show: &mut Show, ui: &mut egui::Ui, place: Rect, fit: Fit, seen: &Seen) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let moves = crate::services::animations_on() && kit::smooth::watched(&ctx);
    let view = island::View::fit(place);
    let painter = ui.painter().clone();
    let share = seen.share;
    show.isle.visit(ctx.cumulative_pass_nr());
    show.isle.build(share, now, moves);

    // Who and what stands where. A buddy's name is its tag; the player's is "".
    let mut all: Vec<(Look, Thing)> = scenery(seen.awake).map(|(what, thing)| (Look::Scenery(what), thing)).collect();
    let person = |look, who: String, spot| (look, Thing { who, spot, gives: None });
    all.extend(seen.crowd.friends.iter().zip(SPOTS).map(|(f, spot)| person(Look::Buddy(Dressed::from_card(&f.card)), lineup::owner(f).to_owned(), spot)));
    if seen.crowd.more > 0 && seen.awake {
        all.push(person(Look::Snowman, format!("{} more", seen.crowd.more), SNOWMAN));
    }
    all.retain(|t| share >= t.1.spot.from);
    if let Some(me) = seen.me {
        all.push(person(Look::Buddy(me), String::new(), ME));
    }
    all.sort_by_key(|t| t.1.spot.x + t.1.spot.y);
    let (looks, things): (Vec<Look>, Vec<Thing>) = all.into_iter().unzip();

    // The whole island is one thing to the pointer; which block is worked out.
    let response = ui.interact(view.rect(island::BOX).intersect(place), ui.scope_id().with("mc-island"), Sense::click_and_drag());
    // Not a button to egui: its blocks have sounds of their own, not the tap.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Dig and build on the island"));
    let pointer = ctx.input(|i| i.pointer.latest_pos()).map(|p| view.back(p));
    let mut heard = Vec::new();
    // A buddy is pressed on itself, unless a tower stands before it.
    for (n, (look, thing)) in looks.iter().zip(&things).enumerate() {
        let tower = pointer.is_some_and(|p| thing.spot.body(&show.isle.land).contains(p) && show.isle.over(p, &things) != Some(n));
        if !matches!(look, Look::Buddy(_)) || tower {
            continue;
        }
        let name = thing.who.as_str();
        let hit = view.rect(thing.spot.body(&show.isle.land));
        let buddy = ui.interact(hit, ui.scope_id().with(("mc-buddy", name)), Sense::click());
        buddy.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if name.is_empty() { "Your buddy" } else { name }));
        if buddy.clicked() || buddy.secondary_clicked() {
            show.isle.shake(name, now);
            ctx.request_repaint();
        }
        buddy.on_hover_cursor(CursorIcon::PointingHand);
    }
    let here = response.contains_pointer() || response.is_pointer_button_down_on();
    if let Some(p) = pointer.filter(|_| response.contains_pointer()) {
        for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary, egui::PointerButton::Middle] {
            if ctx.input(|i| i.pointer.button_pressed(button)) {
                heard.extend(show.isle.press(button, p, &things, now, moves));
                ctx.request_repaint();
            }
        }
    }
    let down = |right| ctx.input(|i| i.pointer.button_down(if right { egui::PointerButton::Secondary } else { egui::PointerButton::Primary }));
    let again = show.isle.hold(pointer.filter(|_| here), down, &things, now, moves);
    if again.is_some() {
        ctx.request_repaint();
    }
    heard.extend(again);
    for sound in heard {
        island_sounds::play(sound, now);
    }

    let (highs, riding) = show.isle.settle(&things, now, moves);
    let pointer = pointer.filter(|_| response.contains_pointer() || here && ctx.input(|i| i.pointer.any_down()));
    let lit = pointer.and_then(|p| show.isle.lit(p, &things));
    if pointer.is_some_and(|p| show.isle.clickable(p, &things)) {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let came = show.came.map(|at| (now - at) as f32 / 0.8).filter(|t| *t < 1.0 && moves);
    let island = &show.isle;
    island.paint(&painter, view, now, seen.awake, lit, &things, |n| {
        let (thing, high) = (&things[n], highs[n]);
        let spot = thing.spot;
        let shaken = island.shaken(&thing.who, now).filter(|_| moves);
        // Art hops when shaken; what is made of blocks bends.
        let hop = shaken.map_or(0.0, |t| {
            let up = if t < 0.6 { 46.0 * (t / 0.6 * std::f32::consts::PI).sin() } else { 14.0 * ((t - 0.6) / 0.4 * std::f32::consts::PI).sin() };
            up * view.k
        });
        spot.shadow(&painter, view, high, if matches!(looks[n], Look::Scenery(_)) { spot.w * 0.8 } else { spot.w });
        let rect = view.rect(spot.place(high));
        match &looks[n] {
            &Look::Scenery(mut what) => {
                if what == Sticker::BlockFireA && moves {
                    // Shaken, it burns faster.
                    let time = now + 0.9 * f64::from(shaken.unwrap_or(0.0));
                    what = [Sticker::BlockFireA, Sticker::BlockFireB, Sticker::BlockFireC][(time / FLICKER) as usize % 3];
                }
                let lean = shaken.map_or(0.0, |t| (t * 22.0).sin() * 0.07 * (1.0 - t));
                sticker::bent(&painter, rect.center_bottom(), view.k, what, lean);
                if thing.gives == Some(Kind::Lamp) {
                    island::halo(&painter, view, spot.ground(high) - vec2(0.0, 14.0), if shaken.is_some() { 150.0 } else { 110.0 }, 0.3);
                }
            }
            Look::Snowman => {
                let rect = sticker::fitted(rect, Sticker::Snowman, 1.0).translate(vec2(0.0, -hop));
                sticker::paint_in(&painter, rect, Sticker::Snowman, Pose::default());
            }
            Look::Buddy(d) => {
                let mine = thing.who.is_empty();
                let size = rect.height() * 1.12 * (0.8 + 0.2 * d.relative_size().min(1.0));
                let mut ground = pos2(rect.center().x, rect.bottom() - 4.0 * view.k - hop);
                // Those at the right look in.
                let mut pose = Pose { flip: !mine && spot.x > spot.y, play: moves.then_some((Play::Idle, now)), ..Pose::default() };
                if let Some(t) = shaken {
                    pose.play = Some((Play::Happy, f64::from(t) * 0.55));
                }
                if let Some(t) = came.filter(|_| mine) {
                    // Runs in from the signpost, over in an arc.
                    let (start, over) = (vec2(-420.0, 160.0), vec2(-180.0, -150.0));
                    let from = if t < 0.5 { start + (over - start) * (t * 2.0) } else { over * (2.0 - t * 2.0) };
                    ground += from * view.k;
                }
                art::paint_buddy(&painter, d, buddy::standing(d, ground, size), size, pose);
            }
        }
    });
    if let Some(p) = pointer {
        show.isle.paint_hand(&painter, view, p);
    }

    // The names, the lowest first: one that would cover another goes over it.
    let mut named: Vec<(&str, Color32, egui::Pos2)> = looks
        .iter()
        .zip(&things)
        .zip(&highs)
        // The player's own name shows once they are in.
        .filter(|((look, thing), _)| !matches!(look, Look::Scenery(_)) && (!thing.who.is_empty() || seen.playing))
        .map(|((_, thing), &high)| {
            let (words, edge) = if thing.who.is_empty() { ("You're in", pal::mint()) } else { (thing.who.as_str(), pal::cyan()) };
            (words, edge, view.pos(thing.spot.place(high).center_top()) - vec2(0.0, 4.0))
        })
        .collect();
    named.sort_by(|a, b| b.2.y.total_cmp(&a.2.y));
    let mut placed = Vec::new();
    for (words, edge, at) in named {
        let color = if edge == pal::mint() { pal::mint() } else { pal::text() };
        tag(&painter, fit, at, words, (color, edge), place, &mut placed);
    }

    if show.isle.moving() || riding || came.is_some() {
        ctx.request_repaint();
    } else if moves && looks.iter().any(|l| matches!(l, Look::Buddy(_))) {
        kit::smooth::next(&ctx);
    } else if moves && things.iter().any(|t| t.gives == Some(Kind::Lamp)) {
        ctx.request_repaint_after(Duration::from_secs_f64(FLICKER - now % FLICKER));
    }
    if let Some(wait) = show.isle.again_in(now) {
        ctx.request_repaint_after(Duration::from_secs_f64(wait));
    }
}

/// Seconds each picture of the fire shows.
const FLICKER: f64 = 0.25;

/// A name over a head: its foot at `at`, or higher than the names `placed`
/// that it would cover, and kept inside `place`.
fn tag(painter: &Painter, fit: Fit, at: egui::Pos2, words: &str, (color, edge): (Color32, Color32), place: Rect, placed: &mut Vec<Rect>) {
    let galley = kit::fit::line(painter, fit.len(240.0), 9.0, fit.font(text_medium, 24.0), 0.0, color, words);
    let size = galley.size() + fit.vec(36.0, 14.0);
    let mut rect = Rect::from_min_size(at - vec2(size.x / 2.0, size.y), size);
    rect = rect.translate(vec2((place.left() - rect.left()).max(0.0) - (rect.right() - place.right()).max(0.0), 0.0));
    while let Some(under) = placed.iter().find(|p| p.intersects(rect.expand(1.0))) {
        rect = rect.translate(vec2(0.0, under.top() - 2.0 - rect.bottom()));
    }
    placed.push(rect);
    painter.rect(rect, fit.len(15.0), kit::look().surface, Stroke::new(fit.len(2.25).max(1.0), edge), StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, color);
}

const CTA: f32 = 108.0;

/// The one button, or what stands in its place, at the foot of `place`.
/// Returns where it begins.
fn press_area(ui: &mut egui::Ui, fit: Fit, place: Rect, seen: &Seen, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let middle = place.center().x;
    let room = place.width().min(960.0);
    let say = |words: &str, color: Color32| {
        let mut job = kit::spaced_job(words, fit.font(text_medium, 25.5), color, 0.0);
        job.wrap.max_width = fit.len(room);
        job.wrap.max_rows = 6;
        painter.layout_job(job).size().y / fit.k + 9.0
    };
    let mut lines: Vec<(String, Color32)> = match &seen.press {
        Press::Say(words) => words.clone(),
        _ => Vec::new(),
    };
    lines.extend(seen.said.iter().cloned());
    // Why it stopped goes over the button that tries again.
    let over = match &seen.press {
        Press::Retry(why) => say(why, pal::amber()),
        _ => 0.0,
    };
    let under: f32 = lines.iter().map(|(w, c)| say(w, *c)).sum::<f32>() + if matches!(&seen.press, Press::Buttons(b) if b.with_prism) { 90.0 } else { 0.0 };
    let body = match &seen.press {
        Press::Say(_) => 0.0,
        Press::Retry(_) => over + CTA,
        Press::Working { .. } => 135.0,
        Press::Playing | Press::Buttons(_) => CTA,
    };
    // Room is left under the lowest of it, however much there is, so that a
    // button under its reason is never cut by the window's foot.
    let top = place.bottom() - (body + under).max(CTA) - 30.0;
    let mut y = top;
    match &seen.press {
        Press::Say(_) => {}
        Press::Retry(why) => {
            para(&painter, fit, middle, y, room, Align::Center, text_medium, 25.5, pal::amber(), why);
            y += over;
            let parts = [Part::Words("Try again")];
            let mut button = Button::lit("Try again", &parts);
            (button.size, button.spacing) = (34.5, 0.07);
            if fit.button(ui, fit.rect(middle - 225.0, y, 450.0, CTA), &button).clicked() {
                *action = Some(Action::Again);
            }
            y += CTA;
        }
        Press::Working { words, share, left, then, cancel, status } => {
            let (l, r) = (middle - room / 2.0, middle + room / 2.0);
            let percent = share.map(|s| format!("{:.0}%", s * 100.0)).unwrap_or_default();
            if !percent.is_empty() {
                fit.words(&painter, r, y + 18.0, Align::Max, mono_bold, 25.0, 0.0, pal::muted(), 100.0, &percent);
            }
            fit.words(&painter, l, y + 18.0, Align::Min, mono_bold, 25.0, 0.1, pal::cyan(), room - 120.0, &words.to_uppercase());
            let bar = fit.rect(l, y + 45.0, room, 21.0);
            fit.progress(&painter, bar, share.unwrap_or(0.0), pal::cyan());
            if !status.is_empty() {
                let over = ui.interact(bar, ui.scope_id().with("mc-bar"), Sense::hover());
                over.tip(status);
            }
            let row = y + 102.0;
            if let Some(then) = *then {
                if tick(ui, fit, l, row, "Play when it's done", then) {
                    *action = Some(Action::Then(!then));
                }
            }
            if let Some(left) = left {
                fit.words(&painter, middle + 60.0, row, Align::Center, text_medium, 25.5, 0.0, pal::muted(), room * 0.3, &about_minutes(*left));
            }
            if let Some(task) = *cancel {
                if link(ui, fit, r, row, Align::Max, 25.5, None, "Cancel").1 {
                    *action = Some(Action::Cancel(task));
                }
            }
            y += 135.0;
        }
        Press::Playing => {
            parts::state(&painter, fit, middle, y + CTA / 2.0, Align::Center, 34.5, pal::mint(), room, "Minecraft is running");
            y += CTA;
        }
        Press::Buttons(b) => {
            let big = [Part::Words(b.big.0)];
            let mut button = Button::lit(b.big.0, &big);
            (button.size, button.spacing, button.under_size, button.enabled) = (34.5, 0.07, 23.0, b.enabled);
            button.under = (!b.big.1.is_empty()).then(|| Under::Words(b.big.1.clone()));
            let old_wide = if b.old.is_some() { (room * 0.34).min(330.0) } else { 0.0 };
            let gap = if b.old.is_some() { 21.0 } else { 0.0 };
            let wide = 470.0_f32.min(room - old_wide - gap);
            let left = middle - (wide + gap + old_wide) / 2.0;
            if fit.button(ui, fit.rect(left, y, wide, CTA), &button).clicked() {
                *action = seen.i.map(Action::Press);
            }
            if let Some(version) = &b.old {
                let parts = [Part::Words("Play the old one")];
                let mut old = Button::outline("Play the old one", &parts, pal::cyan());
                (old.size, old.under_size, old.spacing, old.border) = (25.5, 23.0, 0.06, 3.0);
                old.under = Some(Under::Figures(version.clone()));
                old.enabled = b.enabled;
                if fit.button(ui, fit.rect(left + wide + gap, y, old_wide, CTA), &old).clicked() {
                    *action = seen.i.map(Action::Launch);
                }
            }
            y += CTA;
            if b.with_prism {
                let tall = para(&painter, fit, middle, y + 12.0, room, Align::Center, text_medium, 24.0, pal::text_body(), "Comes with Prism Launcher, the free launcher it runs in.");
                if link(ui, fit, middle, y + 36.0 + tall, Align::Center, 24.0, None, "I already have Prism").1 {
                    *action = Some(Action::LocatePrism);
                }
                y += 90.0;
            }
        }
    }
    y += 9.0;
    for (words, color) in &lines {
        para(&painter, fit, middle, y, room, Align::Center, text_medium, 25.5, *color, words);
        y += say(words, *color);
    }
    top
}

/// A box to tick with its words, the box's left at `x`.
fn tick(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, words: &str, on: bool) -> bool {
    let painter = ui.painter().clone();
    let said = fit.words(&painter, x + 48.0, y, Align::Min, text_medium, 25.5, 0.0, pal::text(), 330.0, words);
    let boxed = fit.rect(x, y - 16.5, 33.0, 33.0);
    painter.rect_stroke(boxed, fit.len(10.0), Stroke::new(fit.len(3.0).max(1.0), pal::cyan()), StrokeKind::Inside);
    if on {
        let at = |u: f32, v: f32| boxed.min + fit.vec(u, v);
        painter.add(Shape::line(vec![at(7.0, 17.0), at(14.0, 24.0), at(26.0, 9.0)], Stroke::new(fit.len(4.0).max(1.5), pal::cyan())));
    }
    let response = ui.interact(boxed.union(said), ui.scope_id().with(("mc-tick", words)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, words));
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The shelf of packs (with several) and what is new, from `y` down.
#[allow(clippy::too_many_arguments)]
fn news(mc: &Minecraft, ui: &mut egui::Ui, fit: Fit, x: f32, mut y: f32, width: f32, seen: &Seen, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let (Some(pack), List::Loaded(packs)) = (seen.pack, &mc.list) else { return y };
    if packs.len() > 1 {
        y = heading(&painter, fit, x, y, width, "Your packs", "");
        const PICTURES: [Sticker; 4] = [Sticker::IglooAwake, Sticker::GreatSpruce, Sticker::SnowFort, Sticker::Lighthouse];
        let columns = packs.len().min(3);
        let each = (width - 15.0 * (columns - 1) as f32) / columns as f32;
        for (n, other) in packs.iter().enumerate() {
            let at = vec2((n % columns) as f32 * (each + 15.0), (n / columns) as f32 * 201.0);
            let place = fit.rect(x + at.x, y + at.y, each, 189.0);
            let chosen = seen.i == Some(n);
            let name = &other.entry.name;
            let response = ui.interact(place, ui.scope_id().with(("mc-pack", &other.entry.id)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
            if chosen {
                fit.card(&painter, place, 21.0, 3.0, pal::mint(), 0.8);
            } else if response.hovered() || response.has_focus() {
                fit.card(&painter, place, 21.0, 1.5, kit::look().line, 0.0);
            }
            let picture = PICTURES[n % PICTURES.len()];
            let art = sticker::fitted(fit.rect(x + at.x + 12.0, y + at.y + 15.0, each - 24.0, 117.0), picture, 1.0);
            let alpha = if chosen || response.hovered() { 1.0 } else { 0.6 };
            sticker::paint_in(&painter, art, picture, Pose { alpha, ..Pose::default() });
            fit.words(&painter, x + at.x + each / 2.0, y + at.y + 162.0, Align::Center, text_strong, 25.5, 0.0, pal::text(), each - 16.0, name);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !chosen {
                *action = Some(Action::Pick(other.entry.id.clone()));
            }
        }
        y += packs.len().div_ceil(columns) as f32 * 201.0 + 3.0;
        fit.neon_line(&painter, x, x + width, y, 4.5, Color32::from_rgb(0x7f, 0xa8, 0xff));
        y += 49.0;
    }
    let installed = matches!(pack.installed, Installed::Yes { .. });
    let notes: Vec<&str> = pack.entry.notes.iter().flat_map(|n| n.lines()).map(|l| l.trim().trim_start_matches(['-', '•', '*']).trim()).filter(|l| !l.is_empty()).collect();
    let update = installed && pack.update_available();
    if (!installed || notes.is_empty()) && !update {
        if pack.entry.description.is_empty() {
            return y;
        }
        y = heading(&painter, fit, x, y, width, "What it is", "");
        y += para(&painter, fit, x, y, width, Align::Min, text_medium, 27.0, pal::text_body(), &pack.entry.description);
        return y + 45.0;
    }
    let had = match &pack.installed {
        Installed::Yes { version, .. } if update => format!("You have {version}"),
        _ => String::new(),
    };
    y = heading(&painter, fit, x, y, width, &format!("New in {}", pack.version), &had);
    for note in notes.iter().take(8) {
        painter.circle_filled(fit.pos(x + 9.0, y + 19.0), fit.len(4.5), pal::cyan());
        y += para(&painter, fit, x + 30.0, y, width - 30.0, Align::Min, text_medium, 27.0, pal::text(), note) + 12.0;
    }
    if update {
        let files = pack.changes.as_ref().map(|c| format!("{}. ", c.summary())).unwrap_or_default();
        let words = format!("{files}Your worlds stay.");
        y += para(&painter, fit, x, y + 6.0, width, Align::Min, text_medium, 25.5, pal::muted(), &words) + 6.0;
    }
    y + 45.0
}

/// "This pack", from `y` down.
fn facts(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, seen: &Seen) -> f32 {
    let painter = ui.painter().clone();
    let Some(pack) = seen.pack else { return y };
    let Some(info) = info(pack) else { return y };
    let y = heading(&painter, fit, x, y, width, "This pack", "");
    let game = match &info.loader {
        Some(loader) => format!("{} {loader}", info.minecraft_version),
        None => info.minecraft_version.clone(),
    };
    let size = human_size(pack.bytes);
    let mut rows = vec![Fact::new("Minecraft", &game)];
    rows.extend(info.server.as_deref().map(|s| Fact::new("Server", s)));
    rows.extend(info.author.as_deref().map(|a| Fact::new("Made by", a)));
    match &pack.installed {
        Installed::Yes { version, .. } => rows.push(Fact::new("Your version", version)),
        _ if pack.bytes > 0 => rows.push(Fact::new("Size", &size)),
        _ => {}
    }
    y + parts::facts(&painter, fit, x, y, width, 25.5, &rows) + 45.0
}

/// "Look after it" and the Prism line; with `foot`, at the bottom of the page
/// where there is room. Returns the y under it.
#[allow(clippy::too_many_arguments)]
fn care(mc: &Minecraft, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, foot: Option<f32>, seen: &Seen, cx: &Cx, action: &mut Option<Action>) -> f32 {
    let painter = ui.painter().clone();
    let mut buttons = Vec::new();
    if let (Some(pack), Some(i)) = (seen.pack, seen.i) {
        let id = pack.entry.id.as_str();
        let idle = mc.busy(id).is_none() && !mc.choice.as_ref().is_some_and(|c| c.pack == id) && !mc.ask_close.as_ref().is_some_and(|a| a.pack == id);
        if matches!(pack.installed, Installed::Yes { .. }) && idle {
            if mc.prism.is_some() {
                buttons.push((Care { glyph: Glyph::Folder, words: "Open folder" }, Action::OpenFolder(i)));
                // An unfinished or older install is put right by its own button.
                let whole = matches!(&pack.installed, Installed::Yes { version, complete: true } if *version == pack.version);
                if whole && pack.info.is_ok() {
                    buttons.push((Care { glyph: Glyph::Repair, words: "Repair" }, Action::Repair(i)));
                }
            }
            buttons.push((Care { glyph: Glyph::Bin, words: "Remove" }, Action::Remove(i)));
        }
    }
    let prism = mc.prism.as_ref();
    let untested = prism.is_some_and(|p| p.tested() == Some(false));
    let found = cx.settings.get().prism_exe.is_some();
    if buttons.is_empty() && prism.is_none() && !found {
        return y;
    }
    // How tall it is, to stand at the foot.
    let tall = if buttons.is_empty() { 0.0 } else { 185.0 } + 48.0 + if found { 42.0 } else { 0.0 } + if untested { 100.0 } else { 0.0 };
    let mut y = foot.map_or(y, |foot| y.max(foot - tall));
    if !buttons.is_empty() {
        y = heading(&painter, fit, x, y, width, "Look after it", "");
        let (care, mut actions): (Vec<Care>, Vec<Action>) = buttons.into_iter().unzip();
        if let Some(n) = parts::care(ui, fit, fit.rect(x, y, width, 117.0), &care, true) {
            *action = Some(actions.swap_remove(n));
        }
        y += 135.0;
    }
    if let Some(prism) = prism {
        let version = prism.version.as_deref().map(|v| format!(" {}", v.split('.').next().unwrap_or(v))).unwrap_or_default();
        let words = format!("Runs in Prism Launcher{version}.");
        let said = fit.words(&painter, x, y + 24.0, Align::Min, text, 25.5, 0.0, pal::muted(), width - 250.0, &words);
        ui.interact(said, ui.scope_id().with("mc-prism"), Sense::hover()).tip(prism.exe.display().to_string());
        let after = (said.right() - fit.origin.x) / fit.k + 9.0;
        if link(ui, fit, after, y + 24.0, Align::Min, 25.5, None, "Use another copy").1 {
            *action = Some(Action::LocatePrism);
        }
        y += 48.0;
    }
    if found {
        if link(ui, fit, x, y + 20.0, Align::Min, 25.5, None, "Find it by itself").1 {
            *action = Some(Action::ForgetPrism);
        }
        y += 42.0;
    }
    if untested {
        y += para(&painter, fit, x, y + 6.0, width, Align::Min, text_medium, 24.0, pal::amber(), "Banada wasn't tested with this version of Prism. It should still work; if it doesn't, update Prism.") + 12.0;
    }
    y
}

mod ask;
use ask::ask;

#[cfg(test)]
mod tests;
