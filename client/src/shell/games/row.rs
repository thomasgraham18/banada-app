//! The board of The Walrus's Cut: draws a `View` and returns the move clicked, nothing
//! else. The shared friends' table holds the game, online or solo.

use banada_core::games_board::{
    cost, kit_cost, Event, For, Move, Phase, Space, View, BOARD, CARDS, SLED_FARE, SPOT_LIST,
    SUPPER,
};
use banada_ui::igloo_art::Walrus;

use serde::Deserialize;
use serde_json::Value;

use super::{
    room::screens::{Screen, Seated},
    *,
};

const REGULARS: [&str; 6] = ["Pip", "Moose", "Tuva", "Bo", "Juniper", "Ziggy"];

/// The Walrus's Cut at the shared friends' table.
pub struct Row;

impl Screen for Row {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view = View::deserialize(table.view).ok()?;
        let mut names: Vec<String> = table.seats.iter().map(|s| s.name.clone()).collect();
        let mut looks: Vec<Option<Dressed>> = table.seats.iter().map(|s| s.dressed).collect();
        // With no friends to stand in, the buddies filling seats have no name
        // of their own: give each a regular's, and a look to tell it by.
        for (seat, face) in table.seats.iter().enumerate() {
            if face.name == "A buddy" {
                names[seat] = REGULARS[seat % REGULARS.len()].to_owned();
                looks[seat] = Some(Dressed::plain(banada_core::buddy::Buddy::of(&format!(
                    "row-regular-{seat}"
                ))));
            }
        }
        let m = show(
            ui,
            &view,
            &Table {
                names: &names,
                looks: &looks,
                your: table.your,
            },
        )?;
        serde_json::to_value(m).ok()
    }
}

/// What the screen knows of the table besides the game.
pub struct Table<'a> {
    /// A name for every seat.
    pub names: &'a [String],
    pub looks: &'a [Option<Dressed>],
    /// The player's own seat; `None` while looking on.
    pub your: Option<usize>,
}

/// Across and down, in tiles: 24 round the edge.
const ACROSS: usize = 8;
const DOWN: usize = 6;
const SIDE: f32 = 196.0;
const GAP: f32 = 12.0;

/// The tile a space is on, clockwise from the top left.
fn cell(space: usize) -> (usize, usize) {
    match space {
        0..=7 => (space, 0),
        8..=11 => (ACROSS - 1, space - 7),
        12..=19 => (19 - space, DOWN - 1),
        _ => (0, 24 - space),
    }
}

/// A seat's colour. By seat, not by buddy: two buddies can glow alike.
fn colour(seat: usize) -> Color32 {
    [
        kit::pal::amber,
        kit::pal::violet,
        kit::pal::mint,
        kit::pal::coral,
        kit::accent,
        kit::pal::warm_white,
    ][seat % 6]()
}

fn name<'a>(table: &Table<'a>, seat: usize) -> &'a str {
    if table.your == Some(seat) {
        "You"
    } else {
        table.names.get(seat).map_or("Someone", String::as_str)
    }
}

fn label(space: usize) -> &'static str {
    match BOARD[space] {
        Space::Hearth => "The Hearth",
        Space::Spot(s) => SPOT_LIST[s].0,
        Space::FishingHole => "Fishing Hole",
        Space::IceBlock => "Ice Block",
        Space::ThinIce => "Thin Ice",
        Space::Stall => "Walrus's Stall",
        Space::HotSpring => "Hot Spring",
    }
}

/// What a click on a spot would do, and what it says on the tile.
fn offer(view: &View, seat: usize, spot: usize) -> Option<(Move, String)> {
    if view.turn != seat {
        return None;
    }
    let bare = view.bare(seat).contains(&spot);
    let free = view.spots[spot].owner.is_none();
    match view.phase {
        Phase::Build if view.buildable(seat).contains(&spot) => Some((
            Move::Build { spot },
            format!("build {}p", cost(spot, view.spots[spot].level)),
        )),
        Phase::Stall if bare && view.kit_spots(seat).contains(&spot) => {
            Some((Move::Kit { spot }, format!("kit {}p", kit_cost(spot))))
        }
        Phase::Stall if free && view.can_sled(seat) => {
            Some((Move::Sled { spot }, "sled here".to_owned()))
        }
        Phase::FreeIgloo if bare => Some((Move::Choose { spot }, "free igloo".to_owned())),
        Phase::SledDog if free => Some((Move::Choose { spot }, "go here".to_owned())),
        _ => None,
    }
}

/// An igloo, or a lodge with its chimney and lit window.
fn house(painter: &Painter, foot: Pos2, level: u8, color: Color32) {
    if level == 0 {
        return;
    }
    let r = 8.0;
    let mut dome: Vec<Pos2> = (0..=10)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 - i as f32 / 10.0);
            foot + vec2(r * a.cos(), -r * a.sin())
        })
        .collect();
    dome.push(dome[0]);
    kit::paint::neon_line(painter, dome, 1.2, color);
    if level > 1 {
        kit::paint::neon_line(
            painter,
            vec![
                foot + vec2(3.0, -7.0),
                foot + vec2(3.0, -12.0),
                foot + vec2(6.0, -12.0),
                foot + vec2(6.0, -5.0),
            ],
            1.2,
            color,
        );
        painter.rect_filled(
            Rect::from_center_size(foot + vec2(-2.0, -3.0), vec2(3.5, 3.5)),
            0.5,
            kit::pal::amber(),
        );
    }
}

fn die(painter: &Painter, center: Pos2, n: u8, color: Color32) {
    let rect = Rect::from_center_size(center, vec2(30.0, 30.0));
    kit::paint::neon_rect(painter, rect, 1.4, color, 0.4);
    let at: &[(i8, i8)] = match n {
        1 => &[(0, 0)],
        2 => &[(-1, -1), (1, 1)],
        3 => &[(-1, -1), (0, 0), (1, 1)],
        4 => &[(-1, -1), (1, -1), (-1, 1), (1, 1)],
        5 => &[(-1, -1), (1, -1), (0, 0), (-1, 1), (1, 1)],
        _ => &[(-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)],
    };
    for (x, y) in at {
        painter.circle_filled(
            center + vec2(f32::from(*x), f32::from(*y)) * 7.5,
            2.4,
            color,
        );
    }
}

fn told(table: &Table, e: &Event) -> Option<String> {
    let who = |s: usize| name(table, s);
    let spot = |s: usize| SPOT_LIST[s].0;
    Some(match *e {
        Event::Rolled { seat, dice } => format!("{} rolled {} and {}", who(seat), dice[0], dice[1]),
        Event::Moved { .. } => return None,
        Event::Rent {
            from,
            to,
            spot: s,
            amount,
        } => format!("{} paid {} {amount}p at {}", who(from), who(to), spot(s)),
        Event::Gave { from, to, amount } => format!("{} paid {} {amount}p", who(from), who(to)),
        Event::Bank { seat, what, amount } if what.pays() => {
            format!("{} paid the Walrus {amount}p", who(seat))
        }
        Event::Bank { seat, amount, .. } => format!("{} got {amount}p", who(seat)),
        Event::Fee { seat, amount } => format!("{} paid {amount}p", who(seat)),
        Event::Bought { seat, spot: s } => format!("{} claimed {}", who(seat), spot(s)),
        Event::BoughtOut {
            seat,
            from,
            spot: s,
        } => format!("{} bought {} off {}", who(seat), spot(s), who(from)),
        Event::Built {
            seat,
            spot: s,
            level,
        } => format!(
            "{} built {} on {}",
            who(seat),
            if level > 1 { "a lodge" } else { "an igloo" },
            spot(s)
        ),
        Event::Card { seat, card } => format!("{} thawed {}", who(seat), CARDS[card].0),
        Event::Hey {
            by, caught: true, ..
        } => format!("{}: HEY! Caught him.", who(by)),
        Event::Hey {
            by, caught: false, ..
        } => format!("{}: HEY! ...he is wounded.", who(by)),
        Event::Round { n } => format!("Round {n}"),
    })
}

fn receipt_words(what: For) -> &'static str {
    match what {
        For::WarmUp => "warm-up",
        For::FishingHole => "the catch",
        For::HotSpring => "hot spring",
        For::Supper => "fish supper",
        For::Card => "legend",
        For::Spot => "for the spot",
        For::Building => "for building",
    }
}

/// Draw the table; the move the player clicked, if any.
pub fn show(ui: &mut egui::Ui, view: &View, table: &Table) -> Option<Move> {
    let mut chosen = None;
    let width = ui.available_width();
    // Room for a column beside the board, or else the seats go above it and
    // the story below.
    let beside = width >= 480.0 + GAP + SIDE;
    // As large as the page allows, without the board's foot going out of sight.
    let tall = (ui.clip_rect().height() - 220.0).max(480.0);
    let w = if beside { width - SIDE - GAP } else { width };
    let w = w.min(tall / 0.64).min(1100.0);
    let h = (w * 0.64).clamp(372.0, 704.0);
    if !beside {
        ui.horizontal_wrapped(|ui| {
            for seat in 0..view.players.len() {
                purse(ui, view, table, seat);
                ui.add_space(GAP);
            }
        });
        ui.add_space(4.0);
    }
    // One block for both, so what is placed inside can't move what follows.
    let across = if beside { w + GAP + SIDE } else { w };
    let (line, _) = ui.allocate_exact_size(vec2(width.max(across), h), Sense::hover());
    let area = Rect::from_min_size(
        pos2(line.center().x - across / 2.0, line.top()),
        vec2(across, h),
    );
    let rect = Rect::from_min_size(area.min, vec2(w, h));
    board(ui, rect, view, table, &mut chosen);
    if beside {
        let column = Rect::from_min_max(pos2(rect.right() + GAP, area.top()), area.max);
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(column));
        for seat in 0..view.players.len() {
            purse(ui, view, table, seat);
        }
        ui.separator();
        story(ui, view, table, 8);
    }
    if !beside {
        story(ui, view, table, 4);
    }
    chosen
}

fn board(ui: &mut egui::Ui, rect: Rect, view: &View, table: &Table, chosen: &mut Option<Move>) {
    let painter = ui
        .painter()
        .with_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
    let size = vec2(rect.width() / ACROSS as f32, rect.height() / DOWN as f32);
    let tile = |space: usize| {
        let (x, y) = cell(space);
        Rect::from_min_size(rect.min + vec2(x as f32 * size.x, y as f32 * size.y), size).shrink(2.0)
    };
    // How much bigger than drawn the board is.
    let k = (rect.width() / 760.0).max(1.0);
    let small = egui::FontId::proportional(10.0 * k);
    let wrapped = |painter: &Painter, top: Pos2, text: &str, color: Color32| {
        let mut job =
            egui::text::LayoutJob::simple(text.to_owned(), small.clone(), color, size.x - 8.0);
        job.halign = egui::Align::Center;
        let galley = painter.layout_job(job);
        painter.galley(top, galley, color);
    };
    for (space, &at) in BOARD.iter().enumerate() {
        let r = tile(space);
        let spot = match at {
            Space::Spot(s) => Some(s),
            _ => None,
        };
        let owner = spot.and_then(|s| view.spots[s].owner);
        let line = owner.map_or_else(|| kit::pal::muted().gamma_multiply(0.5), colour);
        kit::paint::neon_rect(
            &painter,
            r,
            if owner.is_some() { 1.6 } else { 1.0 },
            line,
            if owner.is_some() { 0.5 } else { 0.0 },
        );
        wrapped(
            &painter,
            pos2(r.center().x, r.top() + 2.0),
            label(space),
            if spot.is_some() {
                kit::pal::text()
            } else {
                kit::accent()
            },
        );
        let Some(s) = spot else { continue };
        let worth = if owner.is_some() {
            format!("rent {}", view.rent(s))
        } else {
            format!("{}p", SPOT_LIST[s].1)
        };
        painter.text(
            pos2(r.left() + 4.0, r.bottom() - 2.0),
            Align2::LEFT_BOTTOM,
            worth,
            small.clone(),
            kit::pal::muted(),
        );
        house(
            &painter,
            pos2(r.right() - 11.0, r.bottom() - 3.0),
            view.spots[s].level,
            line,
        );
        if let Some((m, words)) = table.your.and_then(|me| offer(view, me, s)) {
            let click = ui
                .interact(r, ui.scope_id().with(("row_spot", s)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            kit::paint::neon_rect(
                &painter,
                r.shrink(3.0),
                1.4,
                kit::pal::amber(),
                if click.hovered() { 1.0 } else { 0.5 },
            );
            painter.text(
                r.center() + vec2(0.0, 6.0 * k),
                Align2::CENTER_CENTER,
                words,
                small.clone(),
                kit::pal::amber(),
            );
            if click.clicked() {
                *chosen = Some(m);
            }
        }
    }

    // The pieces, back rows first so a taller buddy stands in front.
    let mut pieces: Vec<(Pos2, usize)> = (0..view.players.len())
        .map(|seat| {
            let at = view.players[seat].pos;
            let here: Vec<usize> = (0..view.players.len())
                .filter(|&s| view.players[s].pos == at)
                .collect();
            let nth = here.iter().position(|&s| s == seat).unwrap_or(0);
            let r = tile(at);
            let step = (r.width() - 16.0) / here.len().max(3) as f32;
            (
                pos2(r.left() + 14.0 + step * nth as f32, r.bottom() - 11.0),
                seat,
            )
        })
        .collect();
    pieces.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    for (foot, seat) in pieces {
        if view.turn == seat && view.phase != Phase::Over {
            kit::paint::glow(
                &painter,
                foot - vec2(0.0, 8.0),
                20.0,
                colour(seat).gamma_multiply(0.5),
            );
        }
        painter.line_segment(
            [foot + vec2(-9.0, 2.0), foot + vec2(9.0, 2.0)],
            Stroke::new(2.0, colour(seat)),
        );
        match table.looks.get(seat).and_then(|l| l.as_ref()) {
            Some(look) => banada_ui::buddy::paint_buddy(
                &painter,
                look,
                foot,
                40.0 * k,
                banada_ui::sprite::Pose::default(),
            ),
            None => {
                painter.circle_stroke(foot - vec2(0.0, 7.0), 6.0, Stroke::new(1.6, colour(seat)));
            }
        }
    }

    let lake = Rect::from_min_max(rect.min + size, rect.max - size).shrink(8.0);
    middle(ui, lake, view, table, chosen);
}

/// The lake: the Walrus, the dice, what he just counted and what to do.
fn middle(ui: &mut egui::Ui, lake: Rect, view: &View, table: &Table, chosen: &mut Option<Move>) {
    let painter = ui.painter().with_clip_rect(lake.intersect(ui.clip_rect()));
    let k = (lake.width() / 560.0).clamp(1.0, 1.5);
    let face = match view.events.last() {
        Some(Event::Hey { caught: true, .. }) => Walrus::Surprised,
        Some(Event::Hey { caught: false, .. }) => Walrus::Pleased,
        Some(Event::Bank { .. }) => Walrus::Thinking,
        _ => Walrus::Calm,
    };
    banada_ui::igloo_art::paint_walrus(
        &painter,
        pos2(lake.left() + 40.0 * k, lake.top() + 66.0 * k),
        68.0 * k,
        face,
        Default::default(),
    );
    painter.text(
        pos2(lake.left() + 40.0 * k, lake.top() + 70.0 * k),
        Align2::CENTER_TOP,
        format!("Sock {}p", view.sock),
        egui::FontId::monospace(10.0 * k),
        kit::pal::muted(),
    );
    painter.text(
        pos2(lake.right(), lake.top()),
        Align2::RIGHT_TOP,
        format!("round {} of {}", view.round, view.rounds),
        egui::FontId::monospace(11.0 * k),
        kit::pal::muted(),
    );
    die(
        &painter,
        pos2(lake.right() - 56.0 * k, lake.top() + 36.0 * k),
        view.dice[0],
        kit::accent(),
    );
    die(
        &painter,
        pos2(lake.right() - 18.0 * k, lake.top() + 36.0 * k),
        view.dice[1],
        kit::accent(),
    );

    // His latest receipts, each open to a shout.
    let slips = Rect::from_min_max(
        pos2(lake.left() + 84.0 * k, lake.top() + 14.0 * k),
        pos2(lake.right() - 80.0 * k, lake.top() + 92.0 * k),
    );
    {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(slips));
        for r in view.receipts.iter().rev().filter(|r| !r.closed).take(3) {
            ui.horizontal(|ui| {
                // Owed and counted, both shown: spotting the gap is the game.
                let text = format!(
                    "{}: {} {}p, counted {}p",
                    name(table, r.seat),
                    receipt_words(r.what),
                    r.right,
                    r.counted
                );
                ui.label(
                    RichText::new(text)
                        .size(10.5 * k)
                        .color(kit::pal::text_body()),
                );
                if table.your.is_some()
                    && view.phase != Phase::Over
                    && kit::small_button(ui, "HEY!", true)
                {
                    *chosen = Some(Move::Hey { receipt: r.id });
                }
            });
        }
    }

    let below = Rect::from_min_max(pos2(lake.left(), lake.top() + 96.0 * k), lake.max);
    {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(below));
        ui.vertical_centered(|ui| {
            if let Some(scores) = &view.scores {
                thaw(ui, view, table, scores);
                return;
            }
            if let Some(card) = view.card {
                ui.label(RichText::new(CARDS[card].0).color(kit::accent()).strong());
                ui.label(
                    RichText::new(CARDS[card].1)
                        .size(11.0 * k)
                        .color(kit::pal::text_body()),
                );
                ui.add_space(4.0);
            }
            if table.your != Some(view.turn) {
                ui.label(
                    RichText::new(format!("{} is up", name(table, view.turn)))
                        .color(kit::pal::muted()),
                );
                return;
            }
            actions(ui, view, view.turn, chosen);
        });
    }
}

fn actions(ui: &mut egui::Ui, view: &View, me: usize, chosen: &mut Option<Move>) {
    let hint = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).size(11.5).color(kit::pal::text_body()));
    };
    match view.phase {
        Phase::Roll => {
            if kit::primary_button(ui, "ROLL", true) {
                *chosen = Some(Move::Roll);
            }
        }
        Phase::Pick => {
            let doubles = view.dice[0] == view.dice[1];
            hint(ui, "Move by which die?".to_owned());
            for die in 0..if doubles { 1 } else { 2 } {
                let text = format!("{}: {}", view.dice[die], label(view.landing(die)));
                if kit::secondary_button(ui, &text, true) {
                    *chosen = Some(Move::Pick { die });
                }
            }
        }
        Phase::Buy { spot } => {
            let (spot_name, price) = SPOT_LIST[spot];
            if kit::primary_button(
                ui,
                &format!("CLAIM {} FOR {price}p", spot_name.to_uppercase()),
                true,
            ) {
                *chosen = Some(Move::Buy);
            }
            if kit::small_button(ui, "Leave it", true) {
                *chosen = Some(Move::Skip);
            }
        }
        Phase::BuyOut { spot } => {
            let (spot_name, price) = SPOT_LIST[spot];
            hint(
                ui,
                format!("It's bare: they have to sell {spot_name} for double."),
            );
            if kit::primary_button(ui, &format!("BUY IT OUT FOR {}p", 2 * price), true) {
                *chosen = Some(Move::BuyOut);
            }
            if kit::small_button(ui, "Leave it", true) {
                *chosen = Some(Move::Skip);
            }
        }
        Phase::Stall => {
            let mut what = format!(
                "Click a lit spot: an igloo kit at half cost, or a sled ride ({SLED_FARE}p)."
            );
            if view.kit_spots(me).is_empty() && !view.can_sled(me) {
                what = "Nothing else you can use today.".to_owned();
            }
            hint(ui, what);
            if kit::secondary_button(ui, &format!("Fish supper: +{SUPPER}p"), true) {
                *chosen = Some(Move::Supper);
            }
        }
        Phase::FreeIgloo => hint(ui, "Click a lit spot for your free igloo.".to_owned()),
        Phase::SledDog => hint(
            ui,
            "Click any lit spot and the sled dog takes you.".to_owned(),
        ),
        Phase::Build => {
            hint(
                ui,
                "Click a lit spot to build, or end your turn.".to_owned(),
            );
            if kit::secondary_button(ui, "End turn", true) {
                *chosen = Some(Move::Skip);
            }
        }
        Phase::Over => {}
    }
}

/// The Thaw: who has what.
fn thaw(ui: &mut egui::Ui, view: &View, table: &Table, scores: &[banada_core::games_board::Score]) {
    ui.label(
        RichText::new("The ice breaks")
            .color(kit::accent())
            .size(16.0),
    );
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by_key(|&s| {
        (
            std::cmp::Reverse(scores[s].total()),
            std::cmp::Reverse(view.owned(s)),
        )
    });
    if let Some(&first) = order.first() {
        let wins = if table.your == Some(first) {
            "win"
        } else {
            "wins"
        };
        ui.label(RichText::new(format!("{} {wins}.", name(table, first))).color(colour(first)));
    }
    egui::Grid::new("row_thaw")
        .spacing(vec2(12.0, 2.0))
        .show(ui, |ui| {
            for head in ["", "pebbles", "spots", "built", "mayor", "sock", "total"] {
                ui.label(RichText::new(head).size(10.0).color(kit::pal::muted()));
            }
            ui.end_row();
            for seat in order {
                let s = &scores[seat];
                ui.label(RichText::new(name(table, seat)).color(colour(seat)));
                for n in [s.cash, s.spots, s.buildings, s.mayor, s.sock] {
                    ui.label(RichText::new(n.to_string()).size(11.0));
                }
                ui.label(
                    RichText::new(s.total().to_string())
                        .size(12.0)
                        .color(kit::pal::text()),
                );
                ui.end_row();
            }
        });
}

/// A seat's name and pebbles; more on hover.
fn purse(ui: &mut egui::Ui, view: &View, table: &Table, seat: usize) {
    let p = &view.players[seat];
    let turn = view.turn == seat && view.phase != Phase::Over;
    let tab = if p.cash < 0 {
        ". On the Walrus's Tab"
    } else {
        ""
    };
    let more = format!(
        "{} spots, worth {}p in all{tab}",
        view.owned(seat),
        view.total(seat)
    );
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{}{}",
                if turn { "> " } else { "" },
                name(table, seat)
            ))
            .color(colour(seat)),
        );
        ui.label(RichText::new(format!("{}p", p.cash)).color(if p.cash < 0 {
            kit::pal::amber()
        } else {
            kit::pal::text()
        }))
        .on_hover_text(more);
    });
}

/// The last few things that happened.
fn story(ui: &mut egui::Ui, view: &View, table: &Table, most: usize) {
    let mut lines: Vec<String> = view
        .events
        .iter()
        .rev()
        .filter_map(|e| told(table, e))
        .take(most)
        .collect();
    lines.reverse();
    for line in lines {
        ui.label(RichText::new(line).size(10.5).color(kit::pal::muted()));
    }
}
