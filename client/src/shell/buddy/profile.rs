//! A friend's card, opened from the lineup on Home: who they are, their buddy
//! large on the left, and on the right their level, what they are doing, a few
//! numbers, trophies, achievements, best games and their PC, folded. A part
//! with nothing in it is left out whole. The player's own card is the same
//! one, as friends get it.

use banada_core::{
    buddy::{Feat, NightBest, Standing},
    pc_card::PcCard,
    shells::Shells,
    visit::Treat,
};
use banada_ui::{self as kit, buddy as art, buddy3d, space, sprite::{Play, Pose}, text_strong};
use eframe::egui::{self, pos2, vec2, Align, Align2, Layout, Rect, RichText, Sense, Stroke};

use super::{
    lineup::{cocoa_line, note, Outing, Place, You},
    village_row,
};
use crate::{
    games::{pulse::level::nights, visits},
    services::friends::Sent,
    shell::{
        games::{levels, room::shelf},
        snow_run::metres,
    },
};

/// The card, at its widest.
const WIDTH: f32 = 880.0;
/// From this width the buddy has a column of its own.
const TWO_COLUMNS: f32 = 860.0;
/// The buddy's column.
const LEFT: f32 = 372.0;
/// The card's rounded corners.
const ROUND: u8 = 18;
/// The card of a friend there is little to say about: one column.
const NARROW: f32 = 460.0;
/// The tallest the card's body gets.
const HEIGHT: f32 = 560.0;
/// The same without a level: there is less beside the buddy then.
const LOWER: f32 = 450.0;
/// Under the buddy's name: its two lines.
const WORDS: f32 = 56.0;
/// The room over the ground that an aura asks for, in the buddy's heights.
const AURA: f32 = 1.4;
/// A buddy's own height, the youngest and an elder.
const YOUNG: f32 = 215.0;
const OLD: f32 = 260.0;
/// How far in the edges of its column fade.
const FADE: f32 = 36.0;
/// The level's emblem.
const EMBLEM: f32 = 160.0;
/// An achievement, and how many are shown before "+5".
const FEAT: f32 = 36.0;
const FEATS: usize = 12;
/// What a click on the buddy plays, one after the other.
const MOVES: [Play; 3] = [Play::Happy, Play::Special, Play::Wave];

/// What the card remembers while it is open.
#[derive(Clone)]
struct Open {
    /// Whose card.
    key: String,
    /// What the buddy does, and since when.
    play: Play,
    since: f64,
    clicks: usize,
    /// The PC is unfolded.
    pc: bool,
}

fn state_id() -> egui::Id {
    egui::Id::unique("friend-card-state")
}

/// The card closed: the next one starts afresh.
pub(super) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Open>(state_id()));
}

/// The card over the page. `you`: it is the player's own. `tags`: what they
/// lead the group in. Returns whether it stays open, and what was pressed to
/// send.
pub(super) fn card(ctx: &egui::Context, place: &Place, you: Option<&You>, tags: &[&str], moves: bool, outing: &Outing) -> (bool, Option<Option<Treat>>) {
    let kept = ctx.data(|d| d.get_temp::<Open>(state_id())).filter(|o| o.key == place.key);
    let fresh = kept.is_none();
    let mut open = kept.unwrap_or_else(|| Open { key: place.key.to_owned(), play: Play::Wave, since: ctx.input(|i| i.time), clicks: 0, pc: false });
    let visit = (!place.key.is_empty()).then(|| button(outing.name, outing.hidden, (outing.how)(place.key)));
    let treats = visit.as_ref().and_then(|v| treat_buttons(outing, place.treats, v.1));

    let screen = ctx.content_rect();
    let widest = if says_little(place, you) { NARROW } else { WIDTH };
    let width = widest.min(screen.width() - 64.0) - 2.0 * space::L;
    let glow = art::glow_color(place.card.buddy.glow);
    let frame = egui::Frame::new().fill(kit::look().ground).corner_radius(ROUND).inner_margin(space::L as i8);
    // The footer's height as last drawn: the body gets the rest.
    let below = egui::Id::unique("friend-card-footer");
    let footer_was: f32 = ctx.data(|d| d.get_temp(below)).unwrap_or(64.0);
    let height = (screen.height() - 64.0 - 2.0 * space::L - footer_was).clamp(200.0, if place.standing.is_some() { HEIGHT } else { LOWER });

    let modal = egui::Modal::new(egui::Id::unique("friend-card-window")).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        let scroll = |salt: &str, max: f32| {
            let area = egui::ScrollArea::vertical().id_salt(salt.to_owned()).max_height(max).auto_shrink([false, false]);
            if fresh { area.vertical_scroll_offset(0.0) } else { area }
        };
        if width + 2.0 * space::L >= TWO_COLUMNS {
            ui.allocate_ui_with_layout(vec2(width, height), Layout::left_to_right(Align::Min), |ui| {
                let (left, _) = ui.allocate_exact_size(vec2(LEFT, height), Sense::hover());
                buddy_column(ui, left, place, &mut open, moves);
                ui.add_space(space::M);
                let rest = ui.available_width();
                ui.allocate_ui_with_layout(vec2(rest, height), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(rest);
                    ui.set_height(height);
                    // The name stays put; the rest scrolls under it.
                    let top = ui.cursor().top();
                    who(ui, place, you);
                    let used = ui.cursor().top() - top;
                    scroll("friend-card-right", height - used).show(ui, |ui| {
                        ui.set_width(rest - space::M);
                        parts(ui, place, you, tags, &mut open);
                    });
                });
            });
        } else {
            scroll("friend-card-whole", height).show(ui, |ui| {
                let wide = width - space::M;
                ui.set_width(wide);
                who(ui, place, you);
                let (top, _) = ui.allocate_exact_size(vec2(wide, 340.0), Sense::hover());
                buddy_column(ui, Rect::from_center_size(top.center(), vec2(LEFT.min(wide), top.height())), place, &mut open, moves);
                parts(ui, place, you, tags, &mut open);
            });
        }
        let top = ui.cursor().top();
        let pressed = footer(ui, outing, visit.as_ref(), treats.as_ref());
        (pressed, ui.min_rect().bottom() - top)
    });
    let ((close, send), footer_is) = modal.inner;
    if (footer_is - footer_was).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(below, footer_is));
        ctx.request_repaint();
    }
    let rect = modal.response.rect;
    // `neon_rect` with round corners: the same line, wider and fainter.
    let painter = ctx.layer_painter(modal.response.layer_id);
    for (wide, seen) in [(9.0, 0.05), (5.0, 0.12), (1.5, 1.0)] {
        painter.rect_stroke(rect, ROUND, Stroke::new(wide, glow.gamma_multiply(if wide > 2.0 { seen * kit::look().glow } else { seen })), egui::StrokeKind::Middle);
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), open));
    (!(close || modal.should_close()), send)
}

/// Nothing to put beside the buddy but the name: an older Banada, or somebody
/// new who shares nothing.
fn says_little(place: &Place, you: Option<&You>) -> bool {
    let quiet = place.song.is_none() && place.news.is_none() && place.cocoa.is_empty() && !place.court;
    let c = place.card;
    you.is_none() && place.standing.is_none() && place.pc.is_none() && quiet && place.holds.is_empty() && earned(&c.feats).is_empty() && c.best == 0 && pulse_words(&c.pulse).is_none()
}

/// How tall the buddy is drawn: nearly the same at every age, so that each
/// fills the stage. `tall`: how far it reaches above its feet, in its own
/// heights. `stage`: the room over the ground.
fn own_height(relative: f32, tall: f32, stage: f32) -> f32 {
    let age = ((relative - 0.5) / 0.7).clamp(0.0, 1.0);
    let own = (YOUNG + (OLD - YOUNG) * age) * (0.92 / tall).min(1.0);
    own.min((stage - space::S) / tall.max(0.92))
}

/// The buddy, large and living, with its trophy and what is at its spot, and
/// its name under the ground.
fn buddy_column(ui: &mut egui::Ui, rect: Rect, place: &Place, open: &mut Open, moves: bool) {
    let dressed = place.dressed();
    let glow = art::glow_color(dressed.buddy.glow);
    // An aura may reach over the margins, to the card's edge.
    let painter = ui.painter().with_clip_rect(rect.expand2(vec2(space::L - 4.0, 0.0)).intersect(ui.clip_rect().expand(space::L - 4.0)));
    let relative = dressed.relative_size();
    let own = own_height(relative, buddy3d::tall(&dressed), rect.height() - WORDS - 64.0);
    // Its name goes under the rings an aura draws on the ground.
    let name_down = own * 0.2 + 16.0;
    // In the middle of the column, with room over it for an aura.
    let spare = (rect.height() - own * AURA - name_down - WORDS).max(0.0);
    let ground = (rect.top() + spare / 2.0 + own * AURA).min(rect.bottom() - name_down - WORDS);
    let foot = pos2(rect.center().x, ground);
    kit::paint::glow(&painter, foot - vec2(0.0, own * 0.45), own * 0.85, glow.gamma_multiply(0.22));
    kit::paint::neon_line(&painter, vec![pos2(rect.left() + space::S, ground), pos2(rect.right() - space::S, ground)], 1.5, glow);

    // It lives also while they are away.
    let time = super::alive(ui, &dressed, moves);
    let play = time.and_then(|t| {
        let into = t - open.since;
        (into >= 0.0 && into < buddy3d::length(&dressed, open.play)).then_some((open.play, into))
    });
    art::paint_stage(&painter, &dressed, super::standing(&dressed, foot, own), own / relative, Pose { play, ..Pose::default() }, time);

    // What an aura has beyond the column fades out instead of being cut off.
    let clip = painter.clip_rect();
    let ground_color = kit::look().ground;
    for side in [clip.left(), clip.right() - FADE] {
        let edge = Rect::from_min_size(pos2(side, clip.top()), vec2(FADE, clip.height()));
        let left = side == clip.left();
        kit::paint::gradient_rect(&painter, edge, 0.0, false, |t| ground_color.gamma_multiply(if left { 1.0 - t } else { t }));
    }
    let over = Rect::from_min_size(clip.min, vec2(clip.width(), FADE));
    kit::paint::gradient_rect(&painter, over, 0.0, true, |t| ground_color.gamma_multiply(1.0 - t));

    let trophy = shelf::in_hand(place.holds, place.tusk).is_some();
    shelf::paint_in_hand(&painter, pos2(rect.right() - 40.0, ground), 64.0, place.holds, place.tusk);
    // A thing in each lower corner, where the buddy leaves room.
    let size = 1.2;
    let room = rect.width() / 2.0 - own * 0.4;
    if room >= village_row::THING * size {
        let at = [rect.left() + 32.0, rect.right() - 32.0];
        let free = if trophy { 1 } else { 2 };
        for (thing, x) in place.spot.iter().filter(|d| !d.on_igloo()).take(free).zip(at) {
            village_row::paint_thing(&painter, *thing, x, ground, size, glow);
        }
    }

    let hit = Rect::from_center_size(foot - vec2(0.0, own * 0.45), vec2(own * 0.8, own * 0.9));
    let response = ui.interact(hit, ui.scope_id().with("say-hi"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Say hi"));
    if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Say hi").clicked() {
        open.play = MOVES[open.clicks % MOVES.len()];
        open.clicks += 1;
        open.since = ui.input(|i| i.time);
    }

    let b = dressed.buddy;
    // "Elder megalodon" says it already.
    let (age, species) = (dressed.age_name(), b.species.label());
    let kind = if age.to_lowercase().contains(&species.to_lowercase()) { age } else { format!("{age} · {species}") };
    // The rank stands before the name where the whole name still fits.
    let (font, color) = (text_strong(20.0), kit::pal::warm_white());
    let name = painter.layout_no_wrap(place.card.name.clone(), font.clone(), color);
    let mark = place.standing.as_ref().map(|s| levels::rank_mark(&painter, b.species, s, font, color)).filter(|m| m.width() + name.size().x <= rect.width() - 16.0);
    let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
    let left = foot + vec2(-(before + name.size().x) / 2.0, name_down);
    let bar = mark.and_then(|m| m.paint(&painter, left));
    painter.galley(left + vec2(before, -name.size().y / 2.0), name, color);
    levels::classified_hover(ui, bar);
    let lines = [
        (kind, kit::text(14.0), kit::pal::muted(), 28.0),
        (format!("Day {} together · {}", place.card.days.max(1), b.temper.label().to_lowercase()), kit::text(14.0), kit::pal::muted(), 48.0),
    ];
    for (words, font, color, down) in lines {
        painter.text(foot + vec2(0.0, name_down + down), Align2::CENTER_CENTER, words, font, color);
    }
}

/// `words` in the script, cut short where there is no room for all of it.
fn name_title(ui: &mut egui::Ui, words: &str) {
    let room = ui.available_width() - space::M;
    let wide = |ui: &egui::Ui, w: &str| ui.painter().layout_no_wrap(w.to_owned(), kit::script(40.0), kit::pal::warm_white()).size().x;
    let mut shown = words.to_owned();
    let mut letters: Vec<char> = words.chars().collect();
    while wide(ui, &shown) > room && letters.pop().is_some() {
        shown = format!("{}...", letters.iter().collect::<String>().trim_end());
    }
    kit::script_title(ui, &shown, 40.0);
}

/// Whose card it is, and whether they are online.
fn who(ui: &mut egui::Ui, place: &Place, you: Option<&You>) {
    name_title(ui, place.owner);
    let online = place.here && !you.is_some_and(|y| y.offline);
    let color = if online { kit::pal::mint() } else { kit::pal::muted() };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(space::XS);
        kit::dot(ui, color, space::S);
        ui.add_space(space::S + space::XS);
        ui.label(RichText::new(if online { "Online now" } else { "Not online right now" }).color(color));
        if let Some(doing) = place.doing().filter(|_| online) {
            ui.label(RichText::new(format!(" · {doing}")).color(kit::pal::text()));
        }
    });
}

/// A part's label, with room above it.
fn section(ui: &mut egui::Ui, label: &str) {
    ui.add_space(space::M);
    kit::section_label(ui, label);
    ui.add_space(space::XS);
}

/// Everything under the name, top to bottom.
fn parts(ui: &mut egui::Ui, place: &Place, you: Option<&You>, tags: &[&str], open: &mut Open) {
    if let Some(standing) = &place.standing {
        ui.add_space(space::M);
        rank(ui, standing, place.card.buddy.species);
    }
    right_now(ui, place, you);
    numbers(ui, place, you.is_some());
    if let Some(words) = place.standing.as_ref().and_then(village_words) {
        section(ui, "Brick by Brick");
        muted(ui, &words);
    }
    if !tags.is_empty() {
        section(ui, "Best in the group");
        ui.horizontal_wrapped(|ui| {
            for tag in tags {
                kit::tag(ui, tag, kit::pal::amber());
            }
        });
    }
    shelf::row(ui, place.holds);
    achievements(ui, &place.card.feats);
    best_games(ui, place.card.best, &place.card.pulse);
    if let Some(pc) = place.pc {
        pc_line(ui, pc, &mut open.pc);
    }
    if let Some(you) = you {
        section(ui, "What friends see");
        for words in hidden(you) {
            muted(ui, words);
        }
        muted(ui, "Change it in Settings > What friends can see.");
    }
    ui.add_space(space::S);
}

/// The level, the proud spot: the emblem, and the words beside it.
fn rank(ui: &mut egui::Ui, standing: &Standing, species: banada_core::buddy::Species) {
    let rank = levels::rank_of(standing);
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(EMBLEM), Sense::hover());
        levels::emblem(ui.painter(), rect, &rank);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, levels::words(standing)));
        ui.add_space(space::S);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            let master = rank.is_master();
            ui.add_space(if master || rank.prestige() == 0 { 34.0 } else { 20.0 });
            let title = if master { "Prestige Master".to_owned() } else { format!("Level {}", rank.level()) };
            ui.label(RichText::new(title).font(text_strong(28.0)).color(kit::pal::warm_white()));
            let under = match () {
                _ if master => Some(kit::plural(rank.master as usize, "level")),
                _ if rank.prestige() > 0 => Some(format!("Prestige {}", rank.prestige())),
                _ => None,
            };
            if let Some(under) = under {
                ui.label(RichText::new(under).font(text_strong(16.0)).color(kit::pal::amber()));
            }
            if !master {
                ui.horizontal(|ui| {
                    let (bar, _) = ui.allocate_exact_size(vec2(160.0, space::M), Sense::hover());
                    ui.painter().line_segment([bar.left_center(), bar.right_center()], Stroke::new(3.0, kit::look().track));
                    let full = (rank.level() as f32 / Standing::TOP as f32).min(1.0);
                    kit::paint::neon_line(ui.painter(), vec![bar.left_center(), bar.left_center() + vec2(bar.width() * full, 0.0)], 3.0, kit::accent());
                    muted(ui, &format!("{} of {}", rank.level(), Standing::TOP));
                });
            }
            levels::service(ui, standing, species, false);
        });
    });
}

/// What is going on with them, only the lines there are.
fn right_now(ui: &mut egui::Ui, place: &Place, you: Option<&You>) {
    let by = if you.is_some() { "You" } else { place.owner };
    let cocoa = cocoa_line(&place.cocoa);
    if place.song.is_none() && place.news.is_none() && cocoa.is_none() && !place.court {
        return;
    }
    // The news may be a few days old.
    section(ui, "Lately");
    let line = |ui: &mut egui::Ui, words: String, color: egui::Color32| {
        ui.add(egui::Label::new(RichText::new(words).font(kit::text_medium(15.0)).color(color)).wrap());
    };
    if let Some(song) = place.song {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(space::M, 20.0), Sense::hover());
            note(ui.painter(), rect.center(), kit::pal::mint());
            line(ui, song.line(by), kit::pal::mint());
        });
    }
    if let Some(news) = place.news {
        line(ui, news.line(by), kit::accent());
    }
    if let Some(cocoa) = cocoa {
        line(ui, cocoa, kit::pal::amber());
    }
    if place.court {
        line(ui, "In court today. See Thaw & Order.".to_owned(), kit::pal::amber());
    }
}

/// The achievements earned that this build knows.
fn earned(feats: &[String]) -> Vec<Feat> {
    Feat::ALL.iter().copied().filter(|f| feats.iter().any(|w| w == f.word())).collect()
}

/// The big numbers, each with its label; one that is nothing is left out.
fn number_list(standing: Option<&Standing>, feats: usize) -> Vec<(String, &'static str)> {
    let mut list = Vec::new();
    if let Some(s) = standing {
        if s.purse > Shells::ZERO {
            list.push((s.purse.short(), "Shells"));
        }
        if s.things > 0 {
            list.push((s.things.to_string(), "Things bought"));
        }
    }
    if feats > 0 {
        list.push((format!("{feats} of {}", Feat::ALL.len()), "Achievements"));
    }
    list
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

/// `own`: the player's own card, where their shells are written out in full.
fn numbers(ui: &mut egui::Ui, place: &Place, own: bool) {
    let mut list = number_list(place.standing.as_ref(), earned(&place.card.feats).len());
    if let Some(s) = place.standing.as_ref().filter(|s| own && s.purse > Shells::ZERO) {
        list.retain(|(_, label)| *label != "Shells");
        ui.add_space(space::M);
        let digits = kit::roll::digits(s.purse);
        ui.add(egui::Label::new(RichText::new(digits).font(kit::mono_bold(18.0)).color(kit::pal::warm_white())).wrap());
        let under = s.purse.name().map_or_else(|| "Shells".to_owned(), |_| format!("{} shells", s.purse.words()));
        ui.label(RichText::new(under).font(kit::text(12.0)).color(kit::pal::muted()));
    }
    if list.is_empty() {
        return;
    }
    ui.add_space(space::M);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::L, space::S);
        for (value, label) in list {
            let big = ui.painter().layout_no_wrap(value.clone(), kit::mono_bold(22.0), kit::pal::warm_white());
            let small = ui.painter().layout_no_wrap(label.to_owned(), kit::text(12.0), kit::pal::muted());
            let size = vec2(big.size().x.max(small.size().x), big.size().y + small.size().y);
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {value}")));
            let under = rect.min + vec2(0.0, big.size().y);
            ui.painter().galley(rect.min, big, kit::pal::warm_white());
            ui.painter().galley(under, small, kit::pal::muted());
        }
    });
}

fn achievements(ui: &mut egui::Ui, feats: &[String]) {
    let all = earned(feats);
    if all.is_empty() {
        return;
    }
    section(ui, "Achievements");
    ui.horizontal_wrapped(|ui| {
        for &feat in all.iter().take(FEATS) {
            let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(FEAT), Sense::hover());
            art::paint_feat(ui.painter(), rect, feat, true);
            let words = format!("{}: {}", feat.label(), feat.how());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            response.on_hover_text(words);
        }
        if all.len() > FEATS {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(FEAT), Sense::hover());
            let more = format!("+{}", all.len() - FEATS);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, more, kit::mono_bold(14.0), kit::pal::muted());
        }
    });
}

/// How far they got on Polar Pulse: the Nights cleared, or else the furthest
/// they came. `None`: they haven't ridden.
fn pulse_words(rides: &[NightBest]) -> Option<String> {
    let rides = &rides[..rides.len().min(nights().len())];
    let home = rides.iter().filter(|r| r.percent >= 100);
    let cleared = home.clone().count();
    if cleared > 0 {
        let pearls: usize = home.map(|r| usize::from(r.pearls)).sum();
        let pearls = if pearls > 0 { format!(", {}", kit::plural(pearls, "pearl")) } else { String::new() };
        return Some(format!("{cleared} of {} Nights cleared{pearls}", nights().len()));
    }
    // The first of the furthest.
    let (night, ride) = rides.iter().enumerate().rev().max_by_key(|(_, r)| r.percent)?;
    (ride.percent > 0).then(|| format!("{}% of {}", ride.percent, nights()[night].name))
}

fn best_games(ui: &mut egui::Ui, snow: u32, rides: &[NightBest]) {
    let rows = [("Snow Run", (snow > 0).then(|| metres(snow))), ("Polar Pulse", pulse_words(rides))];
    if rows.iter().all(|r| r.1.is_none()) {
        return;
    }
    section(ui, "Best games");
    for (name, result) in rows.into_iter().filter_map(|(n, r)| Some((n, r?))) {
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), space::XL), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {result}")));
        let painter = ui.painter();
        painter.text(row.left_center(), Align2::LEFT_CENTER, name, kit::text_medium(15.0), kit::pal::text());
        painter.text(row.right_center(), Align2::RIGHT_CENTER, result, kit::mono(13.0), kit::pal::warm_white());
        painter.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, kit::look().line));
    }
}

/// The PC in one line; a click opens its facts.
fn pc_line(ui: &mut egui::Ui, pc: &PcCard, unfolded: &mut bool) {
    ui.add_space(space::M);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), space::XL), Sense::click());
    let words = format!("PC, {}, {} of 1000", pc.tier(), pc.score());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *unfolded = !*unfolded;
        if *unfolded {
            response.scroll_to_me(Some(Align::Min));
        }
    }
    let color = if response.hovered() { kit::accent() } else { kit::pal::muted() };
    // A small arrow, drawn: to the right when folded, down when open.
    let c = pos2(row.left() + 6.0, row.center().y);
    let arrow = if *unfolded { [vec2(-5.0, -2.0), vec2(0.0, 3.0), vec2(5.0, -2.0)] } else { [vec2(-2.0, -5.0), vec2(3.0, 0.0), vec2(-2.0, 5.0)] };
    ui.painter().add(egui::Shape::line(arrow.map(|a| c + a).to_vec(), Stroke::new(1.5, color)));
    let inside = Rect::from_min_max(pos2(row.left() + space::L, row.top()), row.max);
    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(Layout::left_to_right(Align::Center)));
    line.add(egui::Label::new(RichText::new("PC").font(kit::text_medium(15.0)).color(kit::pal::text())).selectable(false));
    kit::tag(&mut line, pc.tier(), kit::pal::mint());
    line.add(egui::Label::new(RichText::new(format!("{} of 1000", pc.score())).color(kit::pal::muted())).selectable(false));
    if *unfolded {
        pc_facts(ui, pc);
    }
}

/// The facts, then the score they make.
fn pc_facts(ui: &mut egui::Ui, pc: &PcCard) {
    for (what, value) in pc_rows(pc) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(92.0, 18.0), Layout::left_to_right(Align::Min), |ui| {
                ui.set_min_width(92.0);
                muted(ui, what);
            });
            ui.add(egui::Label::new(RichText::new(value).color(kit::pal::text())).wrap());
        });
    }
    ui.add_space(space::S);
    kit::progress_bar(ui, pc.score() as f32 / 1000.0, ui.available_width());
    muted(ui, "The graphics card counts most.");
}

/// What is known of a PC, in the order shown.
fn pc_rows(pc: &PcCard) -> Vec<(&'static str, String)> {
    let memory = if pc.memory_gb == 0 { String::new() } else { format!("{} GB", pc.memory_gb) };
    let storage = match pc.storage {
        banada_core::pc_card::Storage::Unknown => String::new(),
        known => known.label().to_owned(),
    };
    let rows = [("Processor", pc.processor.clone()), ("Graphics", pc.graphics.clone()), ("Memory", memory), ("Windows on", storage)];
    rows.into_iter().filter(|r| !r.1.is_empty()).collect()
}

/// What the player keeps from friends, or hasn't got out yet.
fn hidden(you: &You) -> Vec<&'static str> {
    let mut lines = Vec::new();
    if !you.shares_pc {
        lines.push("Friends don't see your PC.");
    } else if you.pc.is_none() {
        lines.push("Your PC shows up in a moment.");
    }
    if !you.shares_news {
        lines.push("Friends don't see what you install or update.");
    } else if you.offline {
        lines.push("While you appear offline, friends don't see what you installed or updated.");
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
        let Some(Some(mine)) = values.get(me) else { return false };
        values.iter().flatten().count() >= 3 && values.iter().enumerate().all(|(i, v)| i == me || v.as_ref().is_none_or(|v| v < mine))
    }
    let of = |f: fn(&Standing) -> (u32, u32, u32)| people.iter().map(|p| p.0.as_ref().map(f)).collect::<Vec<_>>();
    let mine = people.get(me).and_then(|p| p.0);
    let mut tags = Vec::new();
    if mine.is_some_and(|s| s.purse > Shells::ZERO) && leads(people.iter().map(|p| p.0.map(|s| s.purse)).collect(), me) {
        tags.push("Richest");
    }
    if leads(of(|s| (s.prestige, s.master, s.level)), me) {
        tags.push("Highest level");
    }
    if mine.is_some_and(|s| s.things > 0) && leads(of(|s| (s.things, 0, 0)), me) {
        tags.push("Most things");
    }
    if leads(people.iter().map(|p| (p.1 > 0).then_some(p.1)).collect(), me) {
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
        Some(Sent::Ok) => ("Sent".to_owned(), false, Some("It will turn up at their door.")),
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

/// The buttons under it all, always in sight. Returns whether Close was
/// pressed, and what to send.
fn footer(ui: &mut egui::Ui, outing: &Outing, visit: Option<&(String, bool, Option<&str>)>, treats: Option<&[(Treat, String, bool); 2]>) -> (bool, Option<Option<Treat>>) {
    ui.add_space(space::S);
    kit::divider(ui);
    ui.add_space(space::S);
    let (mut close, mut send) = (false, None);
    ui.horizontal(|ui| {
        if let Some((label, can, _)) = visit {
            if kit::secondary_button(ui, label, *can) {
                send = Some(None);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = kit::small_button(ui, "Close", true);
        });
    });
    if let Some(treats) = treats {
        ui.horizontal_wrapped(|ui| {
            for (treat, label, can) in treats {
                if kit::small_button(ui, label, *can) {
                    send = Some(Some(*treat));
                }
            }
            muted(ui, &match outing.treats_left {
                0 => "No treats left this week.".to_owned(),
                left => format!("{} left this week", kit::plural(left, "treat")),
            });
        });
    }
    if let Some(words) = visit.and_then(|v| v.2) {
        muted(ui, words);
    }
    (close, send)
}

fn muted(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).color(kit::pal::muted()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_village_is_told_in_words() {
        let s = Standing { purse: Shells::pow10(9), winter: 3, landmarks: 14, pages: 6, ..Standing::default() };
        assert_eq!(village_words(&s).as_deref(), Some("Shells in the billions \u{b7} Winter 3 \u{b7} 14 landmarks \u{b7} 6 Walrus upgrades"));
        assert_eq!(village_words(&Standing::default()), None);
    }
    use super::super::lineup::of_friend;
    use banada_core::buddy::{Buddy, Card, Friend};

    #[test]
    fn a_bare_friends_card_draws() {
        let card = Card { name: "Comet".into(), buddy: Buddy::of("Kim"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, pulse: vec![] };
        let kim = Friend { key: "kim".into(), owner: String::new(), card, here: false, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None };
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let outing = Outing { name: "Pixel", hidden: false, how: &|_| None, shells: 0, treats_left: 0 };
        for size in [vec2(960.0, 660.0), vec2(600.0, 500.0)] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let (keep, sent) = card_of(ui.ctx(), &kim, &outing);
                    assert!(keep && sent.is_none());
                });
                out.textures_delta.clear();
                assert!(out.shapes.len() > 10);
            }
        }
    }

    fn card_of(ctx: &egui::Context, friend: &Friend, outing: &Outing) -> (bool, Option<Option<Treat>>) {
        card(ctx, &of_friend(friend, false, 100), None, &[], true, outing)
    }

    #[test]
    fn the_best_of_the_group_needs_three_and_no_tie() {
        let of = |level, prestige, purse: u32, things| Some(Standing { level, prestige, master: 0, purse: purse.into(), things, envelope: None, ..Standing::default() });
        let people = [(of(5, 1, 900, 3), 200), (of(40, 0, 100, 3), 100), (of(2, 0, 50, 1), 0), (None, 900)];
        // A prestige beats any level; a tie in things is nobody's.
        assert_eq!(best_in_group(&people, 0), ["Richest", "Highest level"]);
        assert_eq!(best_in_group(&people, 1), Vec::<&str>::new());
        assert_eq!(best_in_group(&people, 3), ["Longest Snow Run"]);
        // Only two known.
        assert!(best_in_group(&people[..2], 0).is_empty());
        assert!(best_in_group(&[(of(1, 0, 0, 0), 0), (None, 0), (None, 0)], 0).is_empty());
    }

    #[test]
    fn nothing_is_said_of_a_number_that_is_nothing() {
        assert_eq!(number_list(None, 0), vec![]);
        assert_eq!(number_list(Some(&Standing::default()), 2), [(format!("2 of {}", Feat::ALL.len()), "Achievements")]);
    }

    #[test]
    fn polar_pulse_in_plain_words() {
        let ride = |percent, pearls| NightBest { aurora: false, percent, pearls };
        assert_eq!(pulse_words(&[]), None);
        assert_eq!(pulse_words(&[ride(0, 0)]), None);
        assert_eq!(pulse_words(&[ride(62, 0), ride(62, 0)]).unwrap(), format!("62% of {}", nights()[0].name));
        assert_eq!(pulse_words(&[ride(100, 3), ride(100, 1), ride(62, 0)]).unwrap(), "2 of 6 Nights cleared, 4 pearls");
    }

    #[test]
    fn a_pc_leaves_out_what_is_unknown() {
        let rows = pc_rows(&PcCard { processor: "Ryzen".into(), memory_gb: 16, ..PcCard::default() });
        assert_eq!(rows, [("Processor", "Ryzen".to_owned()), ("Memory", "16 GB".to_owned())]);
        assert!(pc_rows(&PcCard::default()).is_empty());
    }

    #[test]
    fn every_age_fills_the_stage() {
        assert!(own_height(0.5, 0.9, 400.0) >= 200.0);
        assert!(own_height(1.3, 0.9, 400.0) <= OLD);
        // A tall one is drawn smaller, and a low window too.
        assert!(own_height(1.0, 1.2, 400.0) * 1.2 <= OLD);
        assert!(own_height(1.0, 1.0, 180.0) <= 180.0);
    }

    #[test]
    fn the_send_button_says_how_it_went() {
        assert_eq!(button("Biscuit", false, None), ("Send Biscuit to visit".into(), true, None));
        assert!(!button("Biscuit", true, None).1, "appearing offline keeps it home");
        for how in [Sent::Sending, Sent::Ok, Sent::Already, Sent::No, Sent::Unsupported] {
            assert!(!button("Biscuit", false, Some(how)).1, "{how:?}");
        }
        assert!(button("Biscuit", false, Some(Sent::Failed)).1);
    }
}
