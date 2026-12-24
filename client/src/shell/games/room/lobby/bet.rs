//! Opening a table: the chips (for fun, or a buy-in), what is bet, and the two
//! buttons. The rules and the words are `pot`'s; this lays them out.

use banada_core::{rooms::GameKind, shells::Shells};
use banada_ui::{
    self as kit,
    fit::{soft, Button, Fit, Part, Under},
    mono, mono_bold, text,
};
use eframe::egui::{self, vec2, Align, CursorIcon, Galley, Rect, Sense, Shape, Stroke};
use serde_json::Value;

use super::{
    super::{pot, GameRoom},
    games::Choice,
};
use crate::games::{
    economy::{pot as money, stake_time},
    save::IglooSave,
};

/// What the table being looked at can be opened for.
pub struct Offer {
    pub kind: &'static GameKind,
    pub chips: Vec<pot::Chip>,
    /// The one picked; 0 for fun.
    pub stake: u32,
    /// What it puts down (nothing for the trophy).
    bet: Shells,
    /// The rules, the pot's words and why something is off.
    pub notes: Vec<String>,
    pub can_open: bool,
}

/// What was pressed.
pub enum Pressed {
    Stake(u32),
    Open,
    Buddies,
}

pub fn offer(room: &GameRoom, save: &IglooSave, kind: &'static GameKind, options: &Value) -> Offer {
    let (chips, stake) = room.buy_ins(save, kind);
    let slow = stake > 0 && kind.by_post(options);
    let (unit, free) = money::terms(save, stake);
    // Why the picked chip is off; the others say theirs under the pointer.
    let mut notes: Vec<String> = chips
        .iter()
        .filter(|c| c.stake == stake)
        .find_map(|c| c.why.clone())
        .into_iter()
        .collect();
    if slow {
        notes.push("A game over days is for fun only.".to_owned());
    }
    // What can be won, before a table is opened.
    if stake > 0 {
        notes.push(money::win_words(save, stake, unit, free, 2, false));
    }
    if room.closed.early.contains(&kind.game) {
        notes.push("Not open to your friends yet.".to_owned());
    }
    let can_open = match stake {
        0 => room.service.is_some() && kind.pot != banada_core::pot::Pot::Only,
        n => !slow && room.free() && room.off(save, n).is_none(),
    };
    let bet = if stake == 0 || free {
        Shells::ZERO
    } else {
        money::price(save, stake)
    };
    Offer {
        kind,
        chips,
        stake,
        bet,
        notes,
        can_open,
    }
}

/// A chip's side, and the room between two.
const CHIP: f32 = 104.0;
const BETWEEN: f32 = 16.0;

/// How wide the chips are at `zoom`, in units.
pub fn chips_width(offer: &Offer, zoom: f32) -> f32 {
    let n = offer.chips.len() as f32;
    (n * CHIP + (n - 1.0).max(0.0) * BETWEEN) * zoom
}

/// The chips in a row from (x, y). One that can't be paid is dashed and says
/// why under the pointer.
pub fn chips(
    ui: &mut egui::Ui,
    fit: Fit,
    x: f32,
    y: f32,
    zoom: f32,
    offer: &Offer,
) -> Option<Pressed> {
    let mut pressed = None;
    for (i, chip) in offer.chips.iter().enumerate() {
        let side = CHIP * zoom;
        let rect = fit.rect(x + i as f32 * (CHIP + BETWEEN) * zoom, y, side, side);
        let (on, can) = (chip.stake == offer.stake, chip.why.is_none());
        let sense = if can { Sense::click() } else { Sense::hover() };
        let response = ui.interact(rect, ui.scope_id().with(("chip", chip.stake)), sense);
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, can, on, &chip.name));
        let ring = match chip.stake {
            _ if on => kit::pal::amber(),
            0 => kit::pal::muted(),
            25 => kit::pal::mint(),
            50 => kit::pal::amber(),
            _ => kit::pal::violet(),
        };
        let alpha = if can { 1.0 } else { 0.35 };
        let ring = ring.gamma_multiply(alpha);
        let painter = ui.painter();
        let (at, radius) = (rect.center(), rect.width() / 2.0);
        if on {
            soft(
                painter,
                rect,
                radius,
                ring.gamma_multiply(0.6 * kit::look().glow),
                fit.len(24.0),
                false,
            );
        }
        painter.circle_filled(at, radius, kit::look().ground);
        let circle = |r: f32| -> Vec<egui::Pos2> {
            (0..=64)
                .map(|i| at + egui::Vec2::angled(i as f32 / 64.0 * std::f32::consts::TAU) * r)
                .collect()
        };
        let line = Stroke::new(fit.len(2.5 * zoom).max(1.0), ring);
        if can {
            painter.circle_stroke(at, radius - line.width / 2.0, line);
        } else {
            painter.extend(Shape::dashed_line(
                &circle(radius - line.width / 2.0),
                line,
                fit.len(8.0 * zoom),
                fit.len(7.0 * zoom),
            ));
        }
        // The chip's marks round its edge.
        let inner = radius - fit.len(8.0 * zoom);
        let mark = ring.gamma_multiply(if on || response.hovered() && can {
            1.0
        } else {
            0.6
        });
        let around = std::f32::consts::TAU * inner;
        let dash = around / 28.0;
        painter.extend(Shape::dashed_line(
            &circle(inner),
            Stroke::new(fit.len(7.0 * zoom), mark),
            dash,
            dash,
        ));
        let size = if chip.stake == 0 { 19.0 } else { 24.0 } * zoom;
        let color = if on {
            kit::pal::amber()
        } else {
            kit::pal::text()
        }
        .gamma_multiply(alpha);
        let lay = |size: f32| {
            let mut job = kit::spaced_job(&chip.short, fit.font(mono_bold, size), color, 0.0);
            job.halign = Align::Center;
            // "FOR" over "FUN".
            job.wrap = Default::default();
            job.break_on_newline = true;
            painter.layout_job(job)
        };
        let mut galley = lay(size);
        let room = rect.width() - fit.len(30.0 * zoom);
        if galley.size().x > room {
            galley = lay(size * room / galley.size().x);
        }
        painter.galley(at - vec2(0.0, galley.size().y / 2.0), galley, color);
        let response = match &chip.why {
            Some(why) => response.on_hover_text(format!("{}: {why}", chip.name)),
            None => response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&chip.name),
        };
        if can && response.clicked() {
            pressed = Some(Pressed::Stake(chip.stake));
        }
    }
    pressed
}

/// "84,000" and "shells, winner takes the pot", or that nothing is.
fn bet_words(offer: &Offer) -> (String, String) {
    let time = stake_time(offer.stake).1;
    match () {
        _ if offer.stake == 0 => ("Nothing".to_owned(), "this one is for fun".to_owned()),
        _ if offer.bet.is_zero() => ("Nothing".to_owned(), format!("for the trophy, {time}")),
        _ => (
            kit::roll::digits(offer.bet),
            "shells, winner takes the pot".to_owned(),
        ),
    }
}

/// "Your bet" and what it is, its top at `y`.
pub fn bet_block(ui: &egui::Ui, fit: Fit, x: f32, y: f32, width: f32, offer: &Offer) {
    let painter = ui.painter();
    let (figure, words) = bet_words(offer);
    fit.label(
        painter,
        x,
        y + 16.0,
        Align::Min,
        16.0,
        kit::pal::amber(),
        "Your bet",
    );
    fit.words(
        painter,
        x,
        y + 52.0,
        Align::Min,
        mono,
        32.0,
        0.0,
        kit::pal::text(),
        width,
        &figure,
    );
    let mut job = kit::spaced_job(&words, fit.font(text, 18.0), kit::pal::muted(), 0.0);
    job.wrap.max_width = fit.len(width);
    job.wrap.max_rows = 2;
    painter.galley(
        fit.pos(x, y + 76.0),
        painter.layout_job(job),
        kit::pal::muted(),
    );
}

/// The notes wrapped to `width`, and how tall they are in units.
pub fn notes(
    ui: &egui::Ui,
    fit: Fit,
    width: f32,
    offer: &Offer,
    centred: bool,
) -> (Vec<std::sync::Arc<Galley>>, f32) {
    let galleys: Vec<_> = offer
        .notes
        .iter()
        .map(|note| {
            let mut job = kit::spaced_job(note, fit.font(text, 17.0), kit::pal::muted(), 0.0);
            job.wrap.max_width = fit.len(width);
            job.wrap.max_rows = 3;
            job.halign = if centred { Align::Center } else { Align::Min };
            ui.painter().layout_job(job)
        })
        .collect();
    let tall = galleys.iter().map(|g| g.size().y / fit.k).sum();
    (galleys, tall)
}

pub fn paint_notes(
    ui: &egui::Ui,
    fit: Fit,
    x: f32,
    mut y: f32,
    galleys: Vec<std::sync::Arc<Galley>>,
) {
    for galley in galleys {
        let tall = galley.size().y / fit.k;
        ui.painter()
            .galley(fit.pos(x, y), galley, kit::pal::muted());
        y += tall;
    }
}

/// How the two buttons are drawn: the units of their words, and their line.
pub struct Look {
    pub open: f32,
    pub buddies: f32,
    /// Under the pointer on "Open a table".
    pub tip: Option<String>,
}

/// "Open a table", the page's one lit button, and "Against buddies" for a
/// game that can be played with them.
pub fn buttons(
    ui: &mut egui::Ui,
    fit: Fit,
    open: Rect,
    buddies: Rect,
    look: &Look,
    offer: &Offer,
) -> Option<Pressed> {
    let mut pressed = None;
    let under = match () {
        _ if offer.stake == 0 => "for fun, friends can sit down".to_owned(),
        _ if offer.bet.is_zero() => "for the trophy, friends can sit down".to_owned(),
        _ => format!("bet {}, friends can sit down", offer.bet.short()),
    };
    let against = offer.kind.pot != banada_core::pot::Pot::Only && offer.kind.fill > 0;
    // Alone it stands in the middle.
    let open = if against {
        open
    } else {
        Rect::from_center_size(open.union(buddies).center(), open.size())
    };
    let parts = [Part::Words("Open a table")];
    let lit = Button {
        under: Some(Under::Words(under)),
        size: look.open,
        border: 3.0,
        radius: 20.0,
        enabled: offer.can_open,
        ..Button::lit("Open a table", &parts)
    };
    let mut response = fit.button(ui, open, &lit);
    if let Some(tip) = &look.tip {
        response = response.on_hover_text(tip).on_disabled_hover_text(tip);
    }
    if response.clicked() {
        pressed = Some(Pressed::Open);
    }
    if against {
        let parts = [Part::Words("Against buddies")];
        let quiet = Button {
            under: Some(Under::Words("starts now, for fun".to_owned())),
            size: look.buddies,
            radius: 20.0,
            ..Button::outline("Against buddies", &parts, kit::accent())
        };
        if fit.button(ui, buddies, &quiet).clicked() {
            pressed = Some(Pressed::Buddies);
        }
    }
    pressed
}

/// The way into a game with a page of its own. Whether it was pressed.
pub fn play(ui: &mut egui::Ui, fit: Fit, at: Rect, size: f32, game: Choice) -> bool {
    let under = if game.alone() {
        "starts when you're ready"
    } else {
        "alone or with friends"
    };
    let parts = [Part::Words("Play")];
    let lit = Button {
        under: Some(Under::Words(under.to_owned())),
        size,
        border: 3.0,
        radius: 20.0,
        ..Button::lit("Play", &parts)
    };
    fit.button(ui, at, &lit).clicked()
}
