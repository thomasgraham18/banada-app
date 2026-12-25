//! Friends > Games: which of the game room's games are open to friends, who
//! plays a closed one early, and the testers. Saved at once; the site reads it
//! again, so opening a game needs no release (`banada_admin::open_games`).

use std::collections::BTreeSet;

use banada_admin::{discord::GuildRole, open_games::Choice};
use banada_core::{
    gamenight_result::NightGame,
    open_games::{shelved, Game, HOLDABLE},
    rooms,
};
use banada_ui::{
    panes::{self, Btn, Cell, Cta, Row, Size, Track::*, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;

use crate::app::App;

use super::{Act, Data, FriendsUi, Pop};

/// The pop-up "Let someone in": which game, or `None` for every closed one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LetIn {
    pub tester: bool,
    pub game: Option<NightGame>,
    people: BTreeSet<String>,
    roles: Vec<(String, String)>,
}

impl LetIn {
    pub fn title(&self) -> &'static str {
        if self.tester { "Add a tester" } else { "Let someone in early" }
    }

    /// The choice with them in.
    pub fn apply(&self, choice: &Choice) -> Choice {
        let mut next = choice.clone();
        match self.game {
            // Every closed game is what a tester is.
            None => next.testers.extend(self.people.iter().cloned()),
            Some(game) => {
                if !self.people.is_empty() {
                    next.people.entry(game).or_default().extend(self.people.iter().cloned());
                }
                for (id, name) in &self.roles {
                    next.roles.entry(game).or_default().insert(id.clone(), name.clone());
                }
            }
        }
        next
    }

    fn is_empty(&self) -> bool {
        self.people.is_empty() && (self.game.is_none() || self.roles.is_empty())
    }
}

fn name(game: NightGame) -> &'static str {
    // Hold'em has its own table, not a room of this kind.
    let other = if game == NightGame::Holdem { "Hold\u{2019}em" } else { "Another game" };
    rooms::kind(game).map_or(other, |k| k.name)
}

fn picture(game: NightGame) -> Sticker {
    match game {
        NightGame::Chess => Sticker::Kings,
        NightGame::FourInARow => Sticker::Icefall,
        NightGame::Fleet => Sticker::UnderTheIce,
        NightGame::Cards => Sticker::Whiteout,
        NightGame::Board => Sticker::WalrusCut,
        NightGame::Dice => Sticker::ColdBluff,
        NightGame::Draw => Sticker::SnowDoodle,
        NightGame::Holdem => Sticker::Holdem,
        NightGame::Igloo21 => Sticker::Igloo21Pot,
    }
}

/// The games that can be opened and closed.
fn changeable() -> Vec<NightGame> {
    HOLDABLE.into_iter().filter(|g| !shelved(Game::Table(*g))).collect()
}

fn friend_name(data: &Data, key: &str) -> String {
    data.accounts.accounts.get(key).map_or_else(|| "Someone who is gone".to_owned(), |a| a.name().to_owned())
}

/// What a closed game's tile says.
fn closed_line(choice: &Choice, data: &Data, game: NightGame) -> String {
    let mut who: Vec<String> = choice.people.get(&game).into_iter().flatten().map(|k| friend_name(data, k)).collect();
    who.extend(choice.roles.get(&game).into_iter().flatten().map(|r| r.1.clone()));
    match who.len() {
        0 => "Closed".to_owned(),
        1 | 2 => format!("Closed. {} can play", who.join(" and ")),
        n => format!("Closed. {n} can play"),
    }
}

pub fn draw(app: &App, ui: &mut egui::Ui, state: &mut FriendsUi, data: &Data, acts: &mut Vec<Act>) {
    panes::page(ui, "friends-games", |ui, p| {
        let extras = app.open_games.as_ref().is_ok_and(Choice::has_extras);
        super::bar(app, ui, p, acts, |ui, acts| {
            if extras && panes::btn(ui, p.k, Btn::Quiet, "Back to the same for all").clicked() {
                state.pop = Some(Pop::SameForAll);
            }
            if panes::lk(ui, p.k, "Check again").clicked() {
                acts.push(Act::Refresh);
            }
        });
        let tracks = Tracks::new(&[Fr(1.0), Fix(400.0)]).wide(&[Fr(1.0), Fix(540.0)]).small(&[Fr(1.0), Fix(320.0)]);
        panes::grid(ui, p, "games", &tracks, &[Cell::scroll(), Cell::scroll()], |ui, column| {
            let k = p.k;
            let choice = match &app.open_games {
                Ok(choice) => choice,
                Err(why) => {
                    if column == 0 {
                        panes::say(ui, k, 15.0, panes::ER, &format!("Can\u{2019}t show the games: {why}. Friends keep what they last had."));
                    }
                    return;
                }
            };
            if column == 0 {
                tiles(app, ui, k, choice, data, acts);
            } else {
                early(ui, k, state, choice, data);
            }
        });
    });
}

/// Plinko's tile: no table game, so it has no ticks for one person or role
/// (testers and the owner's PCs play it early).
fn plinko(choice: &Choice) -> panes::Game<'static> {
    let line = if choice.plinko { "Open to everyone" } else { "Closed" };
    panes::Game { picture: Sticker::Plinko, name: "Plinko", line, open: choice.plinko, fixed: false, dim: false }
}

fn tiles(app: &App, ui: &mut egui::Ui, k: K, choice: &Choice, data: &Data, acts: &mut Vec<Act>) {
    let changeable = changeable();
    let always = [NightGame::Igloo21, NightGame::Holdem];
    panes::sec(ui, k, "In the game room", "Click one to open or close it", |ui| {
        let lines: Vec<(NightGame, bool, String)> = changeable
            .iter()
            .map(|g| {
                let open = choice.open.contains(g);
                (*g, open, if open { "Open to everyone".to_owned() } else { closed_line(choice, data, *g) })
            })
            .collect();
        let mut tiles: Vec<panes::Game> = lines
            .iter()
            .map(|(g, open, line)| panes::Game { picture: picture(*g), name: name(*g), line, open: *open, fixed: false, dim: false })
            .collect();
        tiles.push(plinko(choice));
        let fixed = |g: NightGame| panes::Game { picture: picture(g), name: name(g), line: "Always open", open: true, fixed: true, dim: false };
        // Plain Igloo 21 is played alone against the dealer: not a table game.
        tiles.push(panes::Game { picture: Sticker::Igloo21, name: "Igloo 21", line: "Always open", open: true, fixed: true, dim: false });
        tiles.extend(always.into_iter().map(fixed));
        if let Some(i) = panes::games(ui, k, 170.0, &tiles) {
            if let Some(next) = ticked(choice, &changeable, i) {
                acts.push(Act::Games(next));
            }
        }
        if !app.own_pcs {
            panes::say(ui, k, 14.0, panes::AM, "No PC of yours is picked under Who gets in, so closed games are closed to you too.");
        }
    });
    put_away(ui, k);
}

/// The choice with tile `i` opened or closed: the table games, then Plinko.
/// The tiles after it are always open.
fn ticked(choice: &Choice, changeable: &[NightGame], i: usize) -> Option<Choice> {
    let mut next = choice.clone();
    if let Some(game) = changeable.get(i) {
        if !next.open.remove(game) {
            next.open.insert(*game);
        }
    } else if i == changeable.len() {
        next.plinko = !next.plinko;
    } else {
        return None;
    }
    Some(next)
}

fn put_away(ui: &mut egui::Ui, k: K) {
    let away: Vec<(&str, Sticker)> = HOLDABLE
        .into_iter()
        .filter(|g| shelved(Game::Table(*g)))
        .map(|g| (name(g), picture(g)))
        .chain([(Game::SnowRun, "Snow Run", Sticker::SnowRun), (Game::PolarPulse, "Polar Pulse", Sticker::PolarPulse)].into_iter().filter(|g| shelved(g.0)).map(|g| (g.1, g.2)))
        .collect();
    if away.is_empty() {
        return;
    }
    panes::sec(ui, k, "Put away for more work", "Nobody can play these yet", |ui| {
        let tiles: Vec<panes::Game> =
            away.iter().map(|(name, picture)| panes::Game { picture: *picture, name, line: "Put away", open: false, fixed: true, dim: true }).collect();
        panes::games(ui, k, 150.0, &tiles);
    });
}

fn remove(ui: &mut egui::Ui, k: K, words: &str) -> bool {
    panes::button(ui, k, Btn::Quiet, Size::Usual, "Remove", words).clicked()
}

fn early(ui: &mut egui::Ui, k: K, state: &mut FriendsUi, choice: &Choice, data: &Data) {
    let mut next = None;
    // One person or role goes into a table game only.
    if !changeable().is_empty() {
        panes::sec(ui, k, "Let someone in early", "", |ui| {
            for game in changeable().into_iter().filter(|g| !choice.open.contains(g)) {
                for key in choice.people.get(&game).into_iter().flatten() {
                    let who = friend_name(data, key);
                    Row::new(&who).sub(&format!("Can play {}", name(game))).sticker(picture(game)).show_with(ui, k, |ui| {
                        if remove(ui, k, &format!("Remove {who} from {}", name(game))) {
                            let mut c = choice.clone();
                            c.people.entry(game).or_default().remove(key);
                            next = Some(c);
                        }
                    });
                }
                for (id, role) in choice.roles.get(&game).into_iter().flatten() {
                    let words = format!("Role: {role}");
                    Row::new(&words).sub(&format!("Can play {}", name(game))).sticker(picture(game)).show_with(ui, k, |ui| {
                        if remove(ui, k, &format!("Remove the role {role} from {}", name(game))) {
                            let mut c = choice.clone();
                            c.roles.entry(game).or_default().remove(id);
                            next = Some(c);
                        }
                    });
                }
            }
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(panes::CY), "Let someone in\u{2026}").clicked() {
                    let game = changeable().into_iter().find(|g| !choice.open.contains(g));
                    state.pop = Some(Pop::LetIn(LetIn { game, ..LetIn::default() }));
                }
            });
        });
    }
    panes::sec(ui, k, "Testers", "They play every closed game", |ui| {
        Row::new("You").sub("On your own PCs, always").sticker(Sticker::Hut).show(ui, k);
        for key in &choice.testers {
            let who = friend_name(data, key);
            Row::new(&who).sticker(Sticker::Lantern).show_with(ui, k, |ui| {
                if remove(ui, k, &format!("Remove {who} from the testers")) {
                    let mut c = choice.clone();
                    c.testers.remove(key);
                    next = Some(c);
                }
            });
        }
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Add a tester\u{2026}").clicked() {
                state.pop = Some(Pop::LetIn(LetIn { tester: true, ..LetIn::default() }));
            }
        });
    });
    panes::fade(ui, k, "Friends aren\u{2019}t shown closed games at all. Closing one keeps their shells, trophies and saves.");
    if let Some(c) = next {
        // Applied by the page, like a tile.
        state.next_games = Some(c);
    }
}

/// The pop-up's inside. True when it is done with.
pub fn let_in_form(app: &App, ui: &mut egui::Ui, k: K, form: &mut LetIn, acts: &mut Vec<Act>) -> bool {
    let Ok(choice) = &app.open_games else { return true };
    if !form.tester {
        let closed: Vec<NightGame> = changeable().into_iter().filter(|g| !choice.open.contains(g)).collect();
        let mut names: Vec<&str> = closed.iter().map(|g| name(*g)).collect();
        names.push("Every closed game (a tester)");
        let chosen = form.game.and_then(|g| closed.iter().position(|c| *c == g)).unwrap_or(closed.len());
        if let Some(i) = panes::pick(ui, k, "Which game", &names, chosen) {
            form.game = closed.get(i).copied();
        }
    }
    let has = |key: &str| match form.game {
        None => choice.testers.contains(key),
        Some(game) => choice.people.get(&game).is_some_and(|p| p.contains(key)),
    };
    panes::lab(ui, k, "Who");
    let friends: Vec<(String, String)> = app.accounts.friends().into_iter().filter(|f| !has(&f.0)).collect();
    if friends.is_empty() {
        panes::note(ui, k, "Nobody else to add.");
    }
    let mut toggle = None;
    egui::ScrollArea::vertical().id_salt("who").max_height(k.l(200.0)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (key, who) in &friends {
                let look = if form.people.contains(key) { Btn::On } else { Btn::Quiet };
                if panes::btn(ui, k, look, who).clicked() {
                    toggle = Some(key.clone());
                }
            }
        });
    });
    if let Some(key) = toggle {
        if !form.people.remove(&key) {
            form.people.insert(key);
        }
    }
    if form.game.is_some() {
        roles(app, ui, k, choice, form, acts);
    }
    let mut done = false;
    super::pops::last(ui, k, |ui| {
        if panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked() {
            done = true;
        }
        let words = if form.tester { "Add them" } else { "Let them in" };
        if panes::cta(ui, k, Cta::Small, words, !form.is_empty()).clicked() {
            acts.push(Act::Games(form.apply(choice)));
            done = true;
        }
    });
    done
}

fn roles(app: &App, ui: &mut egui::Ui, k: K, choice: &Choice, form: &mut LetIn, acts: &mut Vec<Act>) {
    panes::lab(ui, k, "Or everyone with a role");
    let listed: &[GuildRole] = match app.signin.roles() {
        None => {
            if app.signin.listing() {
                panes::loading(ui, k, "Asking the bot for your roles\u{2026}");
            } else if panes::lk(ui, k, "List your server\u{2019}s roles").clicked() {
                acts.push(Act::Roles);
            }
            return;
        }
        Some(Err(why)) => {
            panes::fade(ui, k, &format!("Can\u{2019}t list your roles: {why}"));
            return;
        }
        Some(Ok(all)) => all,
    };
    let has = |id: &str| form.game.is_some_and(|g| choice.roles.get(&g).is_some_and(|r| r.contains_key(id)));
    let free: Vec<&GuildRole> = listed.iter().filter(|r| !has(&r.id)).collect();
    let mut toggle = None;
    ui.horizontal_wrapped(|ui| {
        for role in free {
            let on = form.roles.iter().any(|r| r.0 == role.id);
            if panes::btn(ui, k, if on { Btn::On } else { Btn::Quiet }, &role.name).clicked() {
                toggle = Some((role.id.clone(), role.name.clone()));
            }
        }
    });
    if let Some(role) = toggle {
        let had = form.roles.len();
        form.roles.retain(|r| r.0 != role.0);
        if form.roles.len() == had {
            form.roles.push(role);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plinko_is_one_more_tick_and_the_others_stay() {
        let before = Choice::default();
        assert!(plinko(&before).open);
        let next = ticked(&before, &[NightGame::Dice], 1).unwrap();
        assert!(!next.plinko && next.open == before.open && !plinko(&next).open);
        assert_eq!(ticked(&next, &[NightGame::Dice], 1).unwrap(), before);
        assert!(!ticked(&next, &[NightGame::Dice], 0).unwrap().plinko, "another tick keeps it closed");
        assert_eq!(ticked(&before, &[], 1), None);
    }

    #[test]
    fn letting_in_adds_only_what_was_picked() {
        let mut form = LetIn { game: Some(NightGame::Fleet), ..LetIn::default() };
        assert!(form.is_empty());
        form.people.insert("1".into());
        form.roles.push(("9".into(), "Regulars".into()));
        let next = form.apply(&Choice::default());
        assert_eq!(next.people[&NightGame::Fleet].iter().collect::<Vec<_>>(), ["1"]);
        assert_eq!(next.roles[&NightGame::Fleet]["9"], "Regulars");
        assert!(next.testers.is_empty());
        // "Every closed game" makes them testers, and roles can't be one.
        form.game = None;
        let next = form.apply(&Choice::default());
        assert!(next.testers.contains("1") && next.roles.is_empty() && next.people.is_empty());
    }
}
