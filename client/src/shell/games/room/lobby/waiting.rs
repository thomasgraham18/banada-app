//! "Waiting for someone": the tables there are, each a ticket with its one
//! button.

use banada_core::{buddy::Friend, rooms::RoomView};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    fit::{Button, Fit, Part},
    mono_bold, text, text_strong,
};
use eframe::egui::{self, Align};

use super::games::Picture;
use crate::shell::buddy;
use banada_ui::buddy as art;
use eframe::egui::{Painter, Pos2};
use super::super::{kind_of, look_of, pot, seated::face, GameRoom};
use crate::shell::{buddy::lineup, games::Desk};

pub struct Ticket {
    pub room: RoomView,
    /// The friend (or buddy) to show at the door.
    host: Option<Dressed>,
    game: Option<(Picture, egui::Color32)>,
    pub(super) title: String,
    what: String,
    /// What it costs to sit down, or "For fun", and why it can't be done.
    pub(super) notes: Vec<String>,
    /// Who sits there, once more than one does.
    with: Option<String>,
    /// The button's word, and whether it may be pressed. `None`: no button.
    button: Option<(&'static str, bool)>,
}

/// The tables there are: a turn of yours first, then those to join, then the
/// rest of yours and those to watch.
pub fn tickets(room: &GameRoom, rooms: &[RoomView], desk: &Desk, friends: &[Friend]) -> Vec<Ticket> {
    let mut tickets: Vec<(u8, Ticket)> = rooms.iter().filter_map(|r| ticket(room, r, desk, friends)).collect();
    tickets.sort_by_key(|t| t.0);
    tickets.into_iter().map(|t| t.1).collect()
}

fn ticket(room: &GameRoom, at: &RoomView, desk: &Desk, friends: &[Friend]) -> Option<(u8, Ticket)> {
    let kind = kind_of(at.game)?;
    let faces: Vec<_> = (0..at.seats.len()).map(|i| face(at, i, desk, friends)).collect();
    let host = at.host.as_ref().and_then(|key| friends.iter().find(|f| &f.key == key));
    let mine = at.your.is_some();
    let turn = at.your.is_some_and(|s| at.turn.contains(&s));
    // The buy-in still to be paid to sit down here.
    let buy = at.stake.filter(|_| !mine && !at.started);
    let why = buy.and_then(|n| room.off(desk.igloo.get(), n));
    let button = match () {
        _ if turn => Some("Your move"),
        _ if mine => Some("Open"),
        _ if !at.started => Some("Join"),
        _ => at.view.is_some().then_some("Watch"),
    };
    let button = button.map(|word| (word, buy.is_none() || (why.is_none() && room.free())));
    let other = host.map(lineup::owner).map(str::to_owned).or_else(|| faces.iter().enumerate().find(|(i, _)| at.your != Some(*i)).map(|(_, f)| f.name.clone()));
    let title = match (other, mine, at.started) {
        _ if mine && turn => "Your move".to_owned(),
        _ if mine && at.started => "Your game".to_owned(),
        _ if mine => "Your table".to_owned(),
        (Some(who), _, true) => format!("{who} is playing"),
        (Some(who), _, false) if kind.max == 2 => format!("{who} wants a game"),
        (Some(who), _, false) => format!("{who} opened a table"),
        (None, ..) => "An open table".to_owned(),
    };
    let what = match look_of(at.game) {
        Some(look) => format!("{}, {}", kind.name, look.short.to_lowercase()),
        None => kind.name.to_owned(),
    };
    let notes = match at.stake {
        _ if at.settling => vec!["Counting the pot.".to_owned()],
        // To be paid: what it takes, or why it can't be. Paid: what is down.
        Some(stake) => why.or_else(|| buy.map(|n| pot::seat_line(desk.igloo.get(), n))).or_else(|| pot::pot_line(desk.igloo.get(), at, stake)).into_iter().collect(),
        None => vec!["For fun".to_owned()],
    };
    let with = (faces.len() > 1).then(|| faces.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", "));
    // Whoever is at the door: the host, else the first other seat.
    let host = host.map(|f| Dressed::from_card(&f.card)).or_else(|| faces.iter().enumerate().find(|(i, _)| at.your != Some(*i)).and_then(|(_, f)| f.dressed)).or_else(|| Some(desk.dressed()));
    let rank = match () {
        _ if turn => 0,
        _ if !mine && !at.started => 1,
        _ if mine => 2,
        _ => 3,
    };
    let game = look_of(at.game).map(|look| (look.picture, (look.color)()));
    Some((rank, Ticket { room: at.clone(), host, game, title, what, notes, with, button }))
}

/// One ticket at unit (0, y), `width` wide. `compact`: the small
/// arrangement's low form. `hot`: the first, lit in mint. Returns its height
/// and whether its button was pressed.
pub fn draw(ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, compact: bool, hot: bool, ticket: &Ticket) -> (f32, bool) {
    let narrow = width < 600.0;
    let least = if compact { 92.0 } else { 148.0 };
    let painter = ui.painter().clone();
    // The buddy and the game, then the words, then the button.
    let buddy = least * if narrow { 0.62 } else { 0.8 };
    let sticker = if narrow && !compact { 0.0 } else { least * 0.6 };
    let words_at = 14.0 + buddy + 8.0 + if sticker > 0.0 { sticker + 8.0 } else { 0.0 } + 8.0;

    let font = if narrow { 17.0 } else { 19.0 };
    let (button_tall, pad) = (if compact { 48.0 } else { 60.0 }, if narrow { 15.0 } else { 24.0 });
    let button_wide = ticket.button.map_or(0.0, |(word, _)| {
        let job = kit::spaced_job(&word.to_uppercase(), fit.font(mono_bold, font), kit::pal::text(), 0.12);
        painter.layout_job(job).size().x / fit.k + 2.0 * pad
    });
    let right = if narrow { 16.0 } else { 22.0 };
    let wide = (width - words_at - button_wide - right - 8.0).max(80.0);

    let lay = |words: &str, of: fn(f32) -> egui::FontId, units: f32, color, rows: usize| {
        let mut job = kit::spaced_job(words, fit.font(of, units), color, 0.0);
        job.wrap.max_width = fit.len(wide);
        job.wrap.max_rows = rows;
        painter.layout_job(job)
    };
    let amber = ticket.notes.join(" ");
    let mut lines = vec![lay(&ticket.title, text_strong, if narrow { 20.0 } else { 23.0 }, kit::pal::text(), if narrow { 2 } else { 1 })];
    if compact {
        let both = if amber.is_empty() { ticket.what.clone() } else { format!("{} \u{b7} {amber}", ticket.what) };
        lines.push(lay(&both, text, 18.0, kit::pal::text(), 3));
    } else {
        lines.push(lay(&ticket.what, text, 18.0, kit::pal::text(), 2));
        if !amber.is_empty() {
            lines.push(lay(&amber, text, 18.0, kit::pal::amber(), 6));
        }
        if let Some(with) = &ticket.with {
            lines.push(lay(with, text, 17.0, kit::pal::muted(), 1));
        }
    }
    let words = lines.iter().map(|g| g.size().y / fit.k).sum::<f32>();
    let tall = (words + 24.0).max(least);

    let rect = fit.rect(0.0, y, width, tall);
    let mint = kit::pal::mint();
    if hot {
        fit.card(&painter, rect, 20.0, 2.5, mint, 1.0);
    } else {
        fit.card(&painter, rect, 20.0, 1.5, kit::look().line, 0.0);
    }
    if let Some(d) = &ticket.host {
        stand_buddy(&painter, d, fit.pos(14.0 + buddy / 2.0, y + tall / 2.0 + least * 0.4), fit.len(buddy.min(least * 0.82)), false);
    }
    if let Some((picture, color)) = ticket.game.filter(|_| sticker > 0.0) {
        picture(&painter, fit.rect(14.0 + buddy + 8.0, y + (tall - sticker) / 2.0, sticker, sticker), color);
    }
    let mut top = y + (tall - words) / 2.0;
    for galley in lines {
        let height = galley.size().y / fit.k;
        painter.galley(fit.pos(words_at, top), galley, kit::pal::text());
        top += height;
    }
    let mut pressed = false;
    if let Some((word, can)) = ticket.button {
        let at = fit.rect(width - right - button_wide, y + (tall - button_tall) / 2.0, button_wide, button_tall);
        let parts = [Part::Words(word)];
        let look = Button { size: font, enabled: can, glow: hot, ..Button::outline(word, &parts, mint) };
        pressed = ui.push_id(("ticket", ticket.room.id), |ui| fit.button(ui, at, &look).clicked()).inner;
    }
    (tall, pressed)
}

/// "Waiting for someone" and who is in, over the tickets. Returns its height.
pub fn heading(ui: &egui::Ui, fit: Fit, y: f32, width: f32, friends: &[Friend]) -> f32 {
    let painter = ui.painter();
    let title = fit.label(painter, 0.0, y + 10.0, Align::Min, 16.0, kit::pal::mint(), "Waiting for someone");
    let here = friends.iter().filter(|f| f.here).count();
    // The short form where the two would touch.
    let words = if width - title.width() / fit.k < 210.0 { format!("{here} online") } else { format!("{} in", kit::plural(here, "friend")) };
    fit.label(painter, width, y + 10.0, Align::Max, 16.0, kit::pal::muted(), &words);
    40.0
}

/// What stands where the tickets would. Returns its height.
pub fn nobody(ui: &egui::Ui, fit: Fit, y: f32, width: f32) -> f32 {
    let painter = ui.painter();
    let mut job = kit::spaced_job("Nobody is waiting. Open a table and friends get told.", fit.font(text, 19.0), kit::pal::muted(), 0.0);
    job.wrap.max_width = fit.len(width);
    job.wrap.max_rows = 3;
    let galley = painter.layout_job(job);
    let tall = galley.size().y / fit.k;
    painter.galley(fit.pos(0.0, y), galley, kit::pal::muted());
    tall
}

/// The first table in a corner of the room, said in two lines with its one
/// button, right of `width` units. Whether it was pressed.
pub fn corner(ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, more: usize, ticket: &Ticket) -> bool {
    let painter = ui.painter().clone();
    // A dark plate, so that the wall and its lamps don't run through the words.
    let tall = 58.0 + if ticket.notes.is_empty() { 0.0 } else { 26.0 } + if ticket.button.is_some() { 58.0 } else { 6.0 };
    painter.rect_filled(fit.rect(-6.0, y - 6.0, width + 18.0, tall), fit.len(16.0), kit::look().ground.gamma_multiply(0.82));
    fit.words(&painter, width, y + 14.0, Align::Max, mono_bold, 17.0, 0.14, kit::pal::mint(), width, &ticket.title.to_uppercase());
    let mut what = ticket.what.clone();
    if more > 0 {
        what += &format!(", and {more} more");
    }
    fit.words(&painter, width, y + 40.0, Align::Max, text, 17.0, 0.0, kit::pal::text(), width, &what);
    let mut y = y + 58.0;
    if let Some(note) = ticket.notes.first() {
        fit.words(&painter, width, y + 6.0, Align::Max, text, 15.0, 0.0, kit::pal::muted(), width, note);
        y += 26.0;
    }
    let Some((word, open)) = ticket.button else { return false };
    let parts = [Part::Words(word)];
    let button = Button { size: 16.0, enabled: open, ..Button::outline(word, &parts, kit::pal::mint()) };
    fit.button(ui, fit.rect(width - 120.0, y, 120.0, 46.0), &button).clicked()
}

/// `d` standing on `ground` in a picture `wide` points square.
fn stand_buddy(painter: &Painter, d: &Dressed, ground: Pos2, wide: f32, flip: bool) {
    let size = wide * (0.8 + 0.2 * d.relative_size().min(1.0));
    let foot = buddy::standing(d, ground, size);
    art::paint_buddy(painter, d, foot, size, kit::sprite::Pose { flip, ..Default::default() });
}
