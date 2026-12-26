//! The words on the table: the heading, the clocks, the totals on the cards,
//! the result and the tags under hands, what Mr. Walrus says and the recent
//! results.

use banada_core::blackjack::{self as rules, Card};
use banada_core::shells::Shells;
use banada_ui as kit;
use eframe::egui::{self, epaint::Shadow, pos2, text::LayoutJob, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use super::{
    draw::{self, ink, rgb, rgba, Xf},
    motion,
    places::{Fan, Places},
    endcard, shoe, Scene,
};
use crate::shell::games::tabletop::{self as top, Type, LEAST_LABEL, LEAST_WORDS};

/// Mono, `units` high, with `spacing` of its size between letters.
pub(in crate::shell::games) fn mono(places: &Places, units: f32, spacing: f32, caps: bool) -> Type {
    Type { font: kit::mono_bold(places.label(units)), spacing, floor: LEAST_LABEL, glow: false, caps }
}

/// A sentence in DM Sans.
pub(in crate::shell::games) fn sans(places: &Places, units: f32) -> Type {
    Type { font: kit::text_medium(places.font(units)), spacing: 0.0, floor: LEAST_WORDS, glow: false, caps: false }
}

/// One line, its `align` point at (`x`, `y`) in units, `room` units wide.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell::games) fn line(painter: &Painter, places: &Places, x: f32, y: f32, align: Align2, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    top::words(painter, places.at(pos2(x, y)), align, places.len(room), words, style, color)
}

/// How a hand or a result went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Tone {
    Win,
    Lose,
    Even,
}

impl Tone {
    /// Losses are quiet on a tag; the headline says them in coral.
    pub fn color(self) -> Color32 {
        match self {
            Tone::Win => ink::MINT,
            Tone::Lose => ink::MUTED,
            Tone::Even => ink::CYAN,
        }
    }
}

/// "Place your bet".
pub(in crate::shell::games) fn title(ui: &egui::Ui, places: &Places, words: &str) {
    let size = places.pick(22.0, 15.0);
    let r = line(ui.painter(), places, places.cx, places.title + size / 2.0, Align2::CENTER_CENTER, 500.0, words, &mono(places, size, 0.12, true), ink::CYAN);
    top::named(ui, r, words);
}

/// A clock running down in `bar` (units, `Places::bet_clock` or `move_clock`),
/// `left` of it still to go, 1 to 0. `says`: its name for a screen reader.
pub(in crate::shell::games) fn clock(ui: &egui::Ui, places: &Places, bar: Rect, left: f32, says: &str) {
    let painter = ui.painter();
    let whole = places.area(bar);
    let round = places.len(9.0).min(whole.height() / 2.0);
    painter.rect_filled(whole, round, rgb(0x2e3557));
    let fill = Rect::from_min_size(whole.min, vec2(whole.width() * left.clamp(0.0, 1.0), whole.height()));
    painter.with_clip_rect(fill.intersect(painter.clip_rect())).rect_filled(whole, round, ink::MINT);
    top::named(ui, whole, says);
}

/// The seconds left, beside the clock's bar. They start where the bar ends, so
/// that a figure more or less moves nothing.
pub(in crate::shell::games) fn clock_secs(ui: &egui::Ui, places: &Places, bar: Rect, secs: u64) {
    let whole = places.area(bar);
    let color = if secs <= 5 { ink::CORAL } else { ink::MINT };
    let at = pos2(whole.right() + places.len(places.pick(8.0, 6.0)), whole.center().y);
    ui.painter().text(at, Align2::LEFT_CENTER, secs.to_string(), kit::mono_bold(places.label(places.pick(15.0, 12.0))), color);
}

/// What the cards come to, as the badge writes it: "8/18" only while the hand
/// can still act (`live`) and its ace can be 1 or 11.
pub(in crate::shell::games) fn badge_words(cards: &[Card], live: bool) -> String {
    let (total, soft) = rules::total(cards);
    if live && soft && total < 21 { format!("{}/{total}", total - 10) } else { total.to_string() }
}

/// The total on the last card's corner of `fan`. It counts only the cards that
/// have arrived, which are those in `cards`. `name`: how it is told.
pub(in crate::shell::games) fn total_badge(ui: &egui::Ui, places: &Places, fan: &Fan, cards: &[Card], live: bool, dim: bool, name: &str) {
    if cards.is_empty() {
        return;
    }
    let (total, _) = rules::total(cards);
    let words = badge_words(cards, live);
    let (fill, text) = match total {
        0..=20 => (ink::WARM, ink::GROUND),
        21 => (ink::MINT, ink::GROUND),
        _ => (rgb(0x59608a), Color32::WHITE),
    };
    let shade = |c: Color32| if dim { c.lerp_to_gamma(Color32::BLACK, 0.4) } else { c };
    let painter = ui.painter();
    let font = kit::text_strong(places.font(places.pick(17.0, 13.5)));
    let galley = painter.layout_no_wrap(words.clone(), font, shade(text));
    let (least, high, pad) = places.pick((32.0, 28.0, 7.0), (25.0, 22.0, 5.0));
    let wide = places.len(least).max(galley.size().x + places.len(2.0 * pad + 4.0));
    let centre = places.at(pos2(badge_x(places, fan, wide / places.len(1.0)), fan.top + places.pick(2.0, 1.0)));
    let area = Rect::from_center_size(centre, vec2(wide, places.len(high).max(galley.size().y)));
    painter.rect(area, area.height() / 2.0, shade(fill), Stroke::new(places.len(2.0), ink::GROUND), StrokeKind::Inside);
    painter.galley(area.center() - galley.size() / 2.0, galley, shade(text));
    top::named(ui, area, &format!("{name} {}", words.replace('/', " or ")));
}

/// What a hand's total covers, in units, at its widest ("10/20").
pub(in crate::shell::games) fn badge_room(places: &Places, fan: &Fan, cards: &[Card]) -> Rect {
    // Two figures fit the least width; "8/18" is about twice as wide. In a
    // small window the words shrink less than the table.
    let (total, soft) = rules::total(cards);
    let wide = if soft && total < 21 { places.pick(62.0, 50.0) } else { places.pick(34.0, 27.0) };
    let kept = places.font(places.pick(17.0, 13.5)) / places.len(places.pick(17.0, 13.5));
    let wide = wide * kept;
    Rect::from_center_size(pos2(badge_x(places, fan, wide), fan.top + places.pick(2.0, 1.0)), vec2(wide, places.pick(28.0, 22.0) * kept))
}

/// The badge's middle, `wide` units of it: on the last card's corner, moved
/// out where it would reach over that card's rank.
pub(in crate::shell::games) fn badge_x(places: &Places, fan: &Fan, wide: f32) -> f32 {
    let right = fan.x0 + fan.all();
    (right - places.pick(3.0, 2.0)).max(right - fan.w * (1.0 - RANK) + wide / 2.0)
}

/// How much of a card's width its corner rank takes ("10" the widest).
pub(in crate::shell::games) const RANK: f32 = 0.6;

/// What playing by the book just paid, said quietly under the purse, so that
/// a purse that goes up after a lost hand says why.
pub(in crate::shell::games) fn by_book(ui: &egui::Ui, places: &Places, paid: Shells) {
    let Some(purse) = top::purse_place(ui).filter(|_| paid > Shells::ZERO) else { return };
    let words = format!("Smart play +{}", paid.short());
    let font = kit::mono_bold(places.label(places.pick(12.0, 11.0)));
    let color = kit::pal::mint().gamma_multiply(0.8);
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(words.clone(), font, color);
    // The shell stands after the number, in line with it.
    let tall = galley.size().y;
    let shell = kit::sticker::Sticker::Shell.size();
    let shell = vec2(tall * shell.x / shell.y, tall);
    let gap = tall * 0.3;
    let wide = galley.size().x + gap + shell.x;
    let area = Rect::from_min_size(pos2(purse.right() - wide, purse.bottom() + places.len(2.0)), vec2(wide, tall));
    let at = pos2(area.right() - shell.x, area.top());
    painter.galley(area.min, galley, color);
    kit::sticker::paint(painter, Rect::from_min_size(at, shell), kit::sticker::Sticker::Shell);
    top::named(ui, area, &words);
}

/// The sitting's running total, in the purse's column and level with what Mr.
/// Walrus says: written as the purse is, green won, red lost, as Plinko's.
pub(in crate::shell::games) fn running(ui: &egui::Ui, places: &Places, put: Shells, back: Shells) {
    let (Some(purse), Some((digits, small, spacing))) = (top::purse_place(ui), top::purse_type(ui)) else { return };
    let (net, color) = match back.cmp(&put) {
        std::cmp::Ordering::Greater => (format!("+{}", back.saturating_sub(put).words()), rgb(0x5ef2c2)),
        std::cmp::Ordering::Less => (format!("\u{2212}{}", put.saturating_sub(back).words()), rgb(0xff8a7a)),
        std::cmp::Ordering::Equal => ("0".to_owned(), rgb(0xfff3e0)),
    };
    let painter = ui.painter();
    let label = painter.layout_job(kit::spaced_job("TONIGHT", small.clone(), kit::pal::muted(), spacing));
    let number = painter.layout_no_wrap(net.clone(), digits, color);
    // Level with his words, and always under the "Smart play" line's place.
    let smart = painter.layout_no_wrap("Smart play +0".to_owned(), kit::mono_bold(places.label(places.pick(12.0, 11.0))), color).size().y;
    let top_at = places.at(places.bubble().0).y.max(purse.bottom() + places.len(2.0) + smart + places.len(2.0));
    let wide = label.size().x.max(number.size().x);
    let area = Rect::from_min_size(pos2(purse.right() - wide, top_at), vec2(wide, label.size().y + number.size().y));
    // A long story of his has the room for as long as it is up.
    let frame = ui.ctx().cumulative_frame_nr();
    let his = ui.data(|d| d.get_temp::<(u64, Rect)>(his_words_id())).filter(|h| h.0 == frame);
    if his.is_some_and(|(_, words)| words.expand(places.len(4.0)).intersects(area)) {
        return;
    }
    painter.galley(pos2(area.right() - label.size().x, area.top()), label.clone(), kit::pal::muted());
    painter.galley(pos2(area.right() - number.size().x, area.top() + label.size().y), number, color);
    top::named(ui, area, &format!("Tonight: {net}"));
}

/// A small tag under a hand, its middle at `c` (units): "Win", "insured 25".
pub(in crate::shell::games) fn tag(ui: &egui::Ui, places: &Places, c: Pos2, words: &str, tone: Tone) {
    tag_in(ui, places, c, words, tone.color());
}

/// The same in a colour of its own: poker has more words than hands go.
pub(in crate::shell::games) fn tag_in(ui: &egui::Ui, places: &Places, c: Pos2, words: &str, color: Color32) {
    let painter = ui.painter();
    let size = places.pick(13.0, 11.0);
    let font = kit::mono_bold(places.label(size));
    let galley = painter.layout_job(kit::spaced_job(&words.to_uppercase(), font.clone(), color, 0.06));
    let pad = vec2(places.len(places.pick(10.0, 7.0)), places.len(places.pick(5.0, 3.0)));
    let area = Rect::from_center_size(places.at(c), galley.size() + 2.0 * pad);
    painter.rect(area, places.len(9.0), rgba(0x070b_1ff2), Stroke::new(places.len(1.5).max(1.0), color), StrokeKind::Inside);
    painter.galley(area.min + pad, galley, color);
    top::named(ui, area, words);
}

/// What the headline says: the words, the amount beside them or the line
/// under them, and a short reason.
#[derive(Clone, PartialEq, Debug, Default)]
pub(in crate::shell::games) struct Head {
    pub title: String,
    /// A loss's amount, written beside the words.
    pub amount: String,
    pub under: String,
    pub tone: Option<Tone>,
    /// It may stand while "Ask Mr. Walrus" is out, and makes room for it.
    pub beside_keys: bool,
    /// The amount is in shells: the shell stands beside it.
    pub shell: bool,
}

impl Head {
    pub fn new(title: impl Into<String>, under: impl Into<String>, tone: Tone) -> Head {
        Head { title: title.into(), under: under.into(), tone: Some(tone), ..Head::default() }
    }

    fn tone(&self) -> Tone {
        self.tone.unwrap_or(Tone::Even)
    }
}

/// The result, its top middle at `top` (units), popping up. `aside`: large,
/// beside the table (solo); else in the middle of it. `id`: a new one pops
/// anew. Says where it stands.
///
/// Poker's is smaller, as its drawing's: it stands between the shared cards
/// and yours. It never takes a second line, and its quiet one (`!aside`) is
/// the same box in calm letters.
pub(in crate::shell::games) fn headline(ui: &egui::Ui, places: &Places, scene: &mut Scene, id: u64, top_at: Pos2, head: &Head, aside: bool) -> Rect {
    let painter = ui.painter();
    let tone = head.tone();
    let calm = tone == Tone::Lose;
    let poker = places.poker.is_some();
    // A friends' table loss is one quiet line.
    let quiet = calm && !aside && !poker;
    let size = match () {
        _ if poker => places.pick(27.0, 17.0),
        // (Thomas: "make it a little bit smaller".)
        _ if head.beside_keys => places.pick(24.0, 16.0),
        _ if aside => places.pick(30.0, 19.0),
        _ if quiet => places.pick(15.0, 12.0),
        _ if tone == Tone::Win => places.pick(32.0, 21.0),
        _ => places.pick(27.0, 18.0),
    };
    let color = match tone {
        Tone::Win => ink::MINT,
        Tone::Lose if poker && !aside => ink::WARM,
        Tone::Lose => ink::CORAL,
        Tone::Even => ink::CYAN,
    };
    // A side bet's box stays up while the keys are out: it ends short of "Ask
    // Mr. Walrus" and that key's letter, on two lines where it has to.
    let clear = (head.beside_keys && !poker).then(|| places.area(places.ask()).left() - places.len(14.0));
    let mut most = places.len(places.pick(560.0, 380.0));
    if let Some(clear) = clear {
        let room = clear - places.rect.left() - places.len(places.pick(8.0 + 2.0 * 18.0, 8.0 + 2.0 * 10.0));
        most = most.min(room);
    }
    // (The shell beside a side bet's amount, and the room before it.)
    let icon = head.shell.then(|| endcard::shell_size(places.len(places.label(size)) * 1.05));
    let icon_gap = places.len(7.0);
    if let Some(icon) = icon {
        most -= icon.x + icon_gap;
    }
    // Poker's lines are made smaller rather than broken in two.
    let lay = |words: &str, size: f32, font: &dyn Fn(f32) -> FontId, spacing: f32, color: Color32| {
        let mut job = kit::spaced_job(words, font(size), color, spacing);
        job.wrap.max_width = if poker { f32::INFINITY } else { most };
        if head.beside_keys {
            job.wrap.max_rows = 3;
        }
        let galley = painter.layout_job(job);
        // A side bet's box stays one line where a little smaller does it.
        if head.beside_keys && !poker {
            let mut job = kit::spaced_job(words, font(size), color, spacing);
            job.wrap.max_width = f32::INFINITY;
            let line = painter.layout_job(job);
            let part = most / line.size().x;
            if (0.75..1.0).contains(&part) {
                return painter.layout_job(kit::spaced_job(words, font(size * part * 0.98), color, spacing));
            }
        }
        if !poker || galley.size().x <= most {
            return galley;
        }
        let mut job = kit::spaced_job(words, font(size * most / galley.size().x * 0.98), color, spacing);
        job.wrap.max_width = most;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        painter.layout_job(job)
    };
    let spaced = |words: &str, size: f32, spacing: f32, color: Color32| {
        lay(&words.to_uppercase(), size, &|size| kit::mono_bold(places.label(size)), spacing, color)
    };
    let title = spaced(&head.title, size, 0.06, color);
    let amount_size = if aside { places.pick(28.0, 19.0) } else { size };
    let amount = (!head.amount.is_empty()).then(|| {
        painter.layout_no_wrap(head.amount.clone(), kit::mono_bold(places.label(amount_size)), ink::MUTED)
    });
    let under = (!head.under.is_empty()).then(|| {
        let size = match () {
            _ if poker => places.pick(15.0, 12.0),
            _ if aside => places.pick(16.0, 12.0),
            _ if quiet => places.pick(13.0, 11.0),
            _ => places.pick(15.0, 12.0),
        };
        lay(&head.under, size, &|size| kit::text_medium(places.font(size)), 0.0, if quiet { ink::BODY } else { ink::TEXT })
    });
    let gap = places.len(10.0);
    let first_wide = title.size().x + amount.as_ref().map_or(0.0, |a| gap + a.size().x) + icon.map_or(0.0, |i| icon_gap + i.x);
    let first_high = title.size().y.max(amount.as_ref().map_or(0.0, |a| a.size().y));
    let under_gap = places.len(if poker { places.pick(3.0, 1.0) } else { places.pick(7.0, 4.0) });
    let (pad_x, pad_y) = match () {
        _ if poker => places.pick((26.0, 6.0), (14.0, 4.0)),
        _ if head.beside_keys => places.pick((18.0, 12.0), (10.0, 8.0)),
        _ if aside => places.pick((30.0, 14.0), (16.0, 8.0)),
        _ if quiet => places.pick((14.0, 7.0), (9.0, 4.0)),
        _ if tone == Tone::Win => places.pick((32.0, 13.0), (18.0, 7.0)),
        _ => places.pick((26.0, 11.0), (16.0, 6.0)),
    };
    let (pad_x, pad_y) = (places.len(pad_x), places.len(pad_y));
    let wide = first_wide.max(under.as_ref().map_or(0.0, |u| u.size().x)) + 2.0 * pad_x;
    let high = first_high + under.as_ref().map_or(0.0, |u| under_gap + u.size().y) + 2.0 * pad_y;
    let mut top_mid = places.at(top_at);
    // Wholly on the page.
    let margin = places.len(match () {
        _ if poker => 8.0,
        _ if clear.is_some() => 8.0,
        _ => places.pick(28.0, 18.0),
    });
    let left = places.rect.left() + margin + wide / 2.0;
    top_mid.x = top_mid.x.max(left).min(places.rect.right() - wide / 2.0 - margin);
    if let Some(clear) = clear {
        top_mid.x = top_mid.x.min(clear - wide / 2.0);
    }
    let area = Rect::from_min_size(top_mid - vec2(wide / 2.0, 0.0), vec2(wide, high));
    // For the results line, which keeps out from under it.
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(headline_id(), (frame, area)));
    let round = places.len(14.0);
    let mut shapes = Vec::new();
    let (edge, edge_wide, fill) = match tone {
        Tone::Win => (ink::MINT, 2.0, rgba(0x070b_1ff2)),
        Tone::Lose if poker && !aside => (ink::LINE, 1.0, rgba(0x070b_1ff2)),
        Tone::Lose if aside => (rgba(0xff8a_7a80), 1.0, rgba(0x070b_1ff2)),
        Tone::Lose => (Color32::TRANSPARENT, 0.0, rgba(0x070b_1fcc)),
        Tone::Even => (ink::LINE, 1.0, rgba(0x070b_1ff2)),
    };
    if tone == Tone::Win {
        for (blur, strong) in [(22.0, 0.45), (60.0, 0.19)] {
            let glow = Shadow { offset: [0, 0], blur: places.len(blur).min(255.0) as u8, spread: 0, color: ink::MINT.gamma_multiply(strong) };
            shapes.push(Shape::from(glow.as_shape(area, round)));
        }
    }
    shapes.push(Shape::rect_filled(area, round, fill));
    if edge_wide > 0.0 {
        shapes.push(Shape::rect_stroke(area, round, Stroke::new(places.len(edge_wide).max(1.0), edge), StrokeKind::Inside));
    }
    let y = area.top() + pad_y;
    let mut x = area.center().x - first_wide / 2.0;
    let title_at = pos2(x, y + (first_high - title.size().y) / 2.0);
    x += title.size().x + gap;
    let mut said = head.title.clone();
    let icon_at = icon.map(|i| Rect::from_min_size(pos2(x - gap + icon_gap, y + (first_high - i.y) / 2.0), i));
    shapes.push(Shape::galley(title_at, title, color));
    if let Some(amount) = amount {
        shapes.push(Shape::galley(pos2(x, y + (first_high - amount.size().y) / 2.0), amount, ink::MUTED));
    }
    if let Some(under) = under {
        shapes.push(Shape::galley(pos2(area.center().x - under.size().x / 2.0, y + first_high + under_gap), under, ink::TEXT));
    }
    let (scale, alpha) = scene.motion.pop(motion::key("head", id));
    let scale = if tone == Tone::Win { scale } else { 1.0 };
    draw::paint(painter, shapes, Xf { scale: vec2(scale, scale), alpha, ..Xf::about(area.center()) });
    if let Some(at) = icon_at {
        endcard::shell(painter, Rect::from_center_size(area.center() + (at.center() - area.center()) * scale, at.size() * scale), alpha);
    }
    if !head.amount.is_empty() {
        said = format!("{said} {}", head.amount);
    }
    top::named(ui, area, &said);
    if !head.under.is_empty() {
        top::named(ui, area, &head.under);
    }
    area
}

/// What Mr. Walrus says, in its bubble; new words pop up.
pub(in crate::shell::games) fn bubble(ui: &egui::Ui, places: &Places, scene: &mut Scene, says: &str) {
    let (mut corner, mut most) = places.bubble();
    if !places.shoeless {
        (corner, most) = bubble_fit(ui.painter(), places, says, corner, most);
    }
    bubble_at(ui, places, scene, (corner, most), says);
}

/// Where the bubble goes and how wide it is for `says` to end above the card
/// box: as usual, or a long line spread out to the right and lifted a little.
fn bubble_fit(painter: &egui::Painter, places: &Places, says: &str, corner: Pos2, most: f32) -> (Pos2, f32) {
    let bottom = shoe::top(places);
    // No higher than this: the top row stands there.
    let mut under: f32 = places.pick(90.0, 50.0);
    if places.poker.is_some() {
        // On the small one the keys up there end higher, and two lines need it.
        under = if places.small && places.poker.is_some_and(|p| !p.tall) { 44.0 } else { under.max(places.purse.y + places.pick(14.0, 12.0)) };
    }
    let room = places.len(bottom - under) - 0.5;
    let widest = (most * 2.4).min(places.vw - corner.x - 8.0).max(most);
    // The purse's column is left to the running total, or to poker's chips,
    // unless a long story can't be told without it.
    let column = places.pick(150.0, 110.0);
    let clear = widest.min(places.vw - corner.x - 8.0 - column).max(most);
    let mut wide = most;
    loop {
        let mut job = walrus_job(places, says);
        job.wrap.max_width = (places.len(wide) - 2.0 * bubble_pad(places).x).max(1.0);
        job.wrap.max_rows = 8;
        let high = painter.layout_job(job).size().y + 2.0 * bubble_pad(places).y;
        if high <= room || wide >= widest {
            // Two lines are level with "Ask Mr. Walrus" too: they grow both ways.
            let level = (places.ask().center().y - high / places.s / 2.0).max(under);
            // Half a point clear, so rounding never lays it on the box.
            return (pos2(corner.x, corner.y.min(level).min(bottom - (high + 0.5) / places.s)), wide);
        }
        wide = (wide + 12.0).min(if wide < clear { clear } else { widest });
    }
}

/// Is there room for a long story under the top row and above the card box?
pub(in crate::shell::games) fn room_for_a_story(painter: &egui::Painter, places: &Places) -> bool {
    let (corner, most) = places.bubble();
    let longest = "That\u{2019}s a link off my watch chain in Bartholom\u{2026}\u{2019}s ear. I\u{2019}ll win it back. Any day now.";
    bubble_fit(painter, places, longest, corner, most).0.y >= places.pick(90.0, 50.0) - 0.5
}

fn bubble_pad(places: &Places) -> Vec2 {
    let low = if places.poker.is_some() { 4.0 } else { 6.0 };
    vec2(places.len(places.pick(13.0, 9.0) + 1.0), places.len(places.pick(9.0, low) + 1.0))
}

fn walrus_job(places: &Places, says: &str) -> LayoutJob {
    let units = kit::walrus::units(says, places.pick(14.0, 12.5));
    let mut job = kit::walrus::job(says, places.font(units), f32::INFINITY);
    // The table is dark in every theme.
    job.sections.iter_mut().for_each(|s| s.format.color = ink::WARM);
    job
}

/// The same bubble somewhere else: its top left and the most it is wide.
pub(in crate::shell::games) fn bubble_at(ui: &egui::Ui, places: &Places, scene: &mut Scene, at: (Pos2, f32), says: &str) {
    if let Some(rect) = boxed_words(ui, places, scene, at, says, walrus_job(places, says), bubble_pad(places)) {
        let frame = ui.ctx().cumulative_frame_nr();
        ui.data_mut(|d| d.insert_temp(his_words_id(), (frame, rect)));
    }
}

fn his_words_id() -> egui::Id {
    egui::Id::unique("full-table-his-words")
}

/// The same box with a buddy's words in it, in the table's own letters.
pub(in crate::shell::games) fn buddy_bubble_at(ui: &egui::Ui, places: &Places, scene: &mut Scene, at: (Pos2, f32), says: &str) {
    let font = sans(places, places.pick(15.0, 12.0)).font;
    let mut job = kit::spaced_job(says, font.clone(), ink::TEXT, 0.0);
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(font.size * 1.25));
    boxed_words(ui, places, scene, at, says, job, bubble_pad(places));
}

/// A buddy's words with their bubble in `put` (units, from
/// `Places::chat_box`).
pub(in crate::shell::games) fn chat_bubble(ui: &egui::Ui, places: &Places, scene: &mut Scene, put: Rect, says: &str) {
    // A hair wider, so that rounding wraps no word.
    boxed_words(ui, places, scene, (put.min, put.width() + 0.5), says, chat_job(places, says), chat_pad(places) * places.s);
}

fn chat_job(places: &Places, says: &str) -> LayoutJob {
    let font = sans(places, places.pick(15.0, 12.0)).font;
    let mut job = kit::spaced_job(says, font.clone(), ink::TEXT, 0.0);
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(font.size * 1.25));
    job.wrap.max_rows = 8;
    job
}

/// In units.
fn chat_pad(places: &Places) -> Vec2 {
    let mut pad = bubble_pad(places) / places.s;
    if places.poker.is_some_and(|p| p.tall) {
        // Between the felt's edge and the ring beside the name.
        pad.x -= 3.0;
    }
    pad
}

/// How large a buddy's words are with their bubble, in units: as they are
/// usually written, and in narrower bubbles of more lines.
pub(in crate::shell::games) fn chat_sizes(ui: &egui::Ui, places: &Places, says: &str) -> Vec<Vec2> {
    let pad = chat_pad(places);
    let mut sizes: Vec<Vec2> = Vec::new();
    for part in [1.0, 0.6, 0.42] {
        let mut job = chat_job(places, says);
        job.wrap.max_width = places.len(places.pick(220.0, 172.0) * part - 2.0 * pad.x).max(1.0);
        balance(ui.painter(), &mut job);
        let size = ui.painter().layout_job(job).size() / places.s + 2.0 * pad;
        if sizes.last().is_none_or(|s| size.x < s.x - 4.0) {
            sizes.push(size);
        }
    }
    sizes
}

/// Narrow the job as far as it takes no more lines, so that no word is left
/// alone on the last one.
fn balance(painter: &egui::Painter, job: &mut LayoutJob) {
    let rows = |wide: f32| {
        let mut probe = job.clone();
        probe.wrap.max_width = wide;
        painter.layout_job(probe).rows.len()
    };
    let (mut low, mut high) = (job.wrap.max_width / 2.0, job.wrap.max_width);
    let lines = rows(high);
    if lines < 2 {
        return;
    }
    for _ in 0..6 {
        let mid = (low + high) / 2.0;
        if rows(mid) > lines { low = mid } else { high = mid }
    }
    job.wrap.max_width = high.ceil();
}

fn boxed_words(ui: &egui::Ui, places: &Places, scene: &mut Scene, (corner, most): (Pos2, f32), says: &str, mut job: LayoutJob, pad: Vec2) -> Option<Rect> {
    let painter = ui.painter();
    job.wrap.max_width = (places.len(most) - 2.0 * pad.x).max(1.0);
    // As many lines as the words take (the story's are long).
    job.wrap.max_rows = 8;
    if places.poker.is_some() {
        balance(painter, &mut job);
    }
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(places.at(corner), galley.size() + 2.0 * pad);
    if crate::shell::sound_panel::covers(ui.ctx(), rect) {
        return None;
    }
    let round = places.len(12.0);
    let shapes = vec![
        Shape::rect_filled(rect, round, rgba(0x070b_1fe6)),
        Shape::rect_stroke(rect, round, Stroke::new(places.len(1.0), ink::LINE), StrokeKind::Inside),
        Shape::galley(rect.min + pad, galley, ink::TEXT),
    ];
    let (scale, alpha) = scene.motion.pop(motion::key("say", says));
    draw::paint(painter, shapes, Xf { scale: vec2(scale, scale), alpha, ..Xf::about(rect.center()) });
    top::named(ui, rect, says);
    Some(rect)
}

fn headline_id() -> egui::Id {
    egui::Id::unique("full-table-headline")
}

/// A box of words (the results line, "Fair deal"), moved under the headline drawn this frame if the
/// two would meet: a long amount makes either of them wide.
pub(in crate::shell::games) fn clear_of_headline(ui: &egui::Ui, places: &Places, area: Rect) -> Rect {
    let frame = ui.ctx().cumulative_frame_nr();
    let head = ui.data(|d| d.get_temp::<(u64, Rect)>(headline_id())).filter(|h| h.0 == frame);
    match head {
        Some((_, head)) if head.expand(places.len(8.0)).intersects(area) => area.translate(vec2(0.0, head.bottom() + places.len(8.0) - area.top())),
        _ => area,
    }
}

/// The recent results, the latest last: a circle each and "last +150M".
/// `nets`: above, under or at nothing; `last`: how the last one is written.
pub(in crate::shell::games) fn log(ui: &egui::Ui, places: &Places, nets: &[i8], last: &str) {
    if nets.is_empty() {
        return;
    }
    let painter = ui.painter();
    let (dot, ring, gap) = places.pick((13.0, 2.5, 5.0), (10.0, 1.5, 3.0));
    let font = kit::mono_bold(places.label(places.pick(12.0, 10.5)));
    let words = painter.layout_no_wrap(format!("last {last}"), font, ink::MUTED);
    let pad = vec2(places.len(places.pick(12.0, 8.0)), places.len(places.pick(8.0, 5.0)));
    let high = words.size().y.max(places.len(dot)) + 2.0 * pad.y;
    let room = places.area(places.log());
    let area = |shown: usize| {
        let wide = shown as f32 * places.len(dot + gap) + places.len(6.0) + words.size().x + 2.0 * pad.x;
        Rect::from_min_size(pos2((room.right() - wide).max(places.rect.left() + places.len(6.0)), room.top()), vec2(wide, high))
    };
    // Beside a headline it shows fewer rounds and stays level with his words;
    // under it only when not even the last one fits.
    let level = (1..=nets.len()).rev().find(|&n| clear_of_headline(ui, places, area(n)) == area(n));
    let nets = &nets[nets.len() - level.unwrap_or(nets.len())..];
    let area = clear_of_headline(ui, places, area(nets.len()));
    painter.rect(area, places.len(12.0), rgba(0x070b_1fe6), Stroke::new(places.len(1.0), ink::LINE), StrokeKind::Inside);
    let mut x = area.left() + pad.x + places.len(dot) / 2.0;
    for &net in nets {
        let (edge, fill) = match net {
            1.. => (rgb(0x3fae8f), rgb(0x0f3a3b)),
            0 => (rgb(0x4f9db1), rgb(0x10294a)),
            _ => (rgb(0x6a739c), rgb(0x171d3a)),
        };
        let c = pos2(x, area.center().y);
        painter.circle(c, places.len(dot - ring) / 2.0, fill, Stroke::new(places.len(ring), edge));
        x += places.len(dot + gap);
    }
    let at = pos2(area.right() - pad.x - words.size().x, area.center().y - words.size().y / 2.0);
    painter.galley(at, words, ink::MUTED);
    top::named(ui, area, &format!("Recent results, last {last}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thomas, 0.120.0: the results line ran into "You win" and "You lose".
    #[test]
    fn the_results_line_keeps_clear_of_the_headline() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for (w, h) in [(960.0, 624.0), (1280.0, 684.0), (1366.0, 732.0), (1720.0, 1264.0), (1920.0, 1044.0), (3440.0, 1404.0)] {
            let mut scene = Scene::default();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
                for (i, title) in ["You lose", "You win 888.8 quintillion"].into_iter().enumerate() {
                    scene.begin(1.0, false, &[5]);
                    let head = Head::new(title.to_owned(), String::new(), if i == 0 { Tone::Lose } else { Tone::Win });
                    headline(ui, &places, &mut scene, i as u64, places.headline(), &head, true);
                    log(ui, &places, &[1, -1, 0, 1, -1], "−888.8 quintillion");
                    let drawn = ui.data(|d| d.get_temp::<(u64, Rect)>(headline_id())).map(|h| h.1);
                    let room = places.area(places.log());
                    let painter = ui.painter();
                    let words = painter.layout_no_wrap("x".into(), kit::mono_bold(places.label(places.pick(12.0, 10.5))), ink::MUTED);
                    let line = Rect::from_min_size(pos2(room.right() - 10.0, room.top()), vec2(10.0, words.size().y));
                    let at = clear_of_headline(ui, &places, line);
                    assert!(drawn.is_some_and(|d| !d.intersects(at)), "{w}x{h} {title}: {drawn:?} {at:?}");
                }
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn a_side_bets_box_stays_clear_of_ask_mr_walrus() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        for (w, h) in [(960.0, 624.0), (1280.0, 684.0), (1366.0, 732.0), (1720.0, 1264.0), (1920.0, 1044.0), (3440.0, 1404.0)] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
                for (i, title) in ["Pairs +200", "King\u{2019}s Bounty +12,500"].into_iter().enumerate() {
                    let mut scene = Scene::default();
                    scene.begin(1.0, false, &[5]);
                    let head = Head { beside_keys: true, ..Head::new(title.to_owned(), "Any other pair".to_owned(), Tone::Win) };
                    let area = headline(ui, &places, &mut scene, i as u64, places.headline(), &head, true);
                    // Two lines of the title fit in what it was given.
                    let size = places.label(places.pick(24.0, 16.0));
                    let mut job = kit::spaced_job(&title.to_uppercase(), kit::mono_bold(size), ink::MINT, 0.06);
                    (job.wrap.max_width, job.wrap.max_rows) = (area.width() - 2.0 * places.len(places.pick(18.0, 10.0)) + 0.5, 3);
                    assert!(!ui.painter().layout_job(job).elided, "{w}x{h} {title} is cut: {area:?}");
                    let ask = places.area(places.ask());
                    assert!(area.right() + places.len(12.0) <= ask.left(), "{w}x{h} {title}: {area:?} {ask:?}");
                    assert!(area.left() >= places.rect.left(), "{w}x{h} {title}: {area:?}");
                }
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn his_long_lines_end_above_the_card_box() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let says = "Bolt's down ear heard them first, under the ice. I asked it to keep quiet.";
        for (w, h) in [(960.0, 624.0), (1280.0, 684.0), (960.0, 1164.0), (1920.0, 1044.0)] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let places = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
                let (corner, most) = places.bubble();
                let mut job = walrus_job(&places, says);
                let (corner, wide) = bubble_fit(ui.painter(), &places, says, corner, most);
                assert!(corner.y >= places.pick(89.0, 49.0), "{w}x{h}: over the top row at {}", corner.y);
                job.wrap.max_width = places.len(wide) - 2.0 * bubble_pad(&places).x;
                let high = ui.painter().layout_job(job).size().y + 2.0 * bubble_pad(&places).y;
                assert!(places.at(corner).y + high <= places.at(pos2(0.0, shoe::top(&places))).y, "{w}x{h}: {high} at {wide}");
                assert!(corner.x + wide <= places.vw, "{w}x{h}: off the window");
            });
            out.textures_delta.clear();
        }
    }
}
