//! The words on the table: the heading, the clocks, the totals by the cards,
//! the result, what Mr. Walrus says, and the friends' names.

use banada_ui as kit;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
};

use super::{
    draw::{self, ink, rgb, rgba, Xf},
    motion,
    places::{Move, Places, Width},
    rack, Scene,
};
use crate::shell::games::tabletop::{self as top, Type, LEAST_LABEL, LEAST_WORDS};

/// Mono, `units` high, with `spacing` of its size between letters.
pub(super) fn mono(places: &Places, units: f32, spacing: f32, caps: bool) -> Type {
    Type {
        font: kit::mono_bold(places.label(units)),
        spacing,
        floor: LEAST_LABEL,
        glow: false,
        caps,
    }
}

/// A sentence in DM Sans.
pub(super) fn sans(places: &Places, units: f32) -> Type {
    Type {
        font: kit::text_medium(places.font(units)),
        spacing: 0.0,
        floor: LEAST_WORDS,
        glow: false,
        caps: false,
    }
}

/// One line, its `align` point at (`x`, `y`) in units, `room` units wide.
#[allow(clippy::too_many_arguments)]
pub(super) fn line(
    painter: &Painter,
    places: &Places,
    x: f32,
    y: f32,
    align: Align2,
    room: f32,
    words: &str,
    style: &Type,
    color: Color32,
) -> Rect {
    top::words(
        painter,
        places.at(pos2(x, y)),
        align,
        places.len(room),
        words,
        style,
        color,
    )
}

/// How a hand or a result went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Tone {
    Win,
    Lose,
    Even,
}

impl Tone {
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
    let size = places.pick(23.0, 16.0);
    let r = line(
        ui.painter(),
        places,
        places.cx,
        places.title + size / 2.0,
        Align2::CENTER_CENTER,
        500.0,
        words,
        &mono(places, size, 0.12, true),
        ink::CYAN,
    );
    top::named(ui, r, words);
}

/// A clock running down in `bar` (units, `Places::bet_clock` or `move_clock`),
/// `left` of it still to go, 1 to 0. `seconds`: written after it.
pub(in crate::shell::games) fn clock(
    ui: &egui::Ui,
    places: &Places,
    bar: Rect,
    left: f32,
    seconds: Option<&str>,
) {
    let painter = ui.painter();
    let whole = places.area(bar);
    let round = places.len(9.0).min(whole.height() / 2.0);
    painter.rect_filled(whole, round, rgb(0x2e3557));
    let fill = Rect::from_min_size(
        whole.min,
        vec2(whole.width() * left.clamp(0.0, 1.0), whole.height()),
    );
    painter
        .with_clip_rect(fill.intersect(painter.clip_rect()))
        .rect_filled(whole, round, ink::MINT);
    let Some(seconds) = seconds else { return };
    let size = places.pick(19.0, 14.0);
    let y = places.clock - places.pick(7.0, 5.0) + size / 2.0;
    let r = line(
        painter,
        places,
        bar.right() + 14.0,
        y,
        Align2::LEFT_CENTER,
        80.0,
        seconds,
        &mono(places, size, 0.0, false),
        ink::MINT,
    );
    top::named(ui, r, seconds);
}

/// What the Walrus's cards come to, left of them. `cards`: how many he has.
pub(in crate::shell::games) fn dealer_total(
    ui: &egui::Ui,
    places: &Places,
    cards: usize,
    says: &str,
    total: &str,
) {
    let right = places.dealer_card(cards, 0).left() - 14.0;
    let (dy, size) = (places.dealer_y, places.pick(46.0, 30.0));
    let label = line(
        ui.painter(),
        places,
        right,
        dy + places.pick(18.0, 8.0) + 6.5,
        Align2::RIGHT_CENTER,
        200.0,
        says,
        &mono(places, 13.0, 0.08, true),
        ink::MUTED,
    );
    let number = line(
        ui.painter(),
        places,
        right,
        dy + places.pick(38.0, 24.0) + size / 2.0,
        Align2::RIGHT_CENTER,
        200.0,
        total,
        &mono(places, size, 0.0, false),
        ink::WARM,
    );
    top::named(ui, label.union(number), &format!("{says} {total}"));
}

/// A total's colour: over 21 it is dull, at 21 mint.
pub(in crate::shell::games) fn total_color(total: u32) -> Color32 {
    match total {
        0..=20 => ink::WARM,
        21 => ink::MINT,
        _ => ink::MUTED,
    }
}

/// "You have 14", left of your one hand of `cards` cards.
pub(in crate::shell::games) fn my_total(
    ui: &egui::Ui,
    places: &Places,
    cards: usize,
    says: &str,
    total: &str,
    color: Color32,
) {
    let right = places.card(0, 1, cards, 0).left() - places.pick(18.0, 10.0);
    let (my, size) = (places.mine_y, places.pick(76.0, 50.0));
    let label = line(
        ui.painter(),
        places,
        right,
        my + places.pick(22.0, 14.0) + 6.5,
        Align2::RIGHT_CENTER,
        200.0,
        says,
        &mono(places, 13.0, 0.08, true),
        ink::CYAN,
    );
    let number = line(
        ui.painter(),
        places,
        right,
        my + places.pick(44.0, 32.0) + size / 2.0,
        Align2::RIGHT_CENTER,
        200.0,
        total,
        &mono(places, size, 0.0, false),
        color,
    );
    top::named(ui, label.union(number), &format!("{says} {total}"));
}

/// The total under hand `hand` of `of` (two or more). `dim`: not in play.
pub(in crate::shell::games) fn hand_total(
    ui: &egui::Ui,
    places: &Places,
    hand: usize,
    of: usize,
    total: &str,
    color: Color32,
    dim: bool,
) {
    let size = places.pick(24.0, 17.0);
    let y = places.mine_y + places.hand_card(of) * 1.4 + 5.0 + size / 2.0;
    let color = if dim {
        color.lerp_to_gamma(Color32::BLACK, 0.5)
    } else {
        color
    };
    let r = line(
        ui.painter(),
        places,
        places.hand_x(hand, of),
        y,
        Align2::CENTER_CENTER,
        places.column(of).min(80.0),
        total,
        &mono(places, size, 0.0, false),
        color,
    );
    top::named(ui, r, total);
}

/// The words under side chips: the side bet's name, or what it won. `at`: the
/// chips' spot (units), `chips`: how wide they are drawn.
pub(in crate::shell::games) fn side_tag(
    ui: &egui::Ui,
    places: &Places,
    at: Pos2,
    chips: Width,
    words: &str,
    won: bool,
) {
    // As far under them as drawn, nearer under the small row's smaller ones.
    let down = places.pick(26.0, 17.0) * places.width(chips) / places.width(Width::SIDE);
    let y = at.y + down + places.pick(13.0, 11.5) * 0.625;
    let style = mono(places, places.pick(13.0, 11.5), 0.0, !won);
    let r = line(
        ui.painter(),
        places,
        at.x,
        y,
        Align2::CENTER_CENTER,
        90.0,
        words,
        &style,
        if won { ink::MINT } else { ink::MUTED },
    );
    top::named(ui, r, words);
}

/// "By the book: Hit": one quiet line centred over `x` (units; it keeps on
/// the page), its top at `y`, the move in the colour of `like`'s button. It
/// fades in; `id`: a new one does so anew.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell::games) fn book(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    id: u64,
    x: f32,
    y: f32,
    like: Move,
    says: &str,
) {
    let painter = ui.painter();
    let size = places.pick(17.0, 13.5);
    let alpha = scene.motion.fade(motion::key("book", id), 0.25);
    let plain = painter.layout_no_wrap(
        "By the book:".to_owned(),
        kit::text_medium(places.font(size)),
        ink::BODY.gamma_multiply(alpha),
    );
    let tone = rack::move_color(like).gamma_multiply(alpha);
    let strong = painter.layout_no_wrap(says.to_owned(), kit::text_strong(places.font(size)), tone);
    let gap = places.len(7.0);
    let wide = plain.size().x + gap + strong.size().x;
    let edge = places.at(pos2(8.0, 0.0)).x;
    let right = places.at(pos2(places.vw - 8.0, 0.0)).x;
    let middle = places.at(pos2(x, y + size * 0.6));
    let from = pos2(
        (middle.x - wide / 2.0).min(right - wide).max(edge),
        middle.y - plain.size().y / 2.0,
    );
    let second = pos2(
        from.x + plain.size().x + gap,
        middle.y - strong.size().y / 2.0,
    );
    let all = Rect::from_min_size(from, vec2(wide, plain.size().y));
    painter.galley(from, plain, ink::BODY);
    painter.galley(second, strong, tone);
    top::named(ui, all, &format!("By the book: {says}"));
}

/// How it ended: large words and a sentence under them, popping up. `id`: a
/// new one pops anew.
pub(in crate::shell::games) fn headline(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    id: u64,
    title: &str,
    sentence: &str,
    tone: Tone,
) {
    headline_at(ui, places, scene, id, places.head, title, sentence, tone);
}

/// A question (insurance, even money): the same, and with `by_the_book` its
/// answer on the quiet line under the sentence, in the colour of that button.
/// The heading then stands a little higher, so that all of it ends over your
/// cards.
#[allow(clippy::too_many_arguments)]
pub(in crate::shell::games) fn question(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    id: u64,
    title: &str,
    sentence: &str,
    by_the_book: Option<Move>,
) {
    let lift = if by_the_book.is_some() {
        places.pick(13.0, 8.0)
    } else {
        0.0
    };
    let under = headline_at(
        ui,
        places,
        scene,
        id,
        places.head - lift,
        title,
        sentence,
        Tone::Even,
    );
    if let Some(like) = by_the_book {
        book(
            ui,
            places,
            scene,
            u64::MAX,
            places.cx,
            under,
            like,
            "No thanks",
        );
    }
}

/// The headline with its top at `head` (units). Returns where the sentence ends.
#[allow(clippy::too_many_arguments)]
fn headline_at(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    id: u64,
    head: f32,
    title: &str,
    sentence: &str,
    tone: Tone,
) -> f32 {
    let painter = ui.painter();
    let size = places.pick(32.0, 21.0);
    let heading = top::words(
        painter,
        places.at(pos2(places.cx, head + size / 2.0)),
        Align2::CENTER_CENTER,
        places.len(600.0),
        title,
        &mono(places, size, 0.06, true),
        tone.color(),
    );
    top::named(ui, heading, title);
    // (The words are drawn to measure them, then moved as one.)
    let under = head + size + places.pick(9.0, 5.0);
    let body = sans(places, places.pick(16.0, 13.0));
    let galley = painter.layout(
        sentence.to_owned(),
        body.font.clone(),
        ink::TEXT,
        places.len(600.0),
    );
    let mut job = (*galley.job).clone();
    job.halign = Align::Center;
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(body.font.size * 1.3));
    let galley = painter.layout_job(job);
    let ends = under + galley.size().y / places.s;
    let whole = Rect::from_min_max(
        places.at(pos2(places.cx - 300.0, head)),
        places.at(pos2(places.cx + 300.0, under)) + vec2(0.0, galley.size().y),
    );
    let (scale, alpha) = scene.motion.pop(motion::key("head", id));
    let words = Shape::galley(places.at(pos2(places.cx, under)), galley, ink::TEXT);
    let said = words.visual_bounding_rect();
    draw::paint(
        painter,
        vec![words],
        Xf {
            scale: vec2(scale, scale),
            alpha,
            ..Xf::about(whole.center())
        },
    );
    // No sentence, nothing to name (its box would be nowhere).
    if !sentence.is_empty() {
        top::named(ui, said, sentence);
    }
    ends
}

/// What Mr. Walrus says, in its bubble; new words pop up.
pub(in crate::shell::games) fn bubble(
    ui: &egui::Ui,
    places: &Places,
    scene: &mut Scene,
    says: &str,
) {
    let painter = ui.painter();
    let (corner, most) = places.bubble();
    let style = sans(places, places.pick(15.0, 13.0));
    let pad = vec2(
        places.len(places.pick(13.0, 10.0) + 1.0),
        places.len(places.pick(9.0, 6.0) + 1.0),
    );
    let mut job = kit::spaced_job(says, style.font.clone(), ink::TEXT, 0.0);
    job.wrap.max_width = (places.len(most) - 2.0 * pad.x).max(1.0);
    // As many lines as what he says takes (the story's are long).
    job.wrap.max_rows = 4;
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(style.font.size * 1.25));
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(places.at(corner), galley.size() + 2.0 * pad);
    let round = places.len(12.0);
    let shapes = vec![
        Shape::rect_filled(rect, round, rgba(0x070b_1fe6)),
        Shape::rect_stroke(
            rect,
            round,
            Stroke::new(places.len(1.0), ink::LINE),
            StrokeKind::Inside,
        ),
        Shape::galley(rect.min + pad, galley, ink::TEXT),
    ];
    let (scale, alpha) = scene.motion.pop(motion::key("say", says));
    draw::paint(
        painter,
        shapes,
        Xf {
            scale: vec2(scale, scale),
            alpha,
            ..Xf::about(rect.center())
        },
    );
    top::named(ui, rect, says);
}
