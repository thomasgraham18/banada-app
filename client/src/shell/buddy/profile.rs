//! The player card: one card for your own buddy and for a friend's, from
//! anywhere. A buddy in its own neon frame, its level and a few numbers, and
//! at the foot either Level up (yours) or the buttons that send your buddy
//! over (theirs). FLIP turns it over to the rest. A part with nothing in it is
//! left out, so an older Banada leaves no holes.
//!
//! `show` draws it into any place on a sheet (`Fit`), standing, lying down or
//! as a small strip; what is pressed comes back to the caller. `card` is the
//! same as the modal a friend opens from the lineup on Home.

use banada_core::{
    buddy::{Feat, NightBest, Standing},
    pc_card::PcCard,
    ranks::{self, Branch},
    shells::Shells,
    visit::Treat,
};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    buddy3d,
    fit::{self, Button, Fit, Part},
    mono_bold,
    sprite::{Play, Pose},
    sticker::Sticker,
    text, text_medium, text_strong,
};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Painter, Pos2, Rect, RichText, Sense,
    Shape as Draw, Stroke, StrokeKind, Vec2,
};

use super::{
    feats_shown,
    lineup::{cocoa_line, Outing, Place, You},
    shelved_page, village_row,
};
use crate::{
    games::{self, pulse::level::nights, save::IglooSave, visits},
    services::{
        cuts::{cut, Cut},
        friends::Sent,
        settings::Settings,
    },
    shell::{
        games::{levels, room::shelf},
        snow_run::metres,
        Page,
    },
};

/// The standing card as drawn: its width and height in units.
pub(in crate::shell) const CARD: Vec2 = Vec2::new(680.0, 1300.0);
/// The small strip as drawn.
#[allow(dead_code)] // for a place that shows a buddy small
pub(in crate::shell) const STRIP: Vec2 = Vec2::new(640.0, 190.0);
/// The card lying down as drawn.
pub(in crate::shell) const LYING: Vec2 = Vec2::new(870.0, 390.0);
/// Smaller than this a standing card can't be read: a modal lies it down.
const STANDING_LEAST: f32 = 0.52;
/// The corners of the card.
const ROUND: f32 = 36.0;
/// The frame is this thick; what is inside is placed from within it.
const FRAME: f32 = 3.0;
/// How long the card takes to turn over, in seconds.
const TURN: f64 = 0.35;
/// What a click on the buddy plays, one after the other.
const MOVES: [Play; 3] = [Play::Happy, Play::Special, Play::Wave];
/// The bottom block's heights, in units.
const FOOT: f32 = 175.5;
const NUMBERS: f32 = 91.0;
const LEVEL: f32 = 68.0;
/// A send button's line of why, under the buttons.
const NOTE: f32 = 26.0;

/// Everything a card says about one buddy.
pub(in crate::shell) struct CardData {
    /// Whose: what it remembers while open goes by this. Empty: yours.
    pub key: String,
    pub name: String,
    pub dressed: Dressed,
    /// "Sam's grown fox. Nosy by nature."
    pub line: String,
    /// Online or not, and what they do. Friends only.
    pub online: Option<(bool, String)>,
    /// Yours only: what your buddy is up to, for the strip.
    pub doing: Option<String>,
    /// Their level; `None` from an older Banada.
    pub standing: Option<Standing>,
    /// The big numbers, each with its label.
    pub numbers: Vec<(String, &'static str)>,
    /// Their trophies, newest first, and Hold'em's Lucky Tusk.
    pub holds: Vec<String>,
    pub tusk: bool,
    /// What is out at their spot.
    pub spot: Vec<banada_core::village::Decor>,
    // The back.
    /// Song, news, cocoa, court: a line each and its colour.
    pub lately: Vec<(String, Color32)>,
    /// What they lead the group in.
    pub tags: Vec<&'static str>,
    pub games: Vec<(&'static str, String)>,
    pub village: Option<String>,
    pub feats: Vec<Feat>,
    pub pc: Option<PcCard>,
    /// Yours only: what friends see of you.
    pub friends_see: Vec<&'static str>,
    /// Yours only: every digit of your shells.
    pub shells: Option<Shells>,
}

/// What stands at the foot of the card.
pub(in crate::shell) enum Foot {
    None,
    /// Yours: Level up and buying many.
    Own(OwnFoot),
    /// A friend's: send your buddy over.
    Friend(SendFoot),
}

pub(in crate::shell) struct OwnFoot {
    /// The level the button buys, and its price; `None`: at the top.
    pub level: u32,
    pub price: Option<Shells>,
    pub affordable: bool,
    /// How many the purse buys at once, and what they cost together.
    pub most: u32,
    pub most_price: Shells,
    pub prestige_ready: bool,
    /// "First Lieutenant at 25".
    pub next_rank: Option<String>,
}

impl OwnFoot {
    pub fn of(save: &IglooSave, species: banada_core::buddy::Species) -> OwnFoot {
        use games::levels as rules;
        let standing = rules::standing(save);
        let price = rules::next_price(save);
        let most = rules::most(save);
        let next_rank = Branch::of(species)
            .next(ranks::level_of(&standing))
            .filter(|_| !save.rank.is_master())
            .map(|(name, at)| format!("{name} at {at}"));
        OwnFoot {
            level: if save.rank.is_master() {
                save.rank.master + 1
            } else {
                save.rank.level() + 1
            },
            price,
            affordable: price.is_some_and(|p| save.shells >= p),
            most,
            most_price: rules::price_for(save, most).unwrap_or_default(),
            prestige_ready: rules::can_prestige(save),
            next_rank,
        }
    }
}

pub(in crate::shell) struct SendFoot {
    /// The send button: its accessible name, whether it can be pressed, and
    /// the line under it.
    pub send: (String, bool, Option<&'static str>),
    /// Your buddy's name.
    pub mine: String,
    /// The sardine and salmon buttons; `None`: a treat can't go now.
    pub treats: Option<[(Treat, String, bool); 2]>,
    pub treats_left: usize,
}

impl SendFoot {
    pub fn of(outing: &Outing, key: &str, takes: bool) -> SendFoot {
        let send = button(outing.name, outing.hidden, (outing.how)(key));
        let treats = treat_buttons(outing, takes, send.1);
        SendFoot {
            send,
            mine: outing.name.to_owned(),
            treats,
            treats_left: outing.treats_left,
        }
    }
}

/// What was pressed on a card.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) enum Pressed {
    LevelUp,
    BuyMost,
    /// The level itself, or "Prestige ready": the Levels page.
    Levels,
    /// Send your buddy over, with a treat or without.
    Send(Option<Treat>),
    Rename,
    /// The small strip.
    Open,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) enum Shape {
    /// The whole card, any size (`CARD` as drawn). It turns over.
    Standing,
    /// Low and wide (at least 760 units), for a small window. It turns over.
    LyingDown,
    /// The strip beside a name (`STRIP`).
    Strip,
}

/// Paints the buddy on the card instead of `show`: standing on the point, a
/// grown one `size` points square (as `kit::buddy::paint_stage`), making the
/// move "Say hi" asked for.
pub(in crate::shell) type Buddy<'a> =
    &'a mut dyn FnMut(&mut egui::Ui, &Painter, Pos2, f32, Option<(Play, f64)>);

/// How a card is drawn, past what it says.
#[derive(Default)]
pub(in crate::shell) struct How<'a> {
    /// Windows wants things to move.
    pub moves: bool,
    pub buddy: Option<Buddy<'a>>,
}

pub(in crate::shell) struct Drawn {
    pub pressed: Option<Pressed>,
    /// The lower half of the card, in points: where the name wheel goes.
    pub lower: Rect,
}

/// What the card remembers while it is open.
#[derive(Clone)]
struct State {
    /// Whose card.
    key: String,
    /// What the buddy does, and since when.
    play: Play,
    since: f64,
    clicks: usize,
    flipped: bool,
    turned: f64,
}

fn state_id() -> egui::Id {
    egui::Id::unique("player-card-state")
}

/// The card closed: the next one starts afresh, front up.
pub(super) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<State>(state_id()));
}

impl CardData {
    /// A place in the lineup. `you`: it is the player's own. `tags`: what
    /// they lead the group in.
    pub(super) fn of(place: &Place, you: Option<&You>, tags: &[&'static str]) -> CardData {
        let dressed = place.dressed();
        let own = you.is_some();
        let by = if own { "You" } else { place.owner };
        let mut lately = Vec::new();
        if let Some(song) = place.song {
            lately.push((song.line(by), kit::pal::mint()));
        }
        if let Some(news) = place.news {
            lately.push((news.line(by), kit::accent()));
        }
        if let Some(cocoa) = cocoa_line(&place.cocoa) {
            lately.push((cocoa, kit::pal::amber()));
        }
        if place.court {
            lately.push((
                "In court today. See Thaw & Order.".to_owned(),
                kit::pal::amber(),
            ));
        }
        let c = place.card;
        let standing = place.shown();
        let online = (!own).then(|| {
            let words = match (place.here, place.doing()) {
                (false, _) => "Not online right now".to_owned(),
                (true, Some(doing)) => format!("Online, {}", uncapital(doing)),
                (true, None) => "Online now".to_owned(),
            };
            (place.here, words)
        });
        let feats = earned(&c.feats);
        let slides = !shelved_page(Page::SnowRun);
        let mut numbers = vec![days_together(c.days)];
        match you {
            // Yours is what you did; theirs is what they have.
            Some(you) => {
                numbers.extend(played_words(you.played).map(|p| (p, "played")));
                numbers.extend((c.best > 0 && slides).then(|| (metres(c.best), "best slide")));
                numbers.extend(
                    (you.fish > 0).then(|| (kit::format::thousands(you.fish), "fish caught")),
                );
            }
            None => {
                numbers.extend(
                    standing
                        .as_ref()
                        .filter(|s| s.purse > Shells::ZERO)
                        .map(|s| (s.purse.short(), "shells")),
                );
                numbers.extend((c.best > 0 && slides).then(|| (metres(c.best), "best slide")));
                numbers.extend((!feats.is_empty()).then(|| {
                    (
                        format!("{} of {}", feats.len(), feats_shown(&feats).count()),
                        "achievements",
                    )
                }));
            }
        }
        CardData {
            key: place.key.to_owned(),
            name: c.name.clone(),
            line: who_line(
                if own {
                    "Your".to_owned()
                } else {
                    format!("{}'s", place.owner)
                },
                &dressed,
            ),
            dressed,
            online,
            doing: None,
            standing,
            numbers,
            holds: place.holds.to_vec(),
            tusk: place.tusk,
            spot: place.spot.clone(),
            lately,
            tags: tags.to_vec(),
            games: best_games(c.best, &c.pulse),
            village: standing.as_ref().and_then(village_words),
            feats,
            pc: place.pc.cloned(),
            friends_see: you.map(hidden).unwrap_or_default(),
            shells: you.map(|y| y.standing().purse),
        }
    }

    /// Your own card, from your settings and igloo. What the page knows
    /// besides (`doing`, `holds`, `tusk`, `tags`, `lately`, `pc`, `spot`,
    /// `friends_see`) starts empty, to be filled in.
    pub fn own(settings: &Settings, igloo: &IglooSave) -> CardData {
        let save = &settings.buddy;
        let dressed = super::of(settings);
        let real = games::levels::standing(igloo);
        let standing = save.made.worn.map_or(real, |w| w.over(real));
        let mut numbers = vec![days_together(save.days)];
        numbers.extend(played_words(save.played).map(|p| (p, "played")));
        numbers.extend((save.best > 0).then(|| (metres(save.best), "best slide")));
        numbers.extend((save.fish > 0).then(|| (kit::format::thousands(save.fish), "fish caught")));
        CardData {
            key: String::new(),
            name: save.name.clone(),
            line: who_line("Your".to_owned(), &dressed),
            dressed,
            online: None,
            doing: None,
            standing: Some(standing),
            numbers,
            holds: Vec::new(),
            tusk: false,
            spot: Vec::new(),
            lately: Vec::new(),
            tags: Vec::new(),
            games: best_games(save.best, &igloo.pulse_bests()),
            village: village_words(&standing),
            feats: save.feats.clone(),
            pc: None,
            friends_see: Vec::new(),
            shells: Some(igloo.shown()),
        }
    }
}

fn uncapital(words: &str) -> String {
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// "Sam's grown fox. Nosy by nature."
fn who_line(whose: String, d: &Dressed) -> String {
    format!(
        "{whose} {}. {} by nature.",
        d.age_name().to_lowercase(),
        d.buddy.temper.label()
    )
}

/// "260 h" from the minutes played; `None`: not yet.
fn played_words(minutes: u32) -> Option<String> {
    match minutes {
        0 => None,
        1..60 => Some(format!("{minutes} min")),
        _ => Some(format!("{} h", kit::format::thousands(minutes / 60))),
    }
}

/// The modal over the page: standing, or lying down where the window is too
/// low to read it standing. `you`: it is the player's own. `tags`: what they
/// lead the group in. Returns whether it stays open, and what was pressed to
/// send.
pub(super) fn card(
    ctx: &egui::Context,
    place: &Place,
    you: Option<&You>,
    tags: &[&'static str],
    moves: bool,
    outing: &Outing,
) -> (bool, Option<Option<Treat>>) {
    let data = CardData::of(place, you, tags);
    let foot = if place.key.is_empty() {
        Foot::None
    } else {
        Foot::Friend(SendFoot::of(outing, place.key, place.treats))
    };
    // Room for the shine around it and the Close button under it.
    const SHINE: f32 = 20.0;
    const CLOSE: f32 = 48.0;
    let screen = ctx.content_rect();
    let room = vec2(
        screen.width() - 2.0 * SHINE - 16.0,
        screen.height() - kit::TITLE_BAR_HEIGHT - 2.0 * SHINE - CLOSE,
    );
    let fits = |card: Vec2| (room.x / card.x).min(room.y / card.y);
    // A little larger than the card on its own page: nothing else is there.
    let most = 1.1 * fit::USUAL * fit::comfort(ctx);
    let standing = vec2(CARD.x, CARD.y - missing(&data, &foot));
    let (shape, size, k) = if fits(standing) >= STANDING_LEAST {
        (Shape::Standing, standing, fits(standing).min(most))
    } else {
        (Shape::LyingDown, LYING, fits(LYING).min(most))
    };
    let frame = egui::Frame::new().inner_margin(SHINE as i8);
    let modal = egui::Modal::new(egui::Id::unique("friend-card-window"))
        .frame(frame)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size * k, Sense::hover());
            ui.set_clip_rect(rect.expand(SHINE + 40.0));
            let at = Rect::from_min_size(Pos2::ZERO, size);
            let drawn = show(
                ui,
                Fit::new(rect.min, k),
                at,
                shape,
                &data,
                &foot,
                How {
                    moves,
                    ..How::default()
                },
            );
            let under = Rect::from_min_size(
                pos2(rect.left(), rect.bottom() + kit::space::M),
                vec2(rect.width(), CLOSE - kit::space::M),
            );
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(under)
                    .layout(egui::Layout::top_down(Align::Center)),
            );
            // Filled, so the page behind does not show through the button.
            let close = kit::centred_row(&mut row, "close", |ui| {
                let behind = ui.painter().add(egui::Shape::Noop);
                let close = kit::small_button(ui, "Close", true);
                ui.painter().set(
                    behind,
                    egui::Shape::rect_filled(
                        ui.min_rect(),
                        kit::radius::BUTTON,
                        kit::look().ground,
                    ),
                );
                close
            });
            ui.allocate_rect(under, Sense::hover());
            (drawn.pressed, close)
        });
    let (pressed, close) = modal.inner;
    let send = match pressed {
        Some(Pressed::Send(treat)) => Some(treat),
        _ => None,
    };
    (!(close || modal.should_close()), send)
}

/// How much shorter the standing card is for what it doesn't have.
fn missing(data: &CardData, foot: &Foot) -> f32 {
    let mut less = 0.0;
    if data.standing.is_none() {
        less += LEVEL;
    }
    if data.numbers.is_empty() {
        less += NUMBERS;
    }
    match foot {
        Foot::None => less += FOOT,
        Foot::Friend(f) if f.send.2.is_some() => less -= NOTE,
        _ => {}
    }
    less
}

/// The name wheel over the lower half of a card (`Drawn::lower`), while it is
/// open (`BuddyUi::open_rename` on `Pressed::Rename`).
pub(in crate::shell) fn rename_over(
    ui: &mut egui::Ui,
    lower: Rect,
    buddy: &mut super::BuddyUi,
    settings: &mut crate::services::settings::SettingsStore,
) {
    ui.painter()
        .rect_filled(lower, kit::radius::CARD, kit::look().ground);
    ui.painter().rect_stroke(
        lower,
        kit::radius::CARD,
        Stroke::new(1.0, kit::accent().gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
    let mut inside = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(lower.shrink(8.0))
            .layout(egui::Layout::top_down(Align::Center)),
    );
    // As many names as the half card holds.
    let rows = if lower.height() > 320.0 { 5 } else { 3 };
    buddy.name_picker(&mut inside, settings, rows);
}

/// Draw the card `data` at `at` (units) on `fit`'s sheet. A card that is
/// `Standing` or `LyingDown` turns over with its FLIP; on the buddy "Say hi"
/// plays a move.
pub(in crate::shell) fn show(
    ui: &mut egui::Ui,
    fit: Fit,
    at: Rect,
    shape: Shape,
    data: &CardData,
    foot: &Foot,
    mut how: How,
) -> Drawn {
    let k = fit.k;
    let rect = fit.rect(at.min.x, at.min.y, at.width(), at.height());
    let lower =
        Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max).shrink(fit.len(12.0));
    let glow = art::glow_color(data.dressed.buddy.glow);
    let now = ui.input(|i| i.time);
    let mut state = ui
        .data(|d| d.get_temp::<State>(state_id()))
        .filter(|s| s.key == data.key)
        .unwrap_or_else(|| State {
            key: data.key.clone(),
            play: Play::Wave,
            since: now,
            clicks: 0,
            flipped: false,
            turned: -TURN,
        });

    // Turning over: the card narrows to nothing and opens on its other face.
    let t = if ui.style().animation_time > 0.0 {
        ((now - state.turned) / TURN).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    let wide = if t < 1.0 {
        (1.0 - 2.0 * t).abs().max(0.02)
    } else {
        1.0
    };
    let back = shape != Shape::Strip
        && if t < 0.5 {
            !state.flipped
        } else {
            state.flipped
        };
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    let seen = Rect::from_center_size(rect.center(), vec2(rect.width() * wide, rect.height()));

    frame(ui.painter(), fit, seen, at, shape, glow, back);
    let mut pressed = None;
    let before = ui.clip_rect();
    ui.set_clip_rect(
        seen.expand(if t < 1.0 { 0.0 } else { fit.len(20.0) })
            .intersect(before),
    );
    let inner = Fit::new(rect.min + Vec2::splat(fit.len(FRAME)), k);
    let size = at.size() - Vec2::splat(2.0 * FRAME);
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("player-card", &data.key))
            .max_rect(rect),
        |ui| {
            let flip = match shape {
                _ if back => paint_back(ui, inner, size, data),
                Shape::Standing => standing(
                    ui,
                    inner,
                    size,
                    data,
                    foot,
                    &mut how,
                    &mut state,
                    &mut pressed,
                ),
                Shape::LyingDown => lying(
                    ui,
                    inner,
                    size,
                    data,
                    foot,
                    &mut how,
                    &mut state,
                    &mut pressed,
                ),
                Shape::Strip => {
                    strip(ui, inner, size, data);
                    let response = ui.interact(rect, ui.scope_id().with("open"), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("{}'s card", data.name),
                        )
                    });
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        pressed = Some(Pressed::Open);
                    }
                    false
                }
            };
            if flip && t >= 1.0 {
                (state.flipped, state.turned) = (!state.flipped, now);
                ui.ctx().request_repaint();
            }
        },
    );
    ui.set_clip_rect(before);
    ui.data_mut(|d| d.insert_temp(state_id(), state));
    Drawn { pressed, lower }
}

/// The frame in the buddy's glow, with the soft light behind the buddy.
fn frame(
    painter: &Painter,
    fit: Fit,
    rect: Rect,
    at: Rect,
    shape: Shape,
    glow: Color32,
    back: bool,
) {
    let round = fit.len(if shape == Shape::Strip { 26.0 } else { ROUND });
    let shine = kit::look().glow;
    fit::soft(
        painter,
        rect,
        round,
        glow.gamma_multiply(0.33 * shine),
        fit.len(60.0),
        false,
    );
    fit::soft(
        painter,
        rect,
        round,
        glow.gamma_multiply(0.8 * shine),
        fit.len(14.0),
        false,
    );
    painter.rect_filled(rect, round, kit::look().ground);
    if shape != Shape::LyingDown && !back {
        let middle = pos2(rect.center().x, rect.top() + rect.height() * 0.36);
        let size = fit.vec(
            340.0_f32.min(at.width() * 0.5),
            300.0_f32.min(at.height() * 0.6),
        );
        fit::pool(
            &painter.with_clip_rect(rect.shrink(fit.len(FRAME)).intersect(painter.clip_rect())),
            middle,
            size * vec2(rect.width() / fit.len(at.width()), 1.0),
            glow.gamma_multiply(0.17),
        );
    }
    fit::soft(
        painter,
        rect.shrink(fit.len(FRAME)),
        round - fit.len(FRAME),
        glow.gamma_multiply(0.13 * shine),
        fit.len(50.0),
        true,
    );
    painter.rect_stroke(
        rect,
        round,
        Stroke::new(fit.len(FRAME).max(1.0), glow),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(fit.len(13.0)),
        round - fit.len(9.0),
        Stroke::new(1.0, glow.gamma_multiply(0.33)),
        StrokeKind::Inside,
    );
}

/// The plain ground ring, for a buddy with no aura of its own: `wide` units
/// across, its middle at (x, y).
fn ring(painter: &Painter, fit: Fit, x: f32, y: f32, wide: f32, color: Color32) {
    let s = wide / 700.0;
    let middle = fit.pos(x, y);
    fit::pool(
        painter,
        middle,
        fit.vec(345.0 * s, 80.0 * s),
        color.gamma_multiply(0.5),
    );
    let ellipse = |rx: f32, ry: f32| fit.vec(rx * s, ry * s);
    painter.add(Draw::ellipse_filled(
        middle,
        ellipse(280.0, 42.0),
        kit::look().ground.lerp_to_gamma(color, 0.07),
    ));
    for (extra, alpha) in [(16.0, 0.10), (8.0, 0.22)] {
        painter.add(Draw::ellipse_stroke(
            middle,
            ellipse(280.0, 42.0),
            Stroke::new(
                fit.len((4.0 + extra) * s),
                color.gamma_multiply(alpha * kit::look().glow),
            ),
        ));
    }
    painter.add(Draw::ellipse_stroke(
        middle,
        ellipse(280.0, 42.0),
        Stroke::new(fit.len(4.0 * s).max(1.0), color),
    ));
    painter.add(Draw::ellipse_stroke(
        middle,
        ellipse(222.0, 28.0),
        Stroke::new(fit.len(2.5 * s).max(1.0), color.gamma_multiply(0.45)),
    ));
}

/// The buddy on the card, standing at (x, ground) and `tall` units high at
/// most `wide`, with what it holds and what is at its spot. It lives, and
/// "Say hi" plays a move.
#[allow(clippy::too_many_arguments)]
fn buddy_on(
    ui: &mut egui::Ui,
    fit: Fit,
    card: Rect,
    x: f32,
    ground: f32,
    tall: f32,
    wide: f32,
    sides: (f32, f32),
    data: &CardData,
    how: &mut How,
    state: &mut State,
) {
    let dressed = &data.dressed;
    let relative = dressed.relative_size();
    // An aura asks for more room than the buddy, and young ones stay a little
    // smaller.
    let age = ((relative - 0.5) / 0.7).clamp(0.0, 1.0);
    let own = fit.len((tall * (0.85 + 0.15 * age) / buddy3d::tall(dressed).max(0.92)).min(wide));
    let foot = fit.pos(x, ground);
    // An aura reaches far: it stops at the card's inner line.
    let painter = ui
        .painter()
        .with_clip_rect(card.shrink(fit.len(FRAME)).intersect(ui.clip_rect()));
    let time = super::alive(ui, dressed, how.moves);
    let play = time.and_then(|t| {
        let into = t - state.since;
        (into >= 0.0 && into < buddy3d::length(dressed, state.play)).then_some((state.play, into))
    });
    match how.buddy.as_mut() {
        Some(paint) => paint(ui, &painter, foot, own / relative, play),
        None => art::paint_stage(
            &painter,
            dressed,
            super::standing(dressed, foot, own),
            own / relative,
            Pose {
                play,
                ..Pose::default()
            },
            time,
        ),
    }

    // The trophy in the right corner, and a thing of its spot in each corner
    // that is free.
    let size = fit.len(1.3);
    let trophy = shelf::in_hand(&data.holds, data.tusk).is_some();
    shelf::paint_in_hand(
        &painter,
        fit.pos(sides.1, ground),
        fit.len(80.0),
        &data.holds,
        data.tusk,
    );
    let glow = art::glow_color(dressed.buddy.glow);
    let at = [sides.0, sides.1];
    let free = if trophy { 1 } else { 2 };
    for (thing, x) in data
        .spot
        .iter()
        .filter(|d| !d.on_igloo())
        .take(free)
        .zip(at)
    {
        village_row::paint_thing(&painter, *thing, fit.pos(x, 0.0).x, foot.y, size, glow);
    }

    let hit = Rect::from_center_size(foot - vec2(0.0, own * 0.45), vec2(own * 0.8, own * 0.9));
    let response = ui.interact(hit, ui.scope_id().with("say-hi"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Say hi"));
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Say hi")
        .clicked()
    {
        state.play = MOVES[state.clicks % MOVES.len()];
        state.clicks += 1;
        state.since = ui.input(|i| i.time);
    }
}

/// The two turning arrows and FLIP, their top at (x, y). True: pressed.
fn flip_mark(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32) -> bool {
    let response = ui.interact(
        fit.rect(x - 30.0, y - 6.0, 60.0, 62.0),
        ui.scope_id().with("flip"),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Flip"));
    let color = if response.hovered() {
        kit::pal::text()
    } else {
        kit::accent()
    };
    let painter = ui.painter();
    // A wide aura can reach under the mark: a patch of the card keeps it clear.
    painter.rect_filled(
        fit.rect(x - 25.0, y - 3.0, 50.0, 52.0),
        kit::radius::BUTTON,
        kit::look().ground.gamma_multiply(0.85),
    );
    let line = |points: &[(f32, f32)]| {
        let points = points
            .iter()
            .map(|&(a, b)| fit.pos(x - 15.0 + a, y + b))
            .collect();
        painter.add(Draw::line(
            points,
            Stroke::new(fit.len(2.4).max(1.0), color),
        ));
    };
    line(&[
        (4.0, 10.0),
        (6.5, 5.5),
        (10.0, 3.0),
        (15.0, 2.0),
        (20.0, 3.0),
        (24.0, 7.0),
    ]);
    line(&[
        (26.0, 16.0),
        (23.5, 20.5),
        (20.0, 23.0),
        (15.0, 24.0),
        (10.0, 23.0),
        (6.0, 19.0),
    ]);
    line(&[(24.0, 1.0), (24.0, 7.0), (18.0, 7.0)]);
    line(&[(6.0, 25.0), (6.0, 19.0), (12.0, 19.0)]);
    fit.words(
        painter,
        x,
        y + 40.0,
        Align::Center,
        mono_bold,
        15.0,
        0.12,
        color,
        90.0,
        "FLIP",
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The level badge in a square `side` across.
fn emblem(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, side: f32, standing: &Standing) {
    let rect = fit.rect(x, y, side, side);
    levels::emblem(ui.painter(), rect, &levels::rank_of(standing));
    let response = ui.interact(rect, ui.scope_id().with("emblem"), Sense::hover());
    let words = levels::words(standing);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &words));
    response.on_hover_text(words);
}

/// "Level 23" at the left and the rank at the right, their middle at `y`.
#[allow(clippy::too_many_arguments)]
fn level_row(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    sizes: (f32, f32),
    standing: &Standing,
    data: &CardData,
) {
    let branch = data.dressed.branch();
    let painter = ui.painter().clone();
    let font = fit.font(text, sizes.1);
    // An envelope's unit stands at the right: the level's words stop short of it.
    let unit = standing.envelope.map(|envelope| {
        painter.layout_no_wrap(
            envelope.unit(branch).to_owned(),
            font.clone(),
            kit::pal::mint(),
        )
    });
    let room = width
        - unit
            .as_ref()
            .map_or(0.0, |u| u.size().x / fit.len(1.0) + 10.0);
    let title = fit.words(
        &painter,
        x,
        y,
        Align::Min,
        text_strong,
        sizes.0,
        0.0,
        kit::pal::warm_white(),
        room,
        &levels::words(standing),
    );
    let color = kit::pal::text_body();
    let mark = levels::rank_mark(&painter, branch, standing, font.clone(), color);
    // The mark's width has the gap before a name in it.
    let mut right = fit.pos(x + width, 0.0).x - mark.width() + fit.len(5.0);
    let middle = title.center().y + fit.len((sizes.0 - sizes.1) * 0.22);
    if let Some(unit) = unit {
        let wide = unit.size().x;
        painter.galley(
            pos2(
                fit.pos(x + width, 0.0).x - wide,
                middle - unit.size().y / 2.0,
            ),
            unit,
            kit::pal::mint(),
        );
        right -= wide + fit.len(10.0);
    }
    if right > title.right() + fit.len(8.0) {
        let bar = mark.paint(&painter, pos2(right, middle));
        levels::classified_hover(ui, bar);
    }
}

/// Fifty steps to the top, lit as far as they are; the next rank's step
/// stands taller.
#[allow(clippy::too_many_arguments)]
fn level_bar(
    fit: Fit,
    painter: &Painter,
    x: f32,
    y: f32,
    width: f32,
    tall: f32,
    standing: &Standing,
    data: &CardData,
    glow: Color32,
) {
    let top = Standing::TOP;
    let master = standing.prestige >= Standing::PRESTIGES;
    let level = if master { top } else { standing.level };
    let next = (!master)
        .then(|| data.dressed.branch().next(ranks::level_of(standing)))
        .flatten()
        .map(|n| n.1);
    let step = (width - 4.0 * (top - 1) as f32) / top as f32;
    for i in 0..top {
        let marked = next == Some(i + 1);
        let high = if marked { tall + 8.0 } else { tall };
        let bar = fit.rect(
            x + i as f32 * (step + 4.0),
            y + tall + 8.0 - high,
            step,
            high,
        );
        let color = match () {
            _ if i < level => Some(glow),
            _ if marked => Some(kit::pal::amber()),
            _ => None,
        };
        let round = fit.len(2.0);
        if let Some(color) = color {
            fit::soft(
                painter,
                bar,
                round,
                color.gamma_multiply(0.6 * kit::look().glow),
                fit.len(8.0),
                false,
            );
        }
        painter.rect_filled(
            bar,
            round,
            color.unwrap_or(kit::look().track.gamma_multiply(0.7)),
        );
    }
}

/// The big numbers spread over `width`, their top at `y`.
#[allow(clippy::too_many_arguments)]
fn number_row(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    sizes: (f32, f32),
    numbers: &[(String, &'static str)],
) {
    let painter = ui.painter().clone();
    let lay = |shrink: f32| {
        numbers
            .iter()
            .map(|(value, label)| {
                let big = painter.layout_no_wrap(
                    value.clone(),
                    text_strong(fit.size(sizes.0 * shrink)),
                    kit::pal::warm_white(),
                );
                let small = painter.layout_no_wrap(
                    (*label).to_owned(),
                    text(fit.size(sizes.1 * shrink)),
                    kit::pal::muted(),
                );
                (big.size().x.max(small.size().x), big, small)
            })
            .collect::<Vec<_>>()
    };
    let room = fit.len(width);
    let least = fit.len(14.0) * (numbers.len().max(1) - 1) as f32;
    let mut laid = lay(1.0);
    let used: f32 = laid.iter().map(|n| n.0).sum();
    let mut all = used;
    if used + least > room && used > 0.0 {
        laid = lay((room - least) / used);
        all = laid.iter().map(|n| n.0).sum();
    }
    let gap = if laid.len() > 1 {
        (room - all) / (laid.len() - 1) as f32
    } else {
        0.0
    };
    let mut at = fit.pos(x, y);
    for ((wide, big, small), (value, label)) in laid.into_iter().zip(numbers) {
        let below = at
            + vec2(
                0.0,
                big.size().y + fit.len(if sizes.0 > 30.0 { -2.0 } else { -3.0 }),
            );
        let place = Rect::from_min_max(at, pos2(at.x + wide, below.y + small.size().y));
        painter.galley(at, big, kit::pal::warm_white());
        painter.galley(below, small, kit::pal::muted());
        let response = ui.interact(
            place,
            ui.scope_id().with(("number", *label)),
            Sense::hover(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {value}"))
        });
        at.x += wide + gap;
    }
}

/// The foot's buttons in a row, their top at `y`, `tall` units high.
#[allow(clippy::too_many_arguments)]
fn buttons(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    width: f32,
    tall: f32,
    sizes: (f32, f32),
    foot: &Foot,
    pressed: &mut Option<Pressed>,
) {
    let gap = if matches!(foot, Foot::Own(_)) {
        16.0
    } else {
        14.0
    };
    match foot {
        Foot::None => {}
        Foot::Own(own) => {
            if own.prestige_ready {
                let parts = [Part::Words("Prestige ready")];
                let mut lit = Button::lit("Prestige ready", &parts);
                lit.size = sizes.0;
                if fit.button(ui, fit.rect(x, y, width, tall), &lit).clicked() {
                    *pressed = Some(Pressed::Levels);
                }
                return;
            }
            // One level to buy is what "Level up" does already.
            let alone = own.most == 1;
            let big = if alone {
                width
            } else {
                (width - gap) * 2.0 / 3.0
            };
            let price = own.price.map_or_else(String::new, kit::roll::digits);
            let parts = [
                Part::Words("Level up"),
                Part::Picture(Sticker::Shell, 26.0),
                Part::Words(&price),
            ];
            let mut lit = Button::lit("Level up", &parts);
            (lit.size, lit.enabled) = (sizes.0, own.affordable);
            if fit.button(ui, fit.rect(x, y, big, tall), &lit).clicked() {
                *pressed = Some(Pressed::LevelUp);
            }
            if alone {
                return;
            }
            let words = if own.most > 0 {
                format!("Buy {}", own.most)
            } else {
                "Buy more".to_owned()
            };
            let parts = [Part::Words(&words)];
            let mut many = Button::quiet("Buy as many as I can", &parts, kit::pal::text());
            (many.size, many.enabled, many.gap) = (sizes.1, own.most > 0, 0.0);
            many.under =
                (own.most > 0).then(|| fit::Under::Figures(kit::roll::digits(own.most_price)));
            if fit
                .button(
                    ui,
                    fit.rect(x + big + gap, y, width - big - gap, tall),
                    &many,
                )
                .clicked()
            {
                *pressed = Some(Pressed::BuyMost);
            }
        }
        Foot::Friend(f) => {
            let (name, can, _) = &f.send;
            let shown = match name.strip_prefix("Send ").is_some() {
                true => format!("Send {} over", f.mine),
                false => name.clone(),
            };
            let parts = [Part::Words(&shown)];
            let mut lit = Button::lit(name, &parts);
            (lit.size, lit.enabled, lit.spacing) = (sizes.0, *can, 0.08);
            let share = if f.treats.is_some() {
                (width - 2.0 * gap) / 4.1
            } else {
                width / 2.1
            };
            if fit
                .button(ui, fit.rect(x, y, share * 2.1, tall), &lit)
                .clicked()
            {
                *pressed = Some(Pressed::Send(None));
            }
            let mut at = x + share * 2.1 + gap;
            for (treat, words, can) in f.treats.iter().flatten() {
                let what = if *treat == Treat::Sardine {
                    Sticker::Sardine
                } else {
                    Sticker::Salmon
                };
                let price = visits::price(*treat).to_string();
                let parts = [Part::Picture(what, 30.0), Part::Words(&price)];
                let mut bring = Button::outline(words, &parts, kit::accent());
                (bring.enabled, bring.gap) = (*can, 10.0);
                if fit
                    .button(ui, fit.rect(at, y, share, tall), &bring)
                    .clicked()
                {
                    *pressed = Some(Pressed::Send(Some(*treat)));
                }
                at += share + gap;
            }
        }
    }
}

/// The front of the standing card, `size` units inside its frame. True: FLIP
/// was pressed.
#[allow(clippy::too_many_arguments)]
fn standing(
    ui: &mut egui::Ui,
    fit: Fit,
    size: Vec2,
    data: &CardData,
    foot: &Foot,
    how: &mut How,
    state: &mut State,
    pressed: &mut Option<Pressed>,
) -> bool {
    let (w, h) = (size.x + 2.0 * FRAME, size.y);
    let glow = art::glow_color(data.dressed.buddy.glow);
    let painter = ui.painter().clone();
    // Where things stand is worked out for the whole card, so that a card
    // with parts left out is only shorter.
    let extra = h + 2.0 * FRAME + missing(data, foot) - 1240.0;
    let picture = (500.0_f32.min(w * 0.69) + extra * 0.5).max(200.0);
    let cy = 730.0 + extra * 0.62;
    let ground = cy - 34.0;
    let middle = w / 2.0 - FRAME;

    // Name and badge.
    let badge = if w < 680.0 { 146.0 } else { 168.0 };
    let badge = if data.standing.is_some() { badge } else { 0.0 };
    fit.title(
        &painter,
        44.0,
        104.0,
        Align::Min,
        150.0_f32.min(w * 0.208),
        size.x - 44.0 - badge - 20.0,
        &data.name,
    );
    if let Some(standing) = &data.standing {
        emblem(ui, fit, size.x - 12.0 - badge, 12.0, badge, standing);
    }

    if data.dressed.buddy.aura.is_none() {
        ring(
            &painter,
            fit,
            middle,
            ground,
            w * 0.93,
            art::glow_color(data.dressed.buddy.accent),
        );
    }
    let card = ui.max_rect();
    buddy_on(
        ui,
        fit,
        card,
        middle,
        ground - 10.0,
        picture * 0.82,
        w * 0.58,
        (70.0, size.x - 70.0),
        data,
        how,
        state,
    );
    let flip = flip_mark(ui, fit, size.x - 56.0, cy - 26.0);

    // Who it is.
    let line = painter.layout_no_wrap(
        data.line.clone(),
        fit.font(text, 20.0),
        kit::pal::text_body(),
    );
    let rename = matches!(foot, Foot::Own(_))
        .then(|| painter.layout_no_wrap("Rename".to_owned(), fit.font(text, 17.0), kit::accent()));
    let more = rename.as_ref().map_or(0.0, |g| fit.len(14.0) + g.size().x);
    let room = fit.len(size.x - 40.0);
    let line = if line.size().x + more > room {
        let smaller = (fit.size(20.0) * (room - more) / line.size().x * 2.0).floor() / 2.0;
        painter.layout_no_wrap(
            data.line.clone(),
            text(smaller.max(1.0)),
            kit::pal::text_body(),
        )
    } else {
        line
    };
    let y = fit.pos(0.0, cy + 48.0).y;
    let left = fit.pos(middle, 0.0).x - (line.size().x + more) / 2.0;
    let after = left + line.size().x + fit.len(14.0);
    painter.galley(
        pos2(left, y - line.size().y / 2.0),
        line,
        kit::pal::text_body(),
    );
    if let Some(rename) = rename {
        let place = Rect::from_min_size(pos2(after, y - rename.size().y / 2.0), rename.size());
        let response = ui.interact(
            place.expand(fit.len(6.0)),
            ui.scope_id().with("rename"),
            Sense::click(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Rename"));
        painter.galley(place.min, rename, kit::accent());
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *pressed = Some(Pressed::Rename);
        }
    }
    if let Some((on, words)) = &data.online {
        let color = if *on {
            kit::pal::mint()
        } else {
            kit::pal::muted()
        };
        let said = fit.words(
            &painter,
            middle + 8.0,
            cy + 76.0,
            Align::Center,
            text,
            18.0,
            0.0,
            color,
            size.x - 60.0,
            words,
        );
        painter.circle_filled(
            pos2(said.left() - fit.len(11.0), said.center().y),
            fit.len(5.0),
            color,
        );
    }

    // From the bottom up: the foot, the numbers, the level.
    let (x, wide) = (44.0, size.x - 88.0);
    let mut y = h - 34.0;
    if !matches!(foot, Foot::None) {
        if let Foot::Friend(f) = foot {
            if let Some(words) = f.send.2 {
                fit.words(
                    &painter,
                    size.x / 2.0,
                    y - 8.0,
                    Align::Center,
                    text,
                    16.0,
                    0.0,
                    kit::pal::muted(),
                    wide,
                    words,
                );
                y -= NOTE;
            }
        }
        let button_top = y - 80.0;
        buttons(
            ui,
            fit,
            x,
            button_top,
            wide,
            80.0,
            if w < 680.0 {
                (20.0, 17.0)
            } else {
                (22.0, 17.0)
            },
            foot,
            pressed,
        );
        let row = button_top - 32.0;
        let (left, right) = match foot {
            Foot::Own(own) if own.prestige_ready => ("At the top".to_owned(), None),
            Foot::Own(own) => {
                let left = if own.affordable {
                    format!("Level {} is yours for", own.level)
                } else {
                    format!("Level {} costs", own.level)
                };
                (left, own.next_rank.clone())
            }
            Foot::Friend(f) => {
                let left = match f.treats_left {
                    0 => "No treats left this week".to_owned(),
                    n => format!("{} left this week", kit::plural(n, "treat")),
                };
                ("Say hello".to_owned(), Some(left))
            }
            Foot::None => (String::new(), None),
        };
        fit.label(&painter, x, row, Align::Min, 16.0, kit::pal::amber(), &left);
        if let Some(right) = right {
            fit.text(
                &painter,
                x + wide,
                row,
                Align::Max,
                text,
                18.0,
                kit::pal::muted(),
                &right,
            );
        }
        y = row - 37.5;
        painter.hline(
            fit.pos(x, 0.0).x..=fit.pos(x + wide, 0.0).x,
            fit.pos(0.0, y).y,
            Stroke::new(fit.len(1.5).max(1.0), kit::look().track.gamma_multiply(0.7)),
        );
        y -= 26.0;
    }
    if !data.numbers.is_empty() {
        let top = y - 67.0;
        number_row(
            ui,
            fit,
            x,
            top,
            wide,
            if w < 680.0 {
                (32.0, 16.0)
            } else {
                (36.0, 17.0)
            },
            &data.numbers,
        );
        y = top - 24.0;
    }
    if let Some(standing) = &data.standing {
        let top = y - 22.0;
        level_bar(fit, &painter, x, top, wide, 14.0, standing, data, glow);
        level_row(ui, fit, x, top - 27.0, wide, (34.0, 20.0), standing, data);
        levels_link(ui, fit.rect(x, top - 46.0, wide, 68.0), foot, pressed);
    }
    flip
}

/// Your own level, in `rect`, leads to the Levels page.
fn levels_link(ui: &mut egui::Ui, rect: Rect, foot: &Foot, pressed: &mut Option<Pressed>) {
    if !matches!(foot, Foot::Own(_)) {
        return;
    }
    let response = ui.interact(rect, ui.scope_id().with("levels"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "All about levels"));
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("All about levels")
        .clicked()
    {
        *pressed = Some(Pressed::Levels);
    }
}

/// The card lying down. True: FLIP was pressed.
#[allow(clippy::too_many_arguments)]
fn lying(
    ui: &mut egui::Ui,
    fit: Fit,
    size: Vec2,
    data: &CardData,
    foot: &Foot,
    how: &mut How,
    state: &mut State,
    pressed: &mut Option<Pressed>,
) -> bool {
    let (w, h) = (size.x + 2.0 * FRAME, size.y + 2.0 * FRAME);
    let glow = art::glow_color(data.dressed.buddy.glow);
    let painter = ui.painter().clone();
    let ground = h - 67.0 - FRAME;
    if data.dressed.buddy.aura.is_none() {
        ring(
            &painter,
            fit,
            180.0,
            ground,
            360.0,
            art::glow_color(data.dressed.buddy.accent),
        );
    }
    let card = ui.max_rect();
    buddy_on(
        ui,
        fit,
        card,
        186.0,
        ground,
        (h - 130.0).min(264.0),
        290.0,
        (44.0, 320.0),
        data,
        how,
        state,
    );
    // In the corner under the buttons, clear of the buddy and its aura.
    let flip = flip_mark(ui, fit, w - 62.0, h - 68.0);
    let (x, wide) = (384.0, w - 34.0 - 384.0 - 2.0 * FRAME);
    let badge = if data.standing.is_some() { 104.0 } else { 0.0 };
    fit.title(
        &painter,
        x,
        56.0,
        Align::Min,
        82.0,
        wide - badge - 8.0,
        &data.name,
    );
    let mut y = 114.0;
    if let Some(standing) = &data.standing {
        emblem(ui, fit, x + wide - badge + 6.0, 10.0, badge, standing);
        level_row(ui, fit, x, y + 16.0, wide, (28.0, 18.0), standing, data);
        level_bar(fit, &painter, x, y + 34.0, wide, 11.0, standing, data, glow);
        levels_link(ui, fit.rect(x, y, wide, 56.0), foot, pressed);
        y += 69.0;
    }
    if !data.numbers.is_empty() {
        number_row(ui, fit, x, y, wide, (27.0, 15.0), &data.numbers);
        y += 68.0;
    }
    let top = y.min(h - 86.0);
    buttons(ui, fit, x, top, wide, 62.0, (19.0, 17.0), foot, pressed);
    if let Foot::Friend(SendFoot {
        send: (.., Some(why)),
        ..
    }) = foot
    {
        fit.words(
            &painter,
            x + wide / 2.0 - 40.0,
            top + 62.0 + 20.0,
            Align::Center,
            text,
            16.0,
            0.0,
            kit::pal::muted(),
            wide - 90.0,
            why,
        );
    }
    flip
}

/// The strip beside a name.
fn strip(ui: &mut egui::Ui, fit: Fit, size: Vec2, data: &CardData) {
    let painter = ui.painter().clone();
    let glow = art::glow_color(data.dressed.buddy.glow);
    let dressed = &data.dressed;
    let own = fit.len(168.0 / buddy3d::tall(dressed).max(0.92));
    art::paint_buddy(
        &painter,
        dressed,
        super::standing(dressed, fit.pos(100.0, 164.0), own),
        own,
        Pose::default(),
    );
    let (x, wide) = (206.0, size.x - 28.0 - 206.0);
    let badge = if data.standing.is_some() { 66.0 } else { 0.0 };
    fit.title(
        &painter,
        x,
        44.0,
        Align::Min,
        60.0,
        wide - badge - 6.0,
        &data.name,
    );
    if let Some(standing) = &data.standing {
        emblem(ui, fit, x + wide - badge, 16.0, badge, standing);
        let level = fit.words(
            &painter,
            x,
            98.0,
            Align::Min,
            text_strong,
            20.0,
            0.0,
            kit::pal::warm_white(),
            wide,
            &levels::words(standing),
        );
        let rank = dressed.branch().rank(ranks::level_of(standing));
        let rank = if standing.envelope.is_some() {
            ""
        } else {
            rank
        };
        painter.text(
            pos2(level.right() + fit.len(8.0), level.center().y),
            egui::Align2::LEFT_CENTER,
            rank,
            fit.font(text, 18.0),
            kit::pal::muted(),
        );
        level_bar(fit, &painter, x, 114.0, wide, 9.0, standing, data, glow);
    }
    let status = data
        .online
        .as_ref()
        .map(|(on, words)| (*on, words))
        .or(data.doing.as_ref().map(|words| (true, words)));
    if let Some((on, words)) = status {
        let color = if on {
            kit::pal::mint()
        } else {
            kit::pal::muted()
        };
        let said = fit.words(
            &painter,
            x + 16.0,
            154.0,
            Align::Min,
            text,
            18.0,
            0.0,
            color,
            wide - 16.0,
            words,
        );
        painter.circle_filled(
            pos2(said.left() - fit.len(11.0), said.center().y),
            fit.len(5.0),
            color,
        );
    }
}

/// A small outlined word, `tall` units, where `ui`'s row has got to.
fn chip(ui: &mut egui::Ui, fit: Fit, words: &str, color: Color32, tall: f32, size: f32) {
    let galley = ui.painter().layout_job(kit::spaced_job(
        &words.to_uppercase(),
        fit.font(mono_bold, size),
        color,
        0.06,
    ));
    let (rect, response) = ui.allocate_exact_size(
        vec2(galley.size().x + fit.len(26.0), fit.len(tall)),
        Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.painter().rect_stroke(
        rect,
        fit.len(9.0),
        Stroke::new(fit.len(1.5).max(1.0), color),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// A part's label on the back, with room above it.
fn section(ui: &mut egui::Ui, fit: Fit, label: &str) {
    ui.add_space(fit.len(34.0));
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), fit.len(18.0)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    Fit::new(rect.min, fit.k).label(
        ui.painter(),
        0.0,
        9.0,
        Align::Min,
        15.0,
        kit::accent(),
        label,
    );
    ui.add_space(fit.len(14.0));
}

/// A wrapped line on the back.
fn say(ui: &mut egui::Ui, fit: Fit, words: &str, size: f32, color: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(words).font(fit.font(text, size)).color(color)).wrap())
}

/// The back of the card: everything the front has no room for. True: "Flip
/// back" was pressed.
fn paint_back(ui: &mut egui::Ui, fit: Fit, size: Vec2, data: &CardData) -> bool {
    let painter = ui.painter().clone();
    let glow = art::glow_color(data.dressed.buddy.glow);
    let (x, wide) = (44.0, size.x - 88.0);
    // A short card has a shorter head.
    let head = if size.y < 700.0 { 70.0 } else { 120.0 };
    fit.title(
        &painter,
        x,
        34.0 + head / 2.0,
        Align::Min,
        84.0_f32.min(head * 0.8),
        wide - head - 12.0,
        &data.name,
    );
    let own = fit.len(head);
    art::paint_buddy(
        &painter,
        &data.dressed,
        super::standing(
            &data.dressed,
            fit.pos(x + wide - head / 2.0, 34.0 + head * 0.95),
            own,
        ),
        own,
        Pose::default(),
    );

    let button_tall = if size.y < 700.0 { 54.0 } else { 62.0 };
    let button_top = size.y - 34.0 - button_tall;
    let parts = [Part::Words("Flip back")];
    let flip_back = Button::outline("Flip back", &parts, glow);
    let flip = fit
        .button(ui, fit.rect(x, button_top, wide, button_tall), &flip_back)
        .clicked();

    let area = fit.rect(
        x,
        34.0 + head + 6.0,
        wide,
        (button_top - 14.0 - 34.0 - head - 6.0).max(40.0),
    );
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
    inside.set_clip_rect(area.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt("card-back")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (words, color) in &data.lately {
                say(ui, fit, words, 19.0, *color);
            }
            if !data.holds.is_empty() {
                section(ui, fit, "Trophies");
                let (row, _) = ui
                    .allocate_exact_size(vec2(ui.available_width(), fit.len(95.0)), Sense::hover());
                let each = (row.width() / data.holds.len().max(6) as f32).min(fit.len(100.0));
                let spread = if data.holds.len() >= 6 {
                    row.width() / data.holds.len() as f32
                } else {
                    each
                };
                for (i, word) in data.holds.iter().enumerate() {
                    let place = Rect::from_min_size(
                        pos2(row.left() + i as f32 * spread, row.top()),
                        vec2(spread, fit.len(90.0)),
                    );
                    let art = place
                        .shrink2(vec2(fit.len(4.0), 0.0))
                        .intersect(Rect::from_min_max(
                            pos2(place.left(), place.top() + fit.len(2.0)),
                            place.max,
                        ));
                    if let Some(words) = shelf::paint_trophy(ui.painter(), art, word) {
                        let response =
                            ui.interact(place, ui.scope_id().with(("trophy", i)), Sense::hover());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Label, true, &words)
                        });
                        response.on_hover_text(words);
                    }
                }
                let line = Fit::new(row.min, fit.k);
                line.neon_line(
                    ui.painter(),
                    0.0,
                    row.width() / fit.k,
                    90.0,
                    3.0,
                    kit::pal::amber(),
                );
            }
            if !data.tags.is_empty() {
                section(ui, fit, "Best in the group");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(fit.len(10.0));
                    for tag in &data.tags {
                        chip(ui, fit, tag, kit::pal::amber(), 38.0, 15.0);
                    }
                });
            }
            if !data.games.is_empty() {
                section(ui, fit, "Best games");
                for (name, result) in &data.games {
                    let (row, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), fit.len(62.0)),
                        Sense::hover(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Label,
                            true,
                            format!("{name}: {result}"),
                        )
                    });
                    let row_fit = Fit::new(row.min, fit.k);
                    let wide = row.width() / fit.k;
                    row_fit.text(
                        ui.painter(),
                        0.0,
                        31.0,
                        Align::Min,
                        text_medium,
                        21.0,
                        kit::pal::text(),
                        name,
                    );
                    row_fit.words(
                        ui.painter(),
                        wide,
                        31.0,
                        Align::Max,
                        mono_bold,
                        17.0,
                        0.0,
                        kit::pal::warm_white(),
                        wide * 0.65,
                        result,
                    );
                    ui.painter().hline(
                        row.x_range(),
                        row.bottom() - 1.0,
                        Stroke::new(fit.len(1.5).max(1.0), kit::look().line.gamma_multiply(0.5)),
                    );
                }
            }
            if let Some(words) = &data.village {
                section(ui, fit, "Brick by Brick");
                say(ui, fit, words, 19.0, kit::pal::text_body());
            }
            if !data.feats.is_empty() {
                section(ui, fit, "Achievements");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(fit.len(8.0));
                    for &feat in &data.feats {
                        let (rect, response) =
                            ui.allocate_exact_size(fit.vec(52.0, 52.0), Sense::hover());
                        art::paint_feat(ui.painter(), rect, feat, 1.0);
                        let words = format!("{}: {}", feat.label(), feat.how());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Label, true, &words)
                        });
                        response.on_hover_text(words);
                    }
                });
            }
            section(ui, fit, "Traits");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(fit.len(10.0));
                let b = &data.dressed.buddy;
                chip(ui, fit, data.dressed.animal(), kit::accent(), 36.0, 14.0);
                chip(
                    ui,
                    fit,
                    &format!("{} glow", b.glow.label()),
                    art::glow_color(b.glow),
                    36.0,
                    14.0,
                );
                chip(
                    ui,
                    fit,
                    &format!("{} accent", b.accent.label()),
                    art::glow_color(b.accent),
                    36.0,
                    14.0,
                );
                chip(ui, fit, b.temper.label(), kit::pal::violet(), 36.0, 14.0);
                if let Some(aura) = &b.aura {
                    chip(
                        ui,
                        fit,
                        &format!("Aura · {}", aura.shape.label()),
                        kit::pal::mint(),
                        36.0,
                        14.0,
                    );
                }
            });
            if let Some(pc) = &data.pc {
                let own = data.key.is_empty();
                section(ui, fit, if own { "Your PC" } else { "Their PC" });
                let facts: Vec<String> = pc_rows(pc).into_iter().map(|r| r.1).collect();
                if !facts.is_empty() {
                    say(ui, fit, &facts.join(", "), 19.0, kit::pal::text_body());
                }
                let score = format!("PC, {}, {} of 1000", pc.tier(), pc.score());
                let response = say(
                    ui,
                    fit,
                    &format!("{} · {} of 1000", pc.tier(), pc.score()),
                    17.0,
                    kit::pal::mint(),
                );
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &score));
                response.on_hover_text("The graphics card counts most.");
            }
            if let Some(shells) = data.shells.filter(|s| *s > Shells::ZERO) {
                section(ui, fit, "Your shells");
                // One long word: it may break anywhere, onto more lines.
                let mut digits = egui::text::LayoutJob::simple(
                    kit::roll::written(ui.ctx(), shells),
                    fit.font(text, 24.0),
                    kit::pal::warm_white(),
                    ui.available_width(),
                );
                digits.wrap.break_anywhere = true;
                let response = ui.add(egui::Label::new(digits).sense(Sense::click()));
                if response.clicked() {
                    kit::roll::switch(ui.ctx());
                }
                let hint = kit::roll::hint(ui.ctx());
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{}\n{hint}", shells.words()));
            }
            if !data.friends_see.is_empty() {
                section(ui, fit, "What friends see");
                for words in &data.friends_see {
                    say(ui, fit, words, 17.0, kit::pal::muted());
                }
                say(
                    ui,
                    fit,
                    "Change it in Settings > What friends can see.",
                    17.0,
                    kit::pal::muted(),
                );
            }
            ui.add_space(fit.len(12.0));
        });
    flip
}

/// The first big number: a buddy is at least a day old.
fn days_together(days: u32) -> (String, &'static str) {
    let days = days.max(1);
    (
        days.to_string(),
        if days == 1 {
            "day together"
        } else {
            "days together"
        },
    )
}

/// The achievements earned that this build knows.
fn earned(feats: &[String]) -> Vec<Feat> {
    Feat::ALL
        .iter()
        .copied()
        .filter(|f| feats.iter().any(|w| w == f.word()))
        .collect()
}

/// What their village has, so a newcomer sees a road. `None`: nothing yet, or
/// an older Banada.
fn village_words(s: &Standing) -> Option<String> {
    if s.landmarks == 0 && s.pages == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if let Some((_, name)) = s.purse.name() {
        parts.push(format!("Shells in the {name}s"));
    }
    parts.push(format!("Winter {}", s.winter.max(1)));
    parts.push(kit::plural(s.landmarks as usize, "landmark"));
    if s.pages > 0 {
        parts.push(kit::plural(s.pages as usize, "Walrus upgrade"));
    }
    Some(parts.join(" \u{b7} "))
}

/// How far they got on Polar Pulse: the Nights cleared, or else the furthest
/// they came. `None`: they haven't ridden.
fn pulse_words(rides: &[NightBest]) -> Option<String> {
    let rides = &rides[..rides.len().min(nights().len())];
    let home = rides.iter().filter(|r| r.percent >= 100);
    let cleared = home.clone().count();
    if cleared > 0 {
        let pearls: usize = home.map(|r| usize::from(r.pearls)).sum();
        let pearls = if pearls > 0 {
            format!(", {}", kit::plural(pearls, "pearl"))
        } else {
            String::new()
        };
        return Some(format!(
            "{cleared} of {} Nights cleared{pearls}",
            nights().len()
        ));
    }
    // The first of the furthest.
    let (night, ride) = rides
        .iter()
        .enumerate()
        .rev()
        .max_by_key(|(_, r)| r.percent)?;
    (ride.percent > 0).then(|| format!("{}% of {}", ride.percent, nights()[night].name))
}

/// The games they did something in, and how well.
fn best_games(snow: u32, rides: &[NightBest]) -> Vec<(&'static str, String)> {
    let rows = [
        ("Snow Run", (snow > 0).then(|| metres(snow))),
        ("Polar Pulse", pulse_words(rides)),
    ];
    let pages = [Page::SnowRun, Page::PolarPulse];
    rows.into_iter()
        .zip(pages)
        .filter(|(_, page)| !shelved_page(*page))
        .filter_map(|((n, r), _)| Some((n, r?)))
        .collect()
}

/// What is known of a PC, in the order shown.
fn pc_rows(pc: &PcCard) -> Vec<(&'static str, String)> {
    let memory = if pc.memory_gb == 0 {
        String::new()
    } else {
        format!("{} GB", pc.memory_gb)
    };
    let storage = match pc.storage {
        banada_core::pc_card::Storage::Unknown => String::new(),
        known => known.label().to_owned(),
    };
    let rows = [
        ("Processor", pc.processor.clone()),
        ("Graphics", pc.graphics.clone()),
        ("Memory", memory),
        ("Windows on", storage),
    ];
    rows.into_iter().filter(|r| !r.1.is_empty()).collect()
}

/// What the player keeps from friends, or hasn't got out yet.
fn hidden(you: &You) -> Vec<&'static str> {
    let mut lines = Vec::new();
    if !cut(Cut::PcCard) {
        if !you.shares_pc {
            lines.push("Friends don't see your PC.");
        } else if you.pc.is_none() {
            lines.push("Your PC shows up in a moment.");
        }
    }
    if !cut(Cut::PackActivity) {
        if !you.shares_news {
            lines.push("Friends don't see what you install or update.");
        } else if you.offline {
            lines
                .push("While you appear offline, friends don't see what you installed or updated.");
        }
    }
    if !you.shares_song {
        lines.push("Friends don't see what you listen to.");
    }
    if lines.is_empty() {
        lines.push("This card is what friends see of you.");
    }
    lines
}

/// What `me` leads in among `people` (each their standing and best Snow Run):
/// only with at least three known in it, and nobody level with them.
pub(super) fn best_in_group(people: &[(Option<Standing>, u32)], me: usize) -> Vec<&'static str> {
    fn leads<T: Ord>(values: Vec<Option<T>>, me: usize) -> bool {
        let Some(Some(mine)) = values.get(me) else {
            return false;
        };
        values.iter().flatten().count() >= 3
            && values
                .iter()
                .enumerate()
                .all(|(i, v)| i == me || v.as_ref().is_none_or(|v| v < mine))
    }
    let of = |f: fn(&Standing) -> (u32, u32, u32)| {
        people
            .iter()
            .map(|p| p.0.as_ref().map(f))
            .collect::<Vec<_>>()
    };
    let mine = people.get(me).and_then(|p| p.0);
    let mut tags = Vec::new();
    if mine.is_some_and(|s| s.purse > Shells::ZERO)
        && leads(people.iter().map(|p| p.0.map(|s| s.purse)).collect(), me)
    {
        tags.push("Richest");
    }
    if leads(of(|s| (s.prestige, s.master, s.level)), me) {
        tags.push("Highest level");
    }
    if mine.is_some_and(|s| s.things > 0) && leads(of(|s| (s.things, 0, 0)), me) {
        tags.push("Most things");
    }
    if !shelved_page(Page::SnowRun)
        && leads(
            people.iter().map(|p| (p.1 > 0).then_some(p.1)).collect(),
            me,
        )
    {
        tags.push("Longest Snow Run");
    }
    tags
}

/// The visit button's words, whether it can be pressed, and the line under it.
fn button(mine: &str, hidden: bool, how: Option<Sent>) -> (String, bool, Option<&'static str>) {
    let send = format!("Send {mine} to visit");
    if hidden {
        return (send, false, Some("Not while you appear offline."));
    }
    match how {
        None => (send, true, None),
        Some(Sent::Sending) => ("On the way…".to_owned(), false, None),
        Some(Sent::Ok) => (
            "Sent".to_owned(),
            false,
            Some("It will turn up at their door."),
        ),
        Some(Sent::Already) => (send, false, Some("Not again until tomorrow.")),
        Some(Sent::No) => (send, false, Some("Not possible right now.")),
        Some(Sent::Unsupported) => (send, false, Some("The server can't do visits yet.")),
        Some(Sent::Failed) => (send, true, Some("The server didn't answer. Try again?")),
        Some(Sent::NoTreat) => (send, true, Some("Their Banada can't take treats yet.")),
        Some(Sent::Enough) => (send, true, Some("No more treats this week.")),
    }
}

/// The buttons that send the buddy over with a treat: the words, and whether
/// there are shells and treats left for it. `None` when a visit can't go now,
/// or their Banada can't take one.
fn treat_buttons(mine: &Outing, takes: bool, can_send: bool) -> Option<[(Treat, String, bool); 2]> {
    (takes && can_send).then(|| {
        [Treat::Sardine, Treat::Salmon].map(|treat| {
            let price = visits::price(treat);
            let words = format!("Bring {} · {}", treat.words(), Shells::from(price).count());
            (treat, words, mine.treats_left > 0 && mine.shells >= price)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::{Worn, WornRank};

    #[test]
    fn a_village_is_told_in_words() {
        let s = Standing {
            purse: Shells::pow10(9),
            winter: 3,
            landmarks: 14,
            pages: 6,
            ..Standing::default()
        };
        assert_eq!(village_words(&s).as_deref(), Some("Shells in the billions \u{b7} Winter 3 \u{b7} 14 landmarks \u{b7} 6 Walrus upgrades"));
        assert_eq!(village_words(&Standing::default()), None);
    }
    use super::super::lineup::of_friend;
    use banada_core::buddy::{Buddy, Card, Friend};

    #[test]
    fn a_bare_friends_card_draws() {
        let card = Card {
            name: "Comet".into(),
            buddy: Buddy::of("Kim"),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        let kim = friend(card, None);
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let outing = Outing {
            name: "Pixel",
            hidden: false,
            how: &|_| None,
            shells: 0,
            treats_left: 0,
        };
        for size in [vec2(960.0, 660.0), vec2(600.0, 500.0)] {
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let (keep, sent) = card_of(ui.ctx(), &kim, &outing);
                    assert!(keep && sent.is_none());
                });
                out.textures_delta.clear();
                assert!(out.shapes.len() > 10);
            }
        }
    }

    fn friend(card: Card, standing: Option<Standing>) -> Friend {
        Friend {
            key: "kim".into(),
            owner: String::new(),
            card,
            here: false,
            treats: false,
            status: None,
            pc: None,
            news: None,
            song: None,
            jam: None,
            crown: false,
            spot: vec![],
            at_table: false,
            at_holdem: false,
            tusk: false,
            night_crown: false,
            standing,
            holds: vec![],
            at: None,
        }
    }

    #[test]
    fn a_worn_rank_shows_but_the_real_one_is_ranked() {
        let rank = WornRank {
            level: 40,
            prestige: 2,
            master: 0,
            envelope: None,
        };
        let worn = Worn {
            alien: true,
            rank: Some(rank),
            ..Worn::default()
        };
        let card = Card {
            name: "Comet".into(),
            buddy: Buddy::of("Kim"),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: Some(worn),
            pulse: vec![],
        };
        let kim = friend(
            card,
            Some(Standing {
                level: 3,
                things: 7,
                ..Standing::default()
            }),
        );
        let place = of_friend(&kim, false, 100);
        let shown = CardData::of(&place, None, &[]).standing.unwrap();
        assert_eq!((shown.level, shown.prestige, shown.things), (40, 2, 7));
        // What the plates read, and what the group is ranked by.
        assert_eq!((place.shown(), place.standing), (Some(shown), kim.standing));
        assert!(CardData::of(&place, None, &[]).line.contains("alien"));
    }

    fn card_of(
        ctx: &egui::Context,
        friend: &Friend,
        outing: &Outing,
    ) -> (bool, Option<Option<Treat>>) {
        card(ctx, &of_friend(friend, false, 100), None, &[], true, outing)
    }

    #[test]
    fn the_best_of_the_group_needs_three_and_no_tie() {
        let of = |level, prestige, purse: u32, things| {
            Some(Standing {
                level,
                prestige,
                master: 0,
                purse: purse.into(),
                things,
                envelope: None,
                ..Standing::default()
            })
        };
        let people = [
            (of(5, 1, 900, 3), 200),
            (of(40, 0, 100, 3), 100),
            (of(2, 0, 50, 1), 0),
            (None, 900),
        ];
        // A prestige beats any level; a tie in things is nobody's.
        assert_eq!(best_in_group(&people, 0), ["Richest", "Highest level"]);
        assert_eq!(best_in_group(&people, 1), Vec::<&str>::new());
        // Snow Run is put away: nobody is told of it.
        assert!(best_in_group(&people, 3).is_empty());
        // Only two known.
        assert!(best_in_group(&people[..2], 0).is_empty());
        assert!(best_in_group(&[(of(1, 0, 0, 0), 0), (None, 0), (None, 0)], 0).is_empty());
    }

    #[test]
    fn nothing_is_said_of_a_number_that_is_nothing() {
        let card = Card {
            name: "Comet".into(),
            buddy: Buddy::of("Kim"),
            days: 1,
            hat: None,
            best: 0,
            extra: 0,
            feats: vec![],
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        let kim = friend(card.clone(), Some(Standing::default()));
        assert_eq!(
            CardData::of(&of_friend(&kim, false, 100), None, &[]).numbers,
            [("1".to_owned(), "day together")]
        );
        let card = Card {
            feats: vec![Feat::ALL[0].word().into(), Feat::ALL[1].word().into()],
            ..card
        };
        let kim = friend(card, None);
        let numbers = CardData::of(&of_friend(&kim, false, 100), None, &[]).numbers;
        assert_eq!(
            numbers[1],
            (
                format!(
                    "2 of {}",
                    feats_shown(&[Feat::ALL[0], Feat::ALL[1]]).count()
                ),
                "achievements"
            )
        );
        assert_eq!(
            (played_words(0), played_words(59), played_words(15_600)),
            (None, Some("59 min".into()), Some("260 h".into()))
        );
    }

    /// Every shape, front and back, for a friend and for yourself, at the
    /// smallest window and a large one.
    #[test]
    fn every_shape_draws() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let settings = crate::services::settings::SettingsStore::open(None).0;
        let mut own = CardData::own(settings.get(), &IglooSave::default());
        (own.name, own.holds) = ("Biscuit".into(), vec!["night".into()]);
        let foot = Foot::Own(OwnFoot::of(
            &IglooSave::default(),
            own.dressed.buddy.species,
        ));
        for size in [vec2(960.0, 660.0), vec2(3440.0, 1440.0)] {
            for (shape, at) in [
                (Shape::Standing, CARD),
                (Shape::LyingDown, LYING),
                (Shape::Strip, STRIP),
            ] {
                for flipped in [false, true] {
                    let state = State {
                        key: String::new(),
                        play: Play::Wave,
                        since: 0.0,
                        clicks: 0,
                        flipped,
                        turned: -TURN,
                    };
                    ctx.data_mut(|d| d.insert_temp(state_id(), state));
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| {
                        let drawn = show(
                            ui,
                            Fit::new(egui::Pos2::ZERO, 0.6),
                            Rect::from_min_size(egui::Pos2::ZERO, at),
                            shape,
                            &own,
                            &foot,
                            How::default(),
                        );
                        assert!(drawn.pressed.is_none());
                    });
                    out.textures_delta.clear();
                    assert!(out.shapes.len() > 10, "{shape:?} {flipped}");
                }
            }
        }
    }

    /// A friend's card with everything on it and the longest words.
    fn full_friend() -> Friend {
        let name = "Bartholomew Snowdrop".to_owned();
        let feats = Feat::ALL.iter().map(|f| f.word().to_owned()).collect();
        let card = Card {
            name,
            buddy: Buddy::of("Kim"),
            days: 4000,
            hat: None,
            best: 123_456,
            extra: 0,
            feats,
            grown: None,
            night: None,
            worn: None,
            pulse: vec![],
        };
        let standing = Standing {
            level: 50,
            prestige: 4,
            purse: Shells::PURSE,
            winter: 12,
            landmarks: 40,
            pages: 30,
            ..Standing::default()
        };
        let holds = ["night", "chess", "cards"].map(str::to_owned).to_vec();
        Friend {
            owner: "Maximiliana".into(),
            here: true,
            treats: true,
            holds,
            ..friend(card, Some(standing))
        }
    }

    fn turned(ctx: &egui::Context, key: &str, flipped: bool) {
        let state = State {
            key: key.into(),
            play: Play::Wave,
            since: 0.0,
            clicks: 0,
            flipped,
            turned: -TURN,
        };
        ctx.data_mut(|d| d.insert_temp(state_id(), state));
    }

    #[test]
    fn the_modal_fits_every_window() {
        let kim = full_friend();
        let outing = Outing {
            name: "Maximiliana Wintrop",
            hidden: false,
            how: &|_| Some(Sent::Enough),
            shells: 9000,
            treats_left: 3,
        };
        for flipped in [false, true] {
            crate::shell::sizes::fits("A friend's card", |ui| {
                turned(ui.ctx(), "kim", flipped);
                card_of(ui.ctx(), &kim, &outing);
            });
        }
    }

    #[test]
    fn every_shape_fits_every_window() {
        let settings = crate::services::settings::SettingsStore::open(None).0;
        let igloo = IglooSave {
            shells: Shells::PURSE,
            ..IglooSave::default()
        };
        let mut own = CardData::own(settings.get(), &igloo);
        (own.name, own.doing) = (
            "Bartholomew Snowdrop".into(),
            Some("Pottering by the door".into()),
        );
        let foot = Foot::Own(OwnFoot::of(&igloo, own.dressed.buddy.species));
        for (shape, at) in [
            (Shape::Standing, CARD),
            (Shape::LyingDown, LYING),
            (Shape::Strip, STRIP),
        ] {
            for flipped in [false, true] {
                crate::shell::sizes::fits(&format!("{shape:?}, flipped {flipped}"), |ui| {
                    turned(ui.ctx(), "", flipped);
                    egui::CentralPanel::default().show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            // As a page draws it: at its sheet's scale, no wider than the page.
                            let k = Fit::page(ui).fit.k.min(ui.available_width() / at.x);
                            let (rect, _) = ui.allocate_exact_size(at * k, Sense::hover());
                            show(
                                ui,
                                Fit::new(rect.min, k),
                                Rect::from_min_size(Pos2::ZERO, at),
                                shape,
                                &own,
                                &foot,
                                How::default(),
                            );
                        });
                    });
                });
            }
        }
    }

    #[test]
    fn your_level_and_what_the_next_one_is_come_from_one_place() {
        let settings = crate::services::settings::SettingsStore::open(None).0;
        let mut igloo = IglooSave::default();
        igloo.rank.level = 23;
        let own = CardData::own(settings.get(), &igloo);
        assert_eq!(
            (
                own.standing.map(|s| s.level),
                OwnFoot::of(&igloo, own.dressed.buddy.species).level
            ),
            (Some(23), 24)
        );
    }

    #[test]
    fn polar_pulse_in_plain_words() {
        let ride = |percent, pearls| NightBest {
            aurora: false,
            percent,
            pearls,
        };
        assert_eq!(pulse_words(&[]), None);
        assert_eq!(pulse_words(&[ride(0, 0)]), None);
        assert_eq!(
            pulse_words(&[ride(62, 0), ride(62, 0)]).unwrap(),
            format!("62% of {}", nights()[0].name)
        );
        assert_eq!(
            pulse_words(&[ride(100, 3), ride(100, 1), ride(62, 0)]).unwrap(),
            "2 of 6 Nights cleared, 4 pearls"
        );
    }

    #[test]
    fn a_pc_leaves_out_what_is_unknown() {
        let rows = pc_rows(&PcCard {
            processor: "Ryzen".into(),
            memory_gb: 16,
            ..PcCard::default()
        });
        assert_eq!(
            rows,
            [
                ("Processor", "Ryzen".to_owned()),
                ("Memory", "16 GB".to_owned())
            ]
        );
        assert!(pc_rows(&PcCard::default()).is_empty());
    }

    #[test]
    fn the_send_button_says_how_it_went() {
        assert_eq!(
            button("Biscuit", false, None),
            ("Send Biscuit to visit".into(), true, None)
        );
        assert!(
            !button("Biscuit", true, None).1,
            "appearing offline keeps it home"
        );
        for how in [
            Sent::Sending,
            Sent::Ok,
            Sent::Already,
            Sent::No,
            Sent::Unsupported,
        ] {
            assert!(!button("Biscuit", false, Some(how)).1, "{how:?}");
        }
        assert!(button("Biscuit", false, Some(Sent::Failed)).1);
    }
}
