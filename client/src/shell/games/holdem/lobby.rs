//! The friends' table between games: who is seated and what for, the month's
//! wins and who holds the Lucky Tusk; and how the last game ended.

use banada_core::shells::Shells;
use std::time::Duration;

use banada_core::holdem::{Answer, Ask, GameEnd, Kind, SEATS};

use super::{
    super::{tabletop as tt, *},
    friends::{face, mine_of, name_of, Face, FriendsSide},
};
use crate::{
    games::economy::{
        holdem as money,
        pot::{self, Sum},
        stake_time,
    },
    shell::buddy,
};

/// How long the tusk takes to get to its new holder.
const TUSK_MOVES: f64 = 1.2;

pub(super) fn ordinal(n: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th", "6th"]
        .get(n.wrapping_sub(1))
        .copied()
        .unwrap_or("last")
}

/// The player's own terms for a seat of `chips`: those of the seat this PC
/// holds, else what one bought now would have.
fn terms(save: &IglooSave, chips: u32) -> (Shells, bool) {
    money::held(save)
        .filter(|h| h.chips == chips)
        .map_or_else(|| pot::terms(save, chips), |h| (h.unit, h.free))
}

fn kind_line(save: &IglooSave, kind: Kind) -> String {
    match kind {
        Kind::Chips => "Chips game: free, the Walrus pays".to_owned(),
        Kind::Shells(n) => {
            let (unit, free) = terms(save, n);
            format!(
                "Shell game: you bet {}",
                if free {
                    "nothing, it's for the trophy".to_owned()
                } else {
                    pot::bet_words(n, unit, free)
                }
            )
        }
    }
}

/// Why a seat at this game can't be bought right now.
fn why_not(save: &IglooSave, kind: Kind) -> Option<String> {
    let stake = money::stake(kind);
    if money::can_buy(save, kind) || money::held(save).is_some() {
        return None;
    }
    Some(if save.poker.hold.is_some() {
        "A buy-in of yours is in a game in the game room. One at a time.".to_owned()
    } else if save.shells < pot::price(save, stake) {
        format!("A seat is {} shells.", pot::price(save, stake).words())
    } else {
        format!(
            "The Walrus's help can't buy a seat: you'd need {}.",
            (pot::price(save, stake) + save.helped).words()
        )
    })
}

/// One of the things to play for.
fn choice(ui: &mut egui::Ui, page: &tt::Stage, label: &str, chosen: bool, enabled: bool) -> bool {
    let k = page.u;
    let galley = ui.painter().layout_job(kit::spaced_job(
        &label.to_uppercase(),
        kit::mono_bold(13.0 * k),
        kit::pal::text(),
        0.08,
    ));
    let (rect, _) =
        ui.allocate_exact_size(vec2(galley.size().x + 26.0 * k, 36.0 * k), Sense::hover());
    let response = pick_box(ui, rect, ("holdem-kind", label), label, chosen, enabled);
    let color = match () {
        _ if !enabled => kit::pal::muted().gamma_multiply(0.6),
        _ if chosen => kit::pal::warm_white(),
        _ => kit::pal::muted(),
    };
    ui.painter().galley_with_override_text_color(
        rect.center() - galley.size() / 2.0,
        galley,
        color,
    );
    response.clicked()
}

pub(super) fn show(
    side: &mut FriendsSide,
    ui: &mut egui::Ui,
    page: &tt::Stage,
    desk: &mut Desk,
    friends: &[Friend],
    answer: &Answer,
) {
    let me = mine_of(answer).map(|m| m.0);
    let seated = answer
        .chairs
        .iter()
        .filter(|c| !c.key.is_empty() && !c.reserved)
        .count();
    seats(ui, page, desk, friends, answer);
    tt::gap(ui, page, 8.0);
    // The first to sit picks.
    if answer.kind.is_none() && me.is_none() {
        tt::say(
            ui,
            page,
            "The first to sit picks what you play for.",
            16.0,
            kit::pal::muted(),
        );
        tt::gap(ui, page, 4.0);
        kit::centred_row(ui, "holdem-kinds", |ui| {
            ui.spacing_mut().item_spacing.x = page.len(8.0);
            let save = desk.igloo.get();
            if choice(ui, page, "Chips game", side.choice == Kind::Chips, true) {
                side.choice = Kind::Chips;
                ui.ctx().request_repaint();
            }
            for n in money::BUY_INS {
                let kind = Kind::Shells(n);
                let time = stake_time(n).1;
                let label = if pot::terms(save, n).1 {
                    time.to_owned()
                } else {
                    format!("{}, {time}", pot::price(save, n).short())
                };
                if choice(
                    ui,
                    page,
                    &label,
                    side.choice == kind,
                    money::can_buy(save, kind),
                ) {
                    side.choice = kind;
                    ui.ctx().request_repaint();
                }
            }
        });
        tt::gap(ui, page, 4.0);
        if !money::can_buy(desk.igloo.get(), side.choice) && desk.igloo.get().poker.hold.is_none() {
            side.choice = Kind::Chips;
        }
    }
    let kind = answer.kind.unwrap_or(side.choice);
    tt::say_strong(
        ui,
        page,
        &kind_line(desk.igloo.get(), kind),
        20.0,
        kit::pal::warm_white(),
    );
    if let Kind::Shells(n) = kind {
        let (unit, free) = terms(desk.igloo.get(), n);
        // Counting the player's own seat.
        let paid = (seated + usize::from(me.is_none())).min(SEATS);
        tt::say(
            ui,
            page,
            &pot::win_words(desk.igloo.get(), n, unit, free, paid, paid == SEATS),
            17.0,
            kit::pal::text(),
        );
    }
    tt::gap(ui, page, 8.0);
    kit::centred_row(ui, "holdem-lobby", |ui| {
        ui.spacing_mut().item_spacing.x = page.len(16.0);
        match me {
            None => {
                let can = side.free()
                    && money::can_buy(desk.igloo.get(), kind)
                    && seated < SEATS
                    && !answer.settling;
                if tt::button(
                    ui,
                    page,
                    "Take a seat",
                    "",
                    tt::Weight::Main,
                    can,
                    260.0,
                    desk.moves,
                ) {
                    side.sit(desk, answer.game, kind);
                    ui.ctx().request_repaint();
                }
            }
            Some(_) => {
                if seated >= 2
                    && tt::button(
                        ui,
                        page,
                        "Deal",
                        "",
                        tt::Weight::Main,
                        side.free(),
                        220.0,
                        desk.moves,
                    )
                {
                    side.send(ui, Ask::Deal { game: answer.game });
                }
                if tt::button(
                    ui,
                    page,
                    "Leave seat",
                    "",
                    tt::Weight::Other,
                    side.free(),
                    200.0,
                    desk.moves,
                ) {
                    side.send(ui, Ask::Leave);
                }
            }
        }
    });
    tt::gap(ui, page, 4.0);
    let secs = side.service.left_ms().div_ceil(1000);
    let line = match () {
        _ if answer.settling => Some("Saving the last game.".to_owned()),
        _ if secs > 0 && seated >= 2 => Some(format!(
            "Deals in {secs} {}.",
            if secs == 1 { "second" } else { "seconds" }
        )),
        _ if me.is_some() => Some("Waiting for one more friend.".to_owned()),
        _ if answer.chairs.iter().any(|c| c.you && c.reserved) => {
            Some("A seat is kept for you, for a moment.".to_owned())
        }
        _ => why_not(desk.igloo.get(), kind),
    };
    if let Some(line) = line {
        tt::say(ui, page, &line, 17.0, kit::pal::text());
    }
    tt::gap(ui, page, 20.0);
    board(ui, page, desk, friends, answer);
}

/// The six seats in a row.
fn seats(ui: &mut egui::Ui, page: &tt::Stage, desk: &Desk, friends: &[Friend], answer: &Answer) {
    let k = page.u;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 118.0 * k), Sense::hover());
    let each = row.width() / SEATS as f32;
    let painter = ui.painter();
    for (i, chair) in answer.chairs.iter().enumerate() {
        let column = Rect::from_min_size(
            pos2(row.left() + each * i as f32, row.top()),
            vec2(each, row.height()),
        );
        let middle = column.center().x;
        if chair.key.is_empty() {
            let place = Rect::from_center_size(
                pos2(middle, column.top() + 44.0 * k),
                vec2(each - 24.0 * k, 72.0 * k),
            );
            let points = [
                place.left_top(),
                place.right_top(),
                place.right_bottom(),
                place.left_bottom(),
                place.left_top(),
            ];
            painter.extend(egui::Shape::dashed_line(
                &points,
                Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.45)),
                4.0,
                4.0,
            ));
            centred(
                painter,
                pos2(middle, column.top() + 100.0 * k),
                "Free seat",
                11.0 * k,
                kit::pal::muted(),
                0.14,
            );
            continue;
        }
        let Face { name, look, .. } = face(chair, desk, friends);
        if let Some(d) = look {
            let size = 72.0 * k * (0.65 + 0.35 * d.relative_size().min(1.0));
            let foot = buddy::standing(&d, pos2(middle, column.top() + 80.0 * k), size);
            let alpha = if chair.reserved { 0.45 } else { 1.0 };
            art::paint_buddy(
                painter,
                &d,
                foot,
                size,
                kit::sprite::Pose {
                    alpha,
                    ..Default::default()
                },
            );
        }
        if answer.tusk.as_deref() == Some(chair.key.as_str()) {
            igloo_art::paint_tusk(
                painter,
                pos2(middle + each.min(110.0 * k) * 0.34, column.top() + 78.0 * k),
                32.0 * k,
            );
        }
        let color = if chair.you {
            kit::accent()
        } else {
            kit::pal::warm_white()
        };
        let at = tt::words(
            painter,
            pos2(middle, column.top() + 94.0 * k),
            Align2::CENTER_CENTER,
            each - 6.0,
            &name,
            &tt::Type::strong(page, 15.0),
            color,
        );
        tt::named(ui, at, &name);
        if chair.reserved {
            centred(
                painter,
                pos2(middle, column.top() + 109.0 * k),
                "Kept",
                11.0 * k,
                kit::pal::muted(),
                0.14,
            );
        }
    }
}

/// This month's wins, and the tusk.
fn board(ui: &mut egui::Ui, page: &tt::Stage, desk: &Desk, friends: &[Friend], answer: &Answer) {
    tt::heading(ui, page, "This month's wins", kit::accent());
    tt::gap(ui, page, 4.0);
    if answer.board.is_empty() {
        tt::say(
            ui,
            page,
            "No games won yet this month.",
            16.0,
            kit::pal::muted(),
        );
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (key, wins) in &answer.board {
            let Face { name, look, .. } = name_of(key, desk, friends);
            let look = look.unwrap_or_else(|| Dressed::plain(banada_core::buddy::Buddy::of(key)));
            let score = format!("{wins} {}", if *wins == 1 { "win" } else { "wins" });
            tt::score_row(ui, page, 480.0, &name, &look, &score, kit::pal::amber());
        }
    });
    if let Some(holder) = &answer.tusk {
        tt::gap(ui, page, 8.0);
        let name = name_of(holder, desk, friends).name;
        let line = if name == "You" {
            "You hold the Lucky Tusk.".to_owned()
        } else {
            format!("{name} holds the Lucky Tusk.")
        };
        tusk_line(ui, page, &line);
    }
}

/// A line about the tusk, with it drawn in front.
fn tusk_line(ui: &mut egui::Ui, page: &tt::Stage, line: &str) {
    let k = page.u;
    let style = tt::Type::body(page, 17.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0 * k), Sense::hover());
    let at = tt::words(
        ui.painter(),
        row.center() + vec2(10.0 * k, 0.0),
        Align2::CENTER_CENTER,
        row.width() - 30.0 * k,
        line,
        &style,
        kit::pal::text(),
    );
    igloo_art::paint_tusk(
        ui.painter(),
        pos2(at.left() - 12.0 * k, row.bottom() - 3.0 * k),
        22.0 * k,
    );
    ui.ctx()
        .accesskit_node_builder(ui.scope_id().with(("tusk", line)), |node| {
            node.set_label(line)
        });
}

/// What the end of a game came to for the player.
fn outcome(end: &GameEnd, me: &str, sum: Option<Sum>) -> (String, String) {
    let mine = end.places.iter().find(|p| p.key == me);
    let title = match mine {
        Some(p) if p.place == 1 => "You win!".to_owned(),
        Some(p) => format!("You came {}", ordinal(usize::from(p.place))),
        None => "Game over".to_owned(),
    };
    let line = match (end.kind, mine) {
        // In the player's own shells: the site's sums are in chips.
        (Some(Kind::Shells(_)), _) => {
            sum.map_or_else(|| "Well played, all.".to_owned(), |s| pot::came_to(&s))
        }
        (_, Some(p)) if p.pay > 0 => format!(
            "The Walrus slides you {} shells.",
            Shells::from(p.pay).words()
        ),
        (_, Some(_)) => "No shells from the Walrus this time.".to_owned(),
        _ => "Well played, all.".to_owned(),
    };
    (title, line)
}

/// How the last game ended.
#[allow(clippy::too_many_arguments)]
pub(super) fn result(
    side: &mut FriendsSide,
    ui: &mut egui::Ui,
    page: &tt::Stage,
    desk: &mut Desk,
    friends: &[Friend],
    answer: &Answer,
    end: &GameEnd,
    since: f64,
    time: f64,
) {
    let me = buddy::key(desk.settings.get());
    let (title, line) = outcome(end, &me, side.paid.filter(|p| p.0 == end.game).map(|p| p.1));
    let k = page.u;
    tt::title(ui, page, &title);
    tt::say(ui, page, &line, 18.0, kit::pal::mint());
    // The tusk goes to whoever won a game with three or more friends.
    if let Some(holder) = &answer.tusk {
        let real = end.places.iter().filter(|p| p.real).count();
        let won = end.places.first().is_some_and(|p| &p.key == holder) && real >= 3;
        let name = name_of(holder, desk, friends).name;
        let line = match (won, name == "You") {
            (true, true) => "The Lucky Tusk comes to you.".to_owned(),
            (true, false) => format!("The Lucky Tusk goes to {name}."),
            (false, true) => "You still hold the Lucky Tusk.".to_owned(),
            (false, false) => format!("{name} still holds the Lucky Tusk."),
        };
        if won && desk.moves && time - since < TUSK_MOVES {
            let part = ((time - since) / TUSK_MOVES) as f32;
            let (row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0 * k), Sense::hover());
            let x = egui::lerp(
                row.left() + 40.0 * k..=row.center().x - 70.0 * k,
                1.0 - (1.0 - part).powi(3),
            );
            let hop = (part * std::f32::consts::PI).sin() * 24.0 * k;
            igloo_art::paint_tusk(
                ui.painter(),
                pos2(x, row.bottom() - 3.0 * k - hop),
                22.0 * k,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        } else {
            tusk_line(ui, page, &line);
        }
    }
    tt::gap(ui, page, 8.0);
    if tt::button(
        ui,
        page,
        "Next game",
        "",
        tt::Weight::Main,
        true,
        260.0,
        desk.moves,
    ) {
        side.seen = end.game;
        side.ending = None;
        ui.ctx().request_repaint();
    }
    tt::gap(ui, page, 4.0);
    if tt::button(
        ui,
        page,
        "Copy result",
        "",
        tt::Weight::Other,
        true,
        220.0,
        desk.moves,
    ) {
        let mine = desk
            .settings
            .get()
            .account
            .as_ref()
            .map_or("A friend", |a| a.name.as_str());
        let places: Vec<String> = end
            .places
            .iter()
            .map(|p| {
                let name = if p.key == me {
                    mine.to_owned()
                } else {
                    name_of(&p.key, desk, friends).name
                };
                format!("{} {name}", ordinal(usize::from(p.place)))
            })
            .collect();
        ui.ctx()
            .copy_text(format!("Igloo Hold'em in Banada: {}.", places.join(", ")));
    }
    tt::gap(ui, page, 8.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for place in &end.places {
            let Face { name, look, .. } = name_of(&place.key, desk, friends);
            let look =
                look.unwrap_or_else(|| Dressed::plain(banada_core::buddy::Buddy::of(&place.key)));
            // Only a chips game's pay is in shells.
            let pay = if place.pay > 0 && end.kind == Some(Kind::Chips) {
                format!(" · +{}", place.pay)
            } else {
                String::new()
            };
            let color = if place.key == me {
                kit::accent()
            } else {
                kit::pal::amber()
            };
            tt::score_row(
                ui,
                page,
                440.0,
                &name,
                &look,
                &format!("{}{pay}", ordinal(usize::from(place.place))),
                color,
            );
        }
    });
}
