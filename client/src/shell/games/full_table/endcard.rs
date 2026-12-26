//! The end of a round, said in the middle of the table: what you are up or
//! down, and under it what made that up. And the purple plate a side bet's win
//! lies on until it slides in.

use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use eframe::epaint::Shadow;

use crate::shell::games::full_table::draw::{self, ink, rgba, Xf};
use crate::shell::games::full_table::labels::{Head, Tone};
use crate::shell::games::full_table::motion;
use crate::shell::games::tabletop as top;
use crate::shell::games::full_table::{spot, HandAt, Places, Scene, Spot};
use banada_ui::{self as kit, sticker::Sticker};

/// The plate's way into the card, in seconds.
pub(in crate::shell::games) const FLIGHT_LONG: f64 = 0.75;

/// One piece of the total: "Main bet +50".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::shell::games) struct Part {
    pub label: String,
    pub amount: String,
    /// Up, down or even.
    pub tone: Tone,
    /// A won side bet: it arrives on the plate.
    pub side: bool,
}

/// How far the plate has come into round `key`'s card, 0 to 1: it sets off the
/// first frame the card is up. Without movement it is there at once.
pub(in crate::shell::games) fn flight(ui: &egui::Ui, key: u64, moves: bool) -> f32 {
    if !moves {
        return 1.0;
    }
    let id = egui::Id::unique("end-card-flight");
    let now = ui.input(|i| i.time);
    let since = ui.data_mut(|d| match d.get_temp::<(u64, f64)>(id) {
        Some((k, since)) if k == key && since <= now => since,
        _ => {
            d.insert_temp(id, (key, now));
            now
        }
    });
    let way = ((now - since) / FLIGHT_LONG).clamp(0.0, 1.0) as f32;
    if way < 1.0 {
        ui.ctx().request_repaint();
    }
    way
}

/// What the card says. With no `head.title` it is only the parts, under the
/// big counted number.
pub(in crate::shell::games) struct Card<'a> {
    pub head: &'a Head,
    pub parts: &'a [Part],
    /// The amount is a blackjack's: electric purple.
    pub neon: bool,
    /// How far the plate has come, 0 to 1. Until it is in, the side parts
    /// keep their room and stay empty.
    pub flight: f32,
}

/// A headline as the card says it: "You win" and its amount apart, and the
/// shell beside the amount where it is in shells.
pub(in crate::shell::games) fn carded(mut head: Head, shells: bool) -> Head {
    let amount = head.title.strip_prefix("You win ").filter(|a| a.starts_with(|c: char| c.is_ascii_digit())).map(str::to_owned);
    if let Some(amount) = amount {
        head.title = "You win".to_owned();
        head.amount = amount;
    }
    head.shell = shells && !head.amount.is_empty();
    // (The parts say what paid.)
    if head.under == "Your side bet paid more" {
        head.under.clear();
    }
    head
}

fn tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Win => ink::MINT,
        Tone::Lose => ink::CORAL,
        Tone::Even => ink::CYAN,
    }
}

const LABEL: Color32 = Color32::from_rgb(0xc9, 0xd0, 0xf5);

/// The shell beside an amount `high` points high: its size.
pub(super) fn shell_size(high: f32) -> Vec2 {
    let size = Sticker::Shell.size();
    vec2(size.x / size.y * high, high)
}

pub(super) fn shell(painter: &egui::Painter, rect: Rect, alpha: f32) {
    kit::sticker::paint_in(painter, rect, Sticker::Shell, kit::sprite::Pose { alpha, ..Default::default() });
}

/// Where a point of the card goes as it pops about `mid`.
fn popped(p: Pos2, mid: Pos2, scale: f32) -> Pos2 {
    mid + (p - mid) * scale
}

/// The card, its top middle at `top` (units). `id`: a new one pops anew.
/// Says where it stands and where its first side part lies.
pub(in crate::shell::games) fn card(ui: &egui::Ui, places: &Places, scene: &mut Scene, id: u64, top_at: Pos2, card: &Card) -> (Rect, Option<Pos2>) {
    let painter = ui.painter();
    let head = card.head;
    let tone = head.tone.unwrap_or(Tone::Even);
    let color = tone_color(tone);
    let most = (places.len(places.pick(620.0, 420.0))).min(places.rect.width() - places.len(24.0));
    let plain = |words: String, size: f32, color: Color32| painter.layout_no_wrap(words, kit::text_medium(places.font(size)), color);

    // "YOU WIN 250" and the shell, one line of two colours.
    let size = places.pick(32.0, 21.0);
    let gap = places.len(places.pick(10.0, 7.0));
    let number = if card.neon { ink::NEON } else { color };
    let title = (!head.title.is_empty()).then(|| {
        let font = kit::mono_bold(places.label(size));
        let mut job = kit::spaced_job(&head.title.to_uppercase(), font.clone(), color, 0.06);
        if !head.amount.is_empty() {
            // The same space before the number as between the words: it is a
            // space of the words', with the spacing a new colour leaves out.
            let spacing = font.size * 0.06;
            job.append(" ", 0.0, egui::TextFormat { font_id: font.clone(), color, extra_letter_spacing: spacing, ..Default::default() });
            job.append(&head.amount, spacing, egui::TextFormat { font_id: font, color: number, extra_letter_spacing: spacing, ..Default::default() });
        }
        painter.layout_job(job)
    });
    let title_high = title.as_ref().map_or(0.0, |t| t.size().y);
    let icon = (head.shell && title.is_some()).then(|| shell_size(title_high * 0.82));
    let first_wide = title.as_ref().map_or(0.0, |t| t.size().x) + icon.map_or(0.0, |i| gap * 0.7 + i.x);
    let under = (!head.under.is_empty()).then(|| plain(head.under.clone(), places.pick(16.0, 12.0), ink::TEXT));

    // "Main bet +50 · Pairs +200", on as many lines as it takes.
    let part_size = places.pick(18.0, 13.0);
    let words: Vec<_> = card
        .parts
        .iter()
        .map(|p| {
            let label = plain(p.label.clone(), part_size, LABEL);
            let amount = painter.layout_no_wrap(p.amount.clone(), kit::mono_bold(places.label(part_size)), tone_color(p.tone));
            (label, amount)
        })
        .collect();
    let dot = plain("\u{b7}".to_owned(), part_size, ink::MUTED);
    let space = places.len(places.pick(8.0, 6.0));
    let between = 2.0 * places.len(places.pick(10.0, 7.0)) + dot.size().x;
    let (pad_x, mut pad_y) = (places.len(places.pick(28.0, 16.0)), places.len(places.pick(12.0, 8.0)));
    let room = most - 2.0 * pad_x;
    let mut lines: Vec<(f32, Vec<usize>)> = Vec::new();
    for (i, (label, amount)) in words.iter().enumerate() {
        let wide = label.size().x + space + amount.size().x;
        match lines.last_mut() {
            Some(line) if line.0 + between + wide <= room => {
                line.0 += between + wide;
                line.1.push(i);
            }
            _ => lines.push((wide, vec![i])),
        }
    }
    let line_high = words.first().map_or(0.0, |w| w.0.size().y.max(w.1.size().y));
    let line_gap = places.len(places.pick(5.0, 3.0));
    // (The first line needs no gap where nothing is over it.)
    let first_gap = if title.is_some() || under.is_some() { line_gap } else { 0.0 };
    let lines_high = lines.len() as f32 * (line_high + line_gap) - (line_gap - first_gap);

    let wide = lines.iter().fold(first_wide.max(under.as_ref().map_or(0.0, |u| u.size().x)), |w, l| w.max(l.0)) + 2.0 * pad_x;
    let words_high = title_high + under.as_ref().map_or(0.0, |u| u.size().y + line_gap) + lines_high;
    let mut top_mid = places.at(top_at);
    // Under a rare hand's name, and it stays there once the name is gone.
    let below = egui::Id::unique("end-card-below");
    let kept = ui.data(|d| d.get_temp::<(u64, f32)>(below)).filter(|k| k.0 == id).map(|k| k.1);
    let called = scene.called_down_to(painter, places).map(|y| (y + places.len(places.pick(5.0, 3.0)) - places.at(Pos2::ZERO).y) / places.len(1.0));
    if let Some(y) = called.or(kept) {
        ui.data_mut(|d| d.insert_temp(below, (id, y)));
        top_mid.y = top_mid.y.max(places.at(pos2(0.0, y)).y);
    }
    // Wholly on the page: rather a little less air in it than on the name.
    let floor = places.rect.bottom() - places.len(5.0);
    pad_y = pad_y.min(((floor - top_mid.y - words_high) / 2.0).max(places.len(3.0)));
    let high = words_high + 2.0 * pad_y;
    top_mid.y = top_mid.y.min(floor - high);
    let area = Rect::from_min_size(top_mid - vec2(wide / 2.0, 0.0), vec2(wide, high));
    let (scale, alpha) = scene.motion.pop(motion::key("end card", id));
    let landed = card.flight >= 1.0;
    let thump = if landed && card.parts.iter().any(|p| p.side) { scene.motion.pop(motion::key("end card landed", id)).0 } else { 1.0 };
    // (The landing's own small bounce, not the whole way from nothing.)
    let scale = scale * if thump < 1.0 { 1.0 } else { thump };

    let round = places.len(14.0);
    let mut shapes = Vec::new();
    let edge = match tone {
        Tone::Win => ink::MINT,
        Tone::Lose => rgba(0xff8a_7a80),
        Tone::Even => ink::LINE,
    };
    if tone == Tone::Win {
        for (blur, strong) in [(22.0, 0.45), (60.0, 0.19)] {
            let glow = Shadow { offset: [0, 0], blur: places.len(blur).min(255.0) as u8, spread: 0, color: ink::MINT.gamma_multiply(strong) };
            shapes.push(Shape::from(glow.as_shape(area, round)));
        }
    }
    shapes.push(Shape::rect_filled(area, round, rgba(0x070b_1ff2)));
    shapes.push(Shape::rect_stroke(area, round, Stroke::new(places.len(if tone == Tone::Win { 2.0 } else { 1.0 }).max(1.0), edge), StrokeKind::Inside));

    let mid = area.center();
    let mut said = head.title.clone();
    let mut y = area.top() + pad_y;
    let mut icon_at = None;
    let mut x = mid.x - first_wide / 2.0;
    if let Some(title) = title {
        let wide = title.size().x;
        shapes.push(Shape::galley(pos2(x, y), title, color));
        x += wide;
        if !head.amount.is_empty() {
            said = format!("{said} {}", head.amount);
        }
    }
    if let Some(icon) = icon {
        icon_at = Some(Rect::from_min_size(pos2(x + gap * 0.7, y + (title_high - icon.y) / 2.0), icon));
    }
    y += title_high;
    if let Some(under) = under {
        y += line_gap;
        let size = under.size();
        shapes.push(Shape::galley(pos2(mid.x - size.x / 2.0, y), under, ink::TEXT));
        y += size.y;
    }
    let mut side_at = None;
    for (n, (wide, line)) in lines.iter().enumerate() {
        y += if n == 0 { first_gap } else { line_gap };
        let mut x = mid.x - wide / 2.0;
        for (n, &i) in line.iter().enumerate() {
            let (label, amount) = &words[i];
            if n > 0 {
                shapes.push(Shape::galley(pos2(x + (between - dot.size().x) / 2.0, y), dot.clone(), ink::MUTED));
                x += between;
            }
            let part = &card.parts[i];
            let shows = !part.side || landed;
            let part_wide = label.size().x + space + amount.size().x;
            if part.side && side_at.is_none() {
                side_at = Some(pos2(x + part_wide / 2.0, y + line_high / 2.0));
            }
            if shows {
                shapes.push(Shape::galley(pos2(x, y), label.clone(), LABEL));
                shapes.push(Shape::galley(pos2(x + label.size().x + space, y), amount.clone(), tone_color(part.tone)));
                said = format!("{said} {} {}", part.label, part.amount);
            }
            x += part_wide;
        }
        y += line_high;
    }
    draw::paint(painter, shapes, Xf { scale: vec2(scale, scale), alpha, ..Xf::about(mid) });
    if let Some(at) = icon_at {
        shell(painter, Rect::from_center_size(popped(at.center(), mid, scale), at.size() * scale), alpha);
    }
    top::named(ui, area, said.trim());
    if !head.under.is_empty() {
        top::named(ui, area, &head.under);
    }
    (area, side_at.map(|p| popped(p, mid, scale)))
}

/// The plate a side win lies on: a line for each, its name and "+200" with the
/// shell. `at` (units) is on its top edge: `along` it, 0 the left end, 1 the
/// right.
pub(in crate::shell::games) struct Plate<'a> {
    pub at: Pos2,
    pub along: f32,
    /// Name and amount.
    pub lines: &'a [(String, String)],
    pub shell: bool,
}

/// The clear felt between a side bet's plate and the spot it lies beside, in
/// units: the approved picture's gap.
pub(in crate::shell::games) fn plate_gap(places: &Places) -> f32 {
    places.pick(16.0, 13.0)
}

/// Where the plate of the side bet at `slot` of hand `at` lies (`at`, `along`
/// of a `Plate`): beside its spot and the bet, clear of both; with more hands
/// out, under the hand's own bet, where no neighbour lies.
pub(in crate::shell::games) fn plate_place(places: &Places, at: HandAt, slot: usize, hands: usize) -> (Pos2, f32) {
    let petal = places.spot_at(Spot::Side(at, slot as u8));
    let ring = places.hand_ring(at);
    let tab = spot::tab_box(places, at, slot);
    let (gap, down) = (plate_gap(places), places.pick(12.0, 8.0));
    match () {
        _ if hands > 1 => (pos2(ring.x, ring.y + places.r + places.pick(8.0, 5.0)), 0.5),
        _ if tab.center().x > ring.x + 1.0 => (pos2(tab.right().max(ring.x + places.r) + gap, petal.y + down), 0.0),
        _ => (pos2(tab.left().min(ring.x - places.r) - gap, petal.y + down), 1.0),
    }
}

/// Lay the plate out, and draw it: at its place, or `way` of the way to `to`,
/// getting smaller. Says where it stands at its place.
pub(in crate::shell::games) fn plate(ui: &egui::Ui, places: &Places, scene: &mut Scene, id: u64, plate: &Plate, fly: Option<(Pos2, f32)>) -> Rect {
    let painter = ui.painter();
    let name_size = places.font(places.pick(14.0, 11.0));
    let sum_size = places.label(places.pick(23.0, 15.0));
    let lines: Vec<_> = plate
        .lines
        .iter()
        .map(|(name, sum)| (painter.layout_no_wrap(name.clone(), kit::text_medium(name_size), LABEL), painter.layout_no_wrap(sum.clone(), kit::mono_bold(sum_size), ink::MINT)))
        .collect();
    let (pad_x, pad_y) = (places.len(places.pick(14.0, 9.0)), places.len(places.pick(7.0, 4.0)));
    let gap = places.len(5.0);
    let icon_high = lines.first().map_or(0.0, |l| l.1.size().y * 0.8);
    let icon = if plate.shell { shell_size(icon_high) } else { Vec2::ZERO };
    let wide = lines.iter().fold(0.0_f32, |w, (n, s)| w.max(n.size().x).max(s.size().x + gap + icon.x)) + 2.0 * pad_x;
    let high = lines.iter().fold(0.0, |h, (n, s)| h + n.size().y + s.size().y) + 2.0 * pad_y;
    let corner = places.at(plate.at);
    let mut min = pos2(corner.x - wide * plate.along, corner.y);
    min.x = min.x.max(places.rect.left() + places.len(6.0)).min(places.rect.right() - wide - places.len(6.0));
    let home = Rect::from_min_size(min, vec2(wide, high));
    let (centre, scale, alpha) = match fly {
        Some((to, way)) => {
            let t = way * way * (3.0 - 2.0 * way);
            (home.center() + (to - home.center()) * t, 1.0 - 0.45 * t, 1.0 - 0.3 * t)
        }
        None => {
            let (pop, fade) = scene.motion.pop(motion::key("side plate", id));
            (home.center(), pop, fade)
        }
    };
    let area = Rect::from_center_size(centre, home.size());
    let round = places.len(12.0);
    let glow = Shadow { offset: [0, 0], blur: places.len(26.0).min(255.0) as u8, spread: 0, color: ink::NEON.gamma_multiply(0.55) };
    let mut shapes = vec![
        Shape::from(glow.as_shape(area, round)),
        Shape::rect_filled(area, round, rgba(0x0b0f_2cf5)),
        Shape::rect_stroke(area, round, Stroke::new(places.len(2.0).max(1.0), ink::NEON), StrokeKind::Inside),
    ];
    let mut y = area.top() + pad_y;
    let mut icons = Vec::new();
    for (name, sum) in lines {
        let (n, s) = (name.size(), sum.size());
        shapes.push(Shape::galley(pos2(area.center().x - n.x / 2.0, y), name, LABEL));
        y += n.y;
        let x = area.center().x - (s.x + if plate.shell { gap + icon.x } else { 0.0 }) / 2.0;
        shapes.push(Shape::galley(pos2(x, y), sum, ink::MINT));
        if plate.shell {
            icons.push(Rect::from_min_size(pos2(x + s.x + gap, y + (s.y - icon.y) / 2.0), icon));
        }
        y += s.y;
    }
    draw::paint(painter, shapes, Xf { scale: vec2(scale, scale), alpha, ..Xf::about(area.center()) });
    for at in icons {
        shell(painter, Rect::from_center_size(popped(at.center(), area.center(), scale), at.size() * scale), alpha);
    }
    top::named(ui, area, &plate.lines.iter().map(|(n, s)| format!("{n} {s}")).collect::<Vec<_>>().join(", "));
    home
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::games::full_table::{Place, Tally};

    /// The windows the designs are judged at, less the title bar.
    const SIZES: [(f32, f32); 6] = [(960.0, 624.0), (1280.0, 764.0), (1366.0, 732.0), (1720.0, 1264.0), (1920.0, 1044.0), (3440.0, 1404.0)];

    fn part(label: &str, amount: &str) -> Part {
        Part { label: label.to_owned(), amount: amount.to_owned(), tone: Tone::Win, side: false }
    }

    /// Thomas: the card never covers cards, bets or keys, at any window size.
    #[test]
    fn the_card_lies_on_open_felt_under_the_bet() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let parts = ["Hand 1", "Hand 2", "Hand 3", "Hand 4", "Insurance", "Pairs", "21+3", "Side bets"].map(|l| part(l, "+888.8 quintillion"));
        let head = Head { amount: "888.8 quintillion".to_owned(), shell: true, ..Head::new("You win", "The whole table beat the Walrus: +5 for you.", Tone::Win) };
        for (w, h) in SIZES {
            for friends in [false, true] {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                    let places = if friends { Places::friends(window) } else { Places::long(window) };
                    for parts in [&parts[..2], &parts[..]] {
                        let mut scene = Scene::default();
                        scene.begin(1.0, false, &[5]);
                        let shown = Card { head: &head, parts, neon: false, flight: 1.0 };
                        let area = card(ui, &places, &mut scene, 1, places.end_card(), &shown).0;
                        let under_bet = places.at(pos2(places.cx, places.spot + places.r)).y;
                        assert!(area.top() >= under_bet - places.len(2.0) || parts.len() > 2, "{w}x{h} {friends}: over the bet: {area:?} {under_bet}");
                        assert!(window.contains_rect(area), "{w}x{h} {friends}: off the window: {area:?}");
                    }
                });
                out.textures_delta.clear();
            }
        }
    }

    /// Holden, December 26: "Cold Snap" was written across the card's parts.
    #[test]
    fn a_rare_hands_name_and_the_card_have_each_their_place() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let parts = [part("Hand 1", "+400"), part("Hand 2", "+400"), part("Hand 3", "+400"), part("21+3", "+50"), part("Side bets", "\u{2212}10")];
        let head = Head { amount: "700".to_owned(), shell: true, ..Head::new("You win", "", Tone::Win) };
        let mut over = Vec::new();
        for (w, h) in SIZES {
            for friends in [false, true] {
                for (won, top_bet) in [(100, 500), (1240, 200)] {
                    let mut out = ctx.run_ui(Default::default(), |ui| {
                        let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                        let places = if friends { Places::friends(window) } else { Places::long(window) };
                        let mut scene = Scene::default();
                        scene.begin(1.0, false, &[5]);
                        scene.start_count(Tally { from: 0, to: won, top: top_bet, name: String::new(), piles: Vec::new() });
                        scene.call("Family Reunion", "3 times now".to_owned());
                        let big = scene.number_up();
                        assert_eq!(big, won > 1000);
                        let low = scene.called_down_to(ui.painter(), &places).expect("it is called");
                        let none = Head::default();
                        let shown = Card { head: if big { &none } else { &head }, parts: &parts, neon: false, flight: 1.0 };
                        let at = if big { places.end_parts() } else { places.end_card() };
                        let area = card(ui, &places, &mut scene, 1, at, &shown).0;
                        if area.top() < low {
                            over.push(format!("{w}x{h} {friends} {big}: {area:?} {low}"));
                        }
                        assert!(window.contains_rect(area), "{w}x{h} {friends} {big}: off the window: {area:?}");
                        // The chips are on their way and the name is gone: it stays where it is.
                        scene.drop_count();
                        assert_eq!(card(ui, &places, &mut scene, 1, at, &shown).0, area);
                    });
                    out.textures_delta.clear();
                }
            }
        }
        assert!(over.is_empty(), "over the name's words: {over:#?}");
    }

    #[test]
    fn a_side_plate_covers_no_bet_and_no_card() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let lines = [("Any other pair".to_owned(), "+200".to_owned())];
        for (w, h) in SIZES {
            for (spots, hands) in [(vec![Place::Middle], 1usize), (vec![Place::Left, Place::Middle, Place::Right], 3)] {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                    let places = Places::long(window);
                    for (i, &place) in spots.iter().enumerate() {
                        let at = HandAt { place, h: 0, k: 1, places: hands as u8, count: hands as u8, i: i as u8 };
                        for slot in 0..3 {
                            let mut scene = Scene::default();
                            scene.begin(1.0, false, &[5]);
                            let (corner, along) = plate_place(&places, at, slot, hands);
                            let area = plate(ui, &places, &mut scene, 1, &Plate { at: corner, along, lines: &lines, shell: true }, None);
                            let ring = places.at(places.hand_ring(at));
                            let bet = Rect::from_center_size(ring, Vec2::splat(places.len(places.r) * 1.6));
                            assert!(!area.intersects(bet), "{w}x{h} {place:?} {slot}: on the bet: {area:?} {bet:?}");
                            // Holden: clear felt between the plate and the spot.
                            let tab = places.area(spot::tab_box(&places, at, slot));
                            let room = tab.expand(places.len(plate_gap(&places)) - 0.5);
                            assert!(!area.intersects(room), "{w}x{h} {place:?} {slot}: at the spot: {area:?} {tab:?}");
                            let fan = places.hand_fan(at, 2);
                            let low = places.area(places.card(at, 2, 0)).bottom().max(places.area(places.card(at, 2, fan.n - 1)).bottom());
                            assert!(area.top() >= low, "{w}x{h} {place:?} {slot}: on the cards: {area:?} {low}");
                            assert!(window.contains_rect(area), "{w}x{h} {place:?} {slot}: off the window: {area:?}");
                        }
                    }
                });
                out.textures_delta.clear();
            }
        }
    }
}
