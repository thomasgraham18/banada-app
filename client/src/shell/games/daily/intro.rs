//! Before you play: ten little pairs on the table, the friends round the rim
//! with who has played, and the one button. Drawn on the full table from the
//! owner's drawing, number for number.

use banada_core::{
    buddy::Friend,
    hands::{Answer, HANDS, REWARD_SHELLS, START_CHIPS},
};
use banada_ui::{self as kit, sticker::Sticker};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect};

use super::{
    pieces::{self, Face},
    words::listed,
    Daily,
};
use crate::{
    games::economy,
    shell::games::{
        full_table::{chips, ice, ink, labels, rack, Places},
        tabletop::{self, Type, LEAST_WORDS},
        thousands, Desk,
    },
};

/// Friends who sit at the rim; more are counted in a line.
const SEATS: usize = 4;

/// The friends in the order they sit: who wears the crown, who has played,
/// then the rest.
fn seated<'a>(answer: &Answer, friends: &'a [Friend]) -> Vec<&'a Friend> {
    let mut all: Vec<&Friend> = friends.iter().collect();
    all.sort_by_key(|f| (!answer.crowned.contains(&f.key), !answer.played.contains(&f.key)));
    all
}

/// What the line under the table's facts says of those with no seat.
fn others(answer: &Answer, sorted: &[&Friend]) -> Option<String> {
    let rest = sorted.get(SEATS..).filter(|r| !r.is_empty())?;
    let played: Vec<String> = rest.iter().filter(|f| answer.played.contains(&f.key)).map(|f| crate::shell::buddy::lineup::owner(f).to_owned()).collect();
    let more = kit::plural(rest.len(), "more friend");
    Some(match played.len() {
        0 => format!("and {more}"),
        1..=2 => format!("and {more}: {} {} played", listed(&played), if played.len() == 1 { "has" } else { "have" }),
        n => format!("and {more}: {n} of them have played"),
    })
}

impl Daily {
    pub(super) fn intro(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], answer: &Answer, time: f64) {
        let mut places = Places::new(ui.max_rect());
        places.chips = super::CHIPS.len();
        let scene = &mut self.felt.scene;
        scene.look = desk.card_look();
        scene.begin(time, desk.moves, &super::CHIPS.map(u64::from));
        ice::wall(ui.painter(), &places);
        scene.walrus(ui.painter(), &places);
        ice::table(ui.painter(), &places);
        scene.shoe(ui.painter(), &places);
        match self.hands.problem() {
            Some(problem) => self.trouble_here(ui, &places, problem),
            None => labels::bubble(ui, &places, &mut self.felt.scene, "Same ten for all of you. No excuses."),
        }
        heading(ui, &places);
        self.pairs(ui, &places);
        facts(ui, &places, &economy::worth(desk.igloo.get(), economy::HANDS_MINUTES, REWARD_SHELLS).short());

        let sorted = seated(answer, friends);
        for (i, friend) in sorted.iter().take(SEATS).enumerate() {
            let Some(face) = pieces::face(&friend.key, &self.who, desk.settings.get(), friends) else { continue };
            seat(ui, &places, i, &face, answer.played.contains(&friend.key), answer.crowned.contains(&friend.key));
        }
        if let Some(words) = others(answer, &sorted) {
            let y = places.pick(694.0, 434.0) + places.e;
            let r = labels::line(ui.painter(), &places, places.cx, y, Align2::CENTER_CENTER, 500.0, &words, &labels::sans(&places, places.pick(15.0, 12.5)), ink::MUTED);
            tabletop::named(ui, r, &words);
        }
        let b = places.pick(126.0, 78.0);
        let foot = pos2(places.cx - places.pick(340.0, 208.0), places.spot + places.pick(134.0, 72.0) + 0.05 * b);
        pieces::stand(ui.painter(), &desk.dressed(), places.at(foot), places.len(0.76 * b), false);

        let (w, h) = (places.pick(376.0, 290.0), places.pick(76.0, 58.0));
        let play = Rect::from_min_size(pos2(places.cx - w / 2.0, places.act), vec2(w, h));
        if rack::coral_at(ui, &places, play, "Play today's hands", "against Mr. Walrus", true) {
            self.playing = true;
            ui.ctx().request_repaint();
        }
        if !answer.yesterday.is_empty() {
            let at = pos2(places.cx + places.pick(212.0, 160.0), places.act + places.pick(18.0, 12.0));
            let rect = Rect::from_min_size(at, vec2(places.pick(196.0, 162.0), places.pick(40.0, 34.0)));
            if rack::out_button(ui, &places, rect, "Yesterday's board", "Yesterday's board", true) {
                self.yesterday = true;
                ui.ctx().request_repaint();
            }
        }
        self.felt.scene.finish(ui, &places, &|n| thousands(u32::try_from(n).unwrap_or(u32::MAX)));
    }

    /// The ten hands, face down in a shallow arc, each with its number.
    fn pairs(&mut self, ui: &egui::Ui, places: &Places) {
        let (w, gap) = (places.pick(56.0, 36.0), places.pick(88.0, 56.0));
        for i in 0..HANDS {
            let a = (i as f32 - 4.5) / 4.5;
            let x = places.cx + (i as f32 - 4.5) * gap;
            let y = places.pick(424.0, 254.0) + places.e + places.pick(34.0, 20.0) * (1.0 - a * a);
            for j in 0..2 {
                let k = j as f32;
                let at = pos2(x - w / 2.0 + k * places.pick(9.0, 6.0) - places.pick(4.0, 3.0), y - k * places.pick(5.0, 3.0));
                let rest = Rect::from_min_size(at, vec2(w, w * 1.4));
                self.felt.scene.back(ui.painter(), places, (i, j), rest, (-a * 7.0_f32).to_radians(), 0.38 + i as f64 * 0.06);
            }
            let number = (i + 1).to_string();
            let under = y + w * 1.4 + places.pick(13.0, 8.0) + 6.5;
            let r = labels::line(ui.painter(), places, x, under, Align2::CENTER_CENTER, 40.0, &number, &labels::mono(places, 13.0, 0.08, false), ink::MUTED);
            tabletop::named(ui, r, &format!("Hand {number}"));
        }
    }
}

/// "Hands of the day" in script, and what it is in a sentence.
fn heading(ui: &egui::Ui, places: &Places) {
    let size = places.pick(48.0, 32.0);
    let script = Type { font: kit::script(places.font(size)), spacing: 0.0, floor: LEAST_WORDS, glow: true, caps: false };
    let y = places.pick(292.0, 170.0) + places.e + size / 2.0;
    let r = labels::line(ui.painter(), places, places.cx, y, Align2::CENTER_CENTER, 600.0, "Hands of the day", &script, ink::WARM);
    tabletop::named(ui, r, "Hands of the day");
    let size = places.pick(17.0, 14.0);
    let y = places.pick(352.0, 209.0) + places.e + size * 0.65;
    let words = "Ten hands, the same cards for every friend. Most chips wins.";
    let r = labels::line(ui.painter(), places, places.cx, y, Align2::CENTER_CENTER, 700.0, words, &labels::sans(places, size), ink::TEXT);
    tabletop::named(ui, r, words);
}

/// The chips you start with, the one try, and the shells for finishing.
fn facts(ui: &egui::Ui, places: &Places, reward: &str) {
    let painter = ui.painter();
    let (gap, size, number) = (places.len(places.pick(12.0, 8.0)), places.pick(17.0, 14.0), places.pick(23.0, 18.0));
    let chip_wide = places.len(places.pick(52.0, 38.0));
    let shell = places.len(places.pick(34.0, 25.0));
    let said = [(thousands(START_CHIPS), "play chips", chip_wide), ("1".to_owned(), "try a day", 0.0), (format!("+{reward}"), "when you finish", shell)];
    let middle = places.pick(632.0, 380.0) + places.e + places.pick(46.0, 34.0) / 2.0;
    for (i, (amount, words, picture)) in said.into_iter().enumerate() {
        let bold = painter.layout_no_wrap(amount.clone(), kit::mono_bold(places.font(number)), ink::WARM);
        let plain = painter.layout_no_wrap(words.to_owned(), kit::text_medium(places.font(size)), ink::TEXT);
        let lead = if picture > 0.0 { picture + gap } else { 0.0 };
        let space = places.len(places.pick(6.0, 4.0));
        let all = lead + bold.size().x + space + plain.size().x;
        let centre = places.at(pos2(places.cx + (i as f32 - 1.0) * places.pick(250.0, 178.0), middle));
        let left = centre.x - all / 2.0;
        match i {
            0 => painter.extend(chips::pile(painter, None, pieces::chips_at(left, centre.y, picture), picture, places.small, &[0, 1, 2], "")),
            2 => kit::sticker::paint_in(painter, Rect::from_center_size(pos2(left + picture / 2.0, centre.y), egui::Vec2::splat(picture)), Sticker::Shell, Default::default()),
            _ => {}
        }
        let number_at = pos2(left + lead, centre.y - bold.size().y / 2.0);
        let words_at = pos2(number_at.x + bold.size().x + space, centre.y - plain.size().y / 2.0);
        let rect = Rect::from_min_max(pos2(left, number_at.y), pos2(left + all, number_at.y + bold.size().y));
        painter.galley(number_at, bold, ink::WARM);
        painter.galley(words_at, plain, Color32::PLACEHOLDER);
        tabletop::named(ui, rect, &format!("{amount} {words}"));
    }
}

/// Where a friend's buddy has its feet: round the curve of the table, left to
/// right.
fn rim_seat(places: &Places, i: usize) -> Pos2 {
    let (side, deg) = [(-1.0_f32, 44.0_f32), (-1.0, 13.0), (1.0, 13.0), (1.0, 44.0)][i.min(3)];
    let a = deg.to_radians();
    let k = 1.0 + places.pick(92.0, 58.0) / places.rx;
    pos2(places.cx + side * k * places.rx * a.cos(), places.cy + k * places.ry * a.sin() + places.pick(26.0, 16.0))
}

/// A friend at the rim: their buddy, their name, and whether they have played.
fn seat(ui: &egui::Ui, places: &Places, i: usize, face: &Face, played: bool, crowned: bool) {
    let foot = rim_seat(places, i);
    let d = banada_ui::buddy::Dressed { crown: crowned, ..face.buddy };
    pieces::stand(ui.painter(), &d, places.at(foot), places.len(places.pick(112.0, 74.0)), i < SEATS / 2);
    let size = places.pick(15.0, 12.5);
    let top = foot.y + places.pick(4.0, 2.0);
    let name = Type { font: kit::text_strong(places.font(size)), spacing: 0.0, floor: LEAST_WORDS, glow: false, caps: false };
    let named = labels::line(ui.painter(), places, foot.x, top + size * 0.65, Align2::CENTER_CENTER, 140.0, &face.owner, &name, ink::TEXT);
    let (words, color) = if played { ("played", ink::MINT) } else { ("not yet", ink::MUTED) };
    let under = labels::line(ui.painter(), places, foot.x, top + size * 1.3 + places.pick(9.0, 8.0), Align2::CENTER_CENTER, 140.0, words, &labels::sans(places, places.pick(14.0, 12.0)), color);
    let crowned = if crowned { ", wears the crown" } else { "" };
    tabletop::named(ui, named.union(under), &format!("{}: {words}{crowned}", face.owner));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friend(key: &str) -> Friend {
        let mut all = crate::services::friends::Friends::default();
        all.make_up(1);
        let mut friend = all.others()[0].clone();
        friend.key = key.into();
        friend
    }

    #[test]
    fn the_crown_and_who_played_sit_first_and_the_rest_are_counted() {
        let friends: Vec<Friend> = ["a", "b", "c", "d", "e", "f"].map(friend).into();
        let answer = Answer { played: vec!["e".into(), "f".into(), "d".into()], crowned: vec!["c".into()], ..Answer::default() };
        let sorted = seated(&answer, &friends);
        assert_eq!(sorted.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["c", "d", "e", "f", "a", "b"]);
        let line = others(&answer, &sorted).unwrap();
        assert_eq!(line, "and 2 more friends");
        let answer = Answer { played: ["a", "b", "c", "d", "e", "f"].map(String::from).into(), ..Answer::default() };
        let sorted = seated(&answer, &friends);
        assert!(others(&answer, &sorted).unwrap().starts_with("and 2 more friends: "));
        assert_eq!(others(&answer, &sorted[..4]), None);
    }
}
