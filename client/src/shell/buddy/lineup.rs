//! The friends' lineup on Home: everyone's buddy outside the igloo, the ones
//! whose owners have Banada running lit up, with what their PC is busy with
//! in a line under them. Pointing at one shows how far along
//! it is; clicking it offers to send the player's buddy over. Also the Snow
//! Run board, from the same cards.

use banada_core::buddy::{growth, Card, Doing, Feat, Friend, Stage, DAY_POINTS};
use banada_ui::{self as kit, buddy::{self as art, Dressed}, space, sprite::Pose, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, Rect, RichText, Sense};

use crate::{services::friends::Sent, shell::snow_run::metres};

/// A grown buddy's size, as on the board.
const SIZE: f32 = 72.0;
/// Room for a name of 14 letters, and for an aura.
const PLACE: f32 = 128.0;
/// How high an aura reaches over the ground.
const TALL: f32 = 122.0;
/// Under the violet line's top: the two lines of words.
const WORDS: f32 = 58.0;
/// Room for one more: what someone's PC is busy with.
const STATUS: f32 = 22.0;
/// How many the Snow Run board shows.
const BOARD: usize = 5;

/// "Sam", or what a friend without a name is called.
pub fn owner(f: &Friend) -> &str {
    if f.owner.is_empty() { "A friend" } else { &f.owner }
}

/// What it takes to send the player's buddy to a friend.
pub struct Outing<'a> {
    /// The player's buddy.
    pub name: &'a str,
    /// Appear Offline: it stays home.
    pub hidden: bool,
    pub how: &'a dyn Fn(&str) -> Option<Sent>,
}

/// The button's words, whether it can be pressed, and the line under it.
fn button(mine: &str, hidden: bool, how: Option<Sent>) -> (String, bool, Option<&'static str>) {
    let send = format!("Send {mine} over");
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
    }
}

struct Place<'a> {
    /// The friend's key; `None` for the player.
    key: Option<&'a str>,
    owner: &'a str,
    card: &'a Card,
    here: bool,
    status: Option<Doing>,
}

/// Nothing at all until there is someone besides the player. Returns the key
/// of the friend the player sends their buddy to.
pub fn show(ui: &mut egui::Ui, mine: Option<&Card>, others: &[Friend], moves: bool, outing: &Outing) -> Option<String> {
    if others.is_empty() {
        return None;
    }
    let me = mine.map(|card| Place { key: None, owner: "You", card, here: true, status: None });
    let friends = others.iter().map(|f| Place { key: Some(&f.key), owner: owner(f), card: &f.card, here: f.here, status: f.status });
    let places: Vec<Place> = me.into_iter().chain(friends).collect();
    let mut send = None;
    kit::section_label(ui, &format!("{} inside", kit::plural(places.len(), "friend")));
    ui.add_space(space::S);
    let per_row = ((ui.available_width() / PLACE) as usize).max(1);
    for (n, row) in places.chunks(per_row).enumerate() {
        if n > 0 {
            ui.add_space(space::M);
        }
        let words = if row.iter().any(|p| p.status.is_some()) { WORDS + STATUS } else { WORDS };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TALL + words), Sense::hover());
        for (i, place) in row.iter().enumerate() {
            let left = rect.left() + i as f32 * PLACE;
            send = one(ui, Rect::from_min_size(pos2(left, rect.top()), vec2(PLACE, rect.height())), place, moves, outing).or(send);
        }
        let y = rect.bottom() - 1.5;
        kit::paint::neon_line(ui.painter(), vec![pos2(rect.left(), y), pos2(rect.right(), y)], 3.0, kit::VIOLET);
    }
    send
}

fn one(ui: &mut egui::Ui, rect: Rect, place: &Place, moves: bool, outing: &Outing) -> Option<String> {
    let dressed = Dressed::from_card(place.card);
    // The aura of somebody who isn't here keeps still.
    let time = super::aura_time(ui, &dressed, moves && place.here);
    let painter = ui.painter();
    let foot = pos2(rect.center().x, rect.top() + TALL);
    let alpha = if place.here { 1.0 } else { 0.45 };
    art::paint_stage(painter, &dressed, super::standing(&dressed, foot, SIZE * dressed.relative_size()), SIZE, Pose { alpha, ..Pose::default() }, time);
    let color = if place.here { kit::WARM_WHITE } else { kit::MUTED };
    painter.text(foot + vec2(0.0, 13.0), Align2::CENTER_CENTER, &place.card.name, text_strong(14.0), color);
    let color = if place.here { kit::MINT } else { kit::MUTED };
    let who: String = place.owner.chars().take(12).collect();
    let galley = painter.layout_job(kit::spaced_job(&who.to_uppercase(), kit::mono(10.0), color, 0.14));
    painter.galley(pos2(foot.x - galley.size().x / 2.0, foot.y + 24.0), galley, color);
    if let Some(doing) = place.status {
        painter.text(foot + vec2(0.0, 46.0), Align2::CENTER_CENTER, doing.label(), kit::text(12.0), kit::MUTED);
    }

    let sense = if place.key.is_some() { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect.shrink(4.0), ui.scope_id().with(("friend", rect.left() as i32, rect.top() as i32)), sense);
    let mut send = None;
    if let Some(key) = place.key {
        egui::Popup::from_toggle_button_response(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_max_width(260.0);
            ui.label(RichText::new(format!("{}'s {}", place.owner, place.card.name)).font(text_strong(15.0)).color(kit::WARM_WHITE));
            ui.add_space(space::XS);
            let (label, can, note) = button(outing.name, outing.hidden, (outing.how)(key));
            if kit::small_button(ui, &label, can) {
                send = Some(key.to_owned());
            }
            if let Some(note) = note {
                ui.label(RichText::new(note).color(kit::MUTED));
            }
        });
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| progress(ui, place, &dressed));
    } else {
        response.on_hover_ui(|ui| progress(ui, place, &dressed));
    }
    send
}

/// How far along a buddy is.
fn progress(ui: &mut egui::Ui, place: &Place, d: &Dressed) {
    ui.set_max_width(260.0);
    let b = d.buddy;
    ui.label(RichText::new(&place.card.name).font(text_strong(15.0)).color(kit::WARM_WHITE));
    ui.label(RichText::new(format!("{} · {}", b.species.label(), b.temper.label().to_lowercase())).color(kit::MUTED));
    for line in facts(place.card, d) {
        ui.label(RichText::new(line).color(kit::TEXT));
    }
    if place.owner != "You" {
        let (words, color) = if place.here { ("Online right now", kit::MINT) } else { ("Not online right now", kit::MUTED) };
        ui.label(RichText::new(words).color(color));
    }
}

/// Days until this stage for a buddy that does nothing but be there.
pub fn days_until(next: Stage, points: u32) -> usize {
    next.from_points().saturating_sub(points).div_ceil(DAY_POINTS) as usize
}

fn facts(card: &Card, d: &Dressed) -> Vec<String> {
    let mut lines = vec![format!("{} · day {}", d.stage.name(d.buddy.species), card.days.max(1))];
    if let Some(next) = d.stage.next() {
        lines.push(format!("{} in {} or sooner", next.name(d.buddy.species), kit::plural(days_until(next, growth(card.days, card.extra)), "day")));
    }
    if !card.feats.is_empty() {
        lines.push(format!("{} of {} achievements", card.feats.len(), Feat::ALL.len()));
    }
    if let Some(hat) = d.hat {
        lines.push(format!("Wearing its {}", hat.label().to_lowercase()));
    }
    if card.best > 0 {
        lines.push(format!("Best Snow Run: {}", metres(card.best)));
    }
    lines
}

/// The Snow Run board: the best few, and the player whatever their place.
/// Each: whose, their buddy, metres.
pub fn board(mine: Dressed, best: u32, others: &[Friend]) -> Vec<(String, Dressed, u32)> {
    let mut rows: Vec<_> = others
        .iter()
        .filter(|f| f.card.best > 0)
        .map(|f| (owner(f).to_owned(), Dressed::from_card(&f.card), f.card.best))
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.2));
    // Ahead of whoever has the same.
    let place = rows.iter().position(|r| r.2 <= best).unwrap_or(rows.len());
    rows.insert(place, ("You".to_owned(), mine, best));
    if place >= BOARD {
        rows.swap(BOARD - 1, place);
    }
    rows.truncate(BOARD);
    rows
}


#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::buddy::Buddy;

    fn friend(owner: &str, best: u32) -> Friend {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of(owner), days: 31, hat: Some("toque".into()), best, extra: 45, feats: vec!["unpacked".into()], grown: None };
        Friend { key: owner.into(), owner: owner.into(), card, here: false, status: None }
    }

    #[test]
    fn the_board_has_the_best_and_always_you() {
        let me = Dressed::plain(Buddy::of("me"));
        let names = |best, others: &[Friend]| board(me, best, others).into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!(names(0, &[]), ["You"]);
        assert_eq!(names(1412, &[friend("Jo", 866), friend("Sam", 1980), friend("", 0)]), ["Sam", "You", "Jo"]);
        let many: Vec<_> = (1..=7).map(|i| friend(&format!("F{i}"), i * 100)).collect();
        assert_eq!(names(50, &many), ["F7", "F6", "F5", "F4", "You"]);
        assert_eq!(names(700, &many), ["You", "F7", "F6", "F5", "F4"]);
    }

    #[test]
    fn the_send_button_says_how_it_went() {
        assert_eq!(button("Biscuit", false, None), ("Send Biscuit over".into(), true, None));
        assert!(!button("Biscuit", true, None).1, "appearing offline keeps it home");
        for how in [Sent::Sending, Sent::Ok, Sent::Already, Sent::No, Sent::Unsupported] {
            assert!(!button("Biscuit", false, Some(how)).1, "{how:?}");
        }
        assert!(button("Biscuit", false, Some(Sent::Failed)).1);
    }

    #[test]
    fn progress_in_plain_words() {
        let f = friend("Sam", 1980);
        let d = Dressed::from_card(&f.card);
        let [young, grown] = [Stage::Fledgling, Stage::Grown].map(|s| s.name(d.buddy.species));
        assert_eq!(facts(&f.card, &d), [&format!("{young} · day 31"), &format!("{grown} in 55 days or sooner"), "1 of 14 achievements", "Wearing its toque", "Best Snow Run: 1 980 m"]);
    }
}
