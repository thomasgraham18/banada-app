//! The game room's own page: Mr. Walrus's table with every game on it
//! (`stage`), who is waiting at the top right, the picked game's words and
//! buttons under the table, and the boards and Game Night in its corners.

mod backdrop;
mod bet;
mod camera;
pub mod games;
pub mod night;
mod seats;
mod stage;
mod waiting;

use banada_core::{
    buddy::Friend,
    gamenight::NightState,
    gamenight_result::NightGame,
    rooms::{Ask, RoomView},
    talk::Tally,
};
use banada_ui::{
    self as kit,
    buddy::Dressed,
    fit::{Arrangement, Button, Fit, Part, Sheet},
    mono_bold, text,
};
use eframe::egui::{self, vec2, Align, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use serde_json::Value;

use self::games::{Choice, Filter, Known, Tile, Why};
use super::{kind_of, now_ms, screens::screen, GameRoom, ME};
use banada_ui::tip::Tip as _;
use crate::services::cuts::{cut, Cut};
use crate::shell::{
    buddy::{self, lineup, Opened},
    games::{top_bar, Desk, Page, Purse, Who},
    Nav,
};

/// How far the words stand from the page's edges, in units.
const EDGE: f32 = 26.0;
/// The room a scrolled list keeps at its sides for the cards' glow.
const GLOW: f32 = 24.0;
/// How wide the corner with who is waiting is, and the panel behind it.
const WAITING: f32 = 420.0;
const PANEL: f32 = 520.0;

#[derive(Default)]
pub struct Lobby {
    /// What the site last said of the hands of the day, for Igloo 21.
    pub today: Option<String>,
    /// The game picked: its own cloth is on the table.
    pub chosen: Option<Choice>,
    pub(super) filter: Filter,
    pub picking: night::Picking,
    /// The choices made for the picked game, as its screen last had them.
    options: Value,
    /// How large those choices were drawn (points), to lay the page round them.
    options_size: Vec2,
    /// The game on the table, and when it was laid there.
    laid: (Option<Choice>, f64),
    /// The panel with every waiting table and Game Night is out.
    pub(super) panel: bool,
}

/// What a frame of the page shows.
struct Seen {
    tiles: Vec<Tile>,
    tickets: Vec<waiting::Ticket>,
    /// Why to play each game now.
    why: Vec<(Choice, Why)>,
    night: Option<NightState>,
    /// "Jo leads. You are one win behind."
    boards: String,
}

/// What was pressed, to be done once the page is drawn.
#[derive(Default)]
struct Did {
    nav: Option<Nav>,
    shelf: Option<Choice>,
    bet: Option<bet::Pressed>,
    ticket: Option<u64>,
    night: Option<night::Press>,
}

/// Mr. Walrus at his table with Igloo 21 on it and `dressed` beside it, as a
/// picture: the board's top middle at `top`, `width` points wide.
pub(in crate::shell) fn backdrop(ui: &egui::Ui, top: Pos2, width: f32, dressed: Dressed, moves: bool) {
    Fit::page_whole(ui).walls(ui);
    backdrop::draw(ui, top, width, dressed, moves);
}

/// A playtest's room has no side column, so it can be drawn lower than the
/// whole page, and the smallest window needs no scroll bar.
const GUEST_LEAST: f32 = 1250.0;

/// `sheet` as this room uses it.
pub(super) fn sized(ctx: &egui::Context, mut sheet: Sheet) -> Sheet {
    if matches!(sheet.arrangement, Arrangement::Full) && crate::shell::playtest::guest(ctx) {
        sheet.size.y = sheet.size.y.min(sheet.shown.max(GUEST_LEAST));
    }
    sheet
}

/// The page under the bar, on a sheet of `sheet`'s size.
pub(super) fn show(room: &mut GameRoom, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend]) -> Option<Nav> {
    let sheet = sized(ui.ctx(), Fit::page_whole(ui));
    let seen = look(room, ui.ctx(), desk, friends);
    let now = ui.input(|i| i.time);
    if room.lobby.laid.0 != room.lobby.chosen {
        room.lobby.laid = (room.lobby.chosen, now);
        (room.lobby.options, room.lobby.options_size) = (Value::Null, Vec2::ZERO);
    }
    let mut did = Did::default();
    page(room, ui, sheet, desk, friends, &seen, &mut did);
    act(room, ui.ctx(), desk, friends, did)
}

/// Gather what the page shows.
fn look(room: &mut GameRoom, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) -> Seen {
    let held = &room.closed.held;
    let rooms: Vec<RoomView> = room
        .solo
        .iter()
        .filter(|r| !held.contains(&r.kind().game))
        .map(|r| r.shown(ME, now_ms()))
        .chain(room.service.as_ref().and_then(|s| s.answer()).into_iter().flat_map(|a| a.rooms.clone()))
        .collect();
    let guest = crate::shell::playtest::guest(ctx);
    let mut tiles = games::shown(held, room.closed.plinko, room.lobby.filter);
    if guest {
        tiles.retain(|t| matches!(t.choice, Choice::Page(page) if crate::shell::playtest::may(page)));
    }
    let waits: Vec<(NightGame, String)> = rooms
        .iter()
        .filter(|r| !r.started && r.your.is_none())
        .filter_map(|r| Some((r.game, lineup::owner(friends.iter().find(|f| Some(&f.key) == r.host.as_ref())?).to_owned())))
        .collect();
    let night = room.service.as_ref().and_then(|s| s.answer()).map(|a| a.night.clone());
    #[cfg(feature = "ui-testing")]
    let night = room.pretend.clone().or(night);
    let tickets = waiting::tickets(room, &rooms, desk, friends);
    // (A guest has no boards, and the site is not asked about them.)
    let boards = if guest { String::new() } else { boards(room, ctx, desk, friends) };
    let why = why(&tiles, &rooms, &waits, &tickets, room.lobby.today.as_deref(), friends);
    Seen { tiles, tickets, why, night, boards }
}

/// Each tile's row lines, from the tables, the lineup and the site.
fn why(tiles: &[Tile], rooms: &[RoomView], waits: &[(NightGame, String)], tickets: &[waiting::Ticket], today: Option<&str>, friends: &[Friend]) -> Vec<(Choice, Why)> {
    let at = |there: fn(&Friend) -> bool| friends.iter().filter(|f| there(f)).map(|f| lineup::owner(f).to_owned()).collect::<Vec<_>>();
    let (at_igloo, at_holdem) = (at(|f| f.at_table), at(|f| f.at_holdem));
    let pot = NightGame::Igloo21;
    let yours = tickets.iter().find(|t| t.room.game == pot && t.room.your.is_some()).map(|t| (t.title.as_str(), t.room.your.is_some_and(|s| t.room.turn.contains(&s))));
    // The same table the ticket is for, so that the two never differ.
    let open = waits.iter().find(|w| w.0 == pot).map(|w| {
        let seat = tickets.iter().find(|t| t.room.game == pot && !t.room.started && t.room.your.is_none()).and_then(|t| t.notes.first());
        (w.1.as_str(), seat.map(String::as_str))
    });
    let known = Known { at_igloo: &at_igloo, at_holdem: &at_holdem, today, yours, waiting: open.filter(|_| rooms.iter().any(|r| r.game == pot)) };
    tiles.iter().map(|t| (t.choice, games::why(t.choice, &known))).collect()
}

/// The buddy of the lineup key `key`; the player's own for theirs.
fn dressed(key: &str, desk: &Desk, friends: &[Friend]) -> Option<(Option<String>, Dressed)> {
    if key == buddy::key(desk.settings.get()) {
        return Some((None, desk.dressed()));
    }
    let friend = friends.iter().find(|f| f.key == key)?;
    Some((Some(lineup::owner(friend).to_owned()), Dressed::from_card(&friend.card)))
}

/// Where the player stands on this month's boards, of all games.
fn boards(room: &mut GameRoom, ctx: &egui::Context, desk: &Desk, friends: &[Friend]) -> String {
    let answer = room.side.month(ctx, desk, friends);
    let month: Option<Option<Vec<Tally>>> = answer.map(|a| a.map(|a| a.all.as_ref().map_or_else(Vec::new, |all| all.month.clone())));
    match month {
        None => "Asking the Walrus...".to_owned(),
        Some(None) => "The server didn't answer.".to_owned(),
        Some(Some(rows)) => {
            let named: Vec<(Option<String>, u32)> = rows.iter().filter_map(|t| dressed(&t.key, desk, friends).map(|(name, _)| (name, t.wins))).collect();
            board_line(&named.iter().map(|r| (r.0.as_deref(), r.1)).collect::<Vec<_>>())
        }
    }
}

/// "Jo leads. You are one win behind." `rows`: the month's, most first, the
/// player's without a name.
fn board_line(rows: &[(Option<&str>, u32)]) -> String {
    let Some(&(leader, most)) = rows.first() else { return "Nobody has won this month. The first place is up for grabs.".to_owned() };
    let mine = rows.iter().find(|r| r.0.is_none()).map(|r| r.1);
    let wins = |n: u32| if n == 1 { "one win".to_owned() } else { format!("{n} wins") };
    match (leader, mine) {
        (None, _) => match rows.get(1) {
            Some(&(_, next)) if next < most => format!("You lead, {} ahead.", wins(most - next)),
            Some(_) => "You share the lead.".to_owned(),
            None => "You lead this month.".to_owned(),
        },
        (Some(name), Some(n)) if n < most => format!("{name} leads. You are {} behind.", wins(most - n)),
        (Some(name), Some(_)) => format!("You and {name} share the lead."),
        (Some(name), None) => format!("{name} leads. You haven't won this month."),
    }
}

/// Do what was pressed.
fn act(room: &mut GameRoom, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend], did: Did) -> Option<Nav> {
    if did.shelf.is_some() {
        room.lobby.chosen = did.shelf;
        ctx.request_repaint();
    }
    if let (Some(pressed), Some(kind)) = (did.bet, room.lobby.laid.0.and_then(Choice::table).and_then(kind_of)) {
        let options = room.lobby.options.clone();
        match pressed {
            bet::Pressed::Stake(stake) => room.pick_stake(kind, stake),
            bet::Pressed::Open => {
                let stake = room.buy_ins(desk.igloo.get(), kind).1;
                room.open_table(desk.igloo, kind, stake, options);
            }
            bet::Pressed::Buddies => room.open_solo(kind.game, options, desk, friends),
        }
        ctx.request_repaint();
    }
    if let Some(id) = did.ticket {
        if let Some(at) = room.room(id) {
            if at.your.is_none() && !at.started {
                room.sit(desk.igloo, &at);
            }
            room.at = Some((id, None));
            ctx.request_repaint();
        }
    }
    match did.night {
        Some(night::Press::Ask(ask)) => room.send(Ask::Night { ask }),
        Some(night::Press::Play(game)) => room.play_night(game),
        None => {}
    }
    did.nav
}

fn bar(ui: &mut egui::Ui, fit: Fit, width: f32, desk: &Desk) -> Option<Nav> {
    let who = Who::of(desk.settings.get());
    top_bar(ui, fit, width, Page::GameNight, &who, Some(&Purse { save: desk.igloo.get(), change: None }))
}

/// The tickets from `start` in `seen`, or that nobody waits. More than two
/// scroll. Returns where they end, with the room under the last one.
#[allow(clippy::too_many_arguments)]
fn tickets(ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, compact: bool, tickets: &[waiting::Ticket], start: usize, did: &mut Did) -> f32 {
    let list = &tickets[start.min(tickets.len())..];
    if tickets.is_empty() {
        return y + waiting::nobody(ui, fit, y, width) + 16.0;
    }
    let mut draw = |ui: &mut egui::Ui, fit: Fit, mut y: f32| {
        for (i, ticket) in list.iter().enumerate() {
            let (tall, pressed) = waiting::draw(ui, fit, y, width, compact, start + i == 0, ticket);
            if pressed {
                did.ticket = Some(ticket.room.id);
            }
            y += tall + 16.0;
        }
        y
    };
    if list.len() <= 2 || compact {
        return draw(ui, fit, y);
    }
    let two = 2.0 * 160.0 + 16.0;
    let frame = Rect::from_min_size(fit.pos(-GLOW, y - GLOW / 2.0), fit.vec(width + 2.0 * GLOW, two + GLOW));
    let mut inner = ui.new_child(UiBuilder::new().max_rect(frame));
    egui::ScrollArea::vertical().id_salt("room-tickets").auto_shrink([false, false]).show(&mut inner, |ui| {
        let at = Fit::new(ui.cursor().min + fit.vec(GLOW, GLOW / 2.0), fit.k);
        let end = draw(ui, at, 0.0);
        ui.allocate_rect(at.rect(0.0, 0.0, width, end), Sense::hover());
    });
    y + two + GLOW / 2.0 + 16.0
}

/// Game Night, once the site has been heard. Returns where the next part goes.
#[allow(clippy::too_many_arguments)]
fn night_part(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, y: f32, width: f32, desk: &Desk, friends: &[Friend], seen: &Seen, did: &mut Did) -> f32 {
    let Some(state) = &seen.night else { return y };
    // The night is everyone's, so nothing closed to friends is voted on.
    let hidden = room.closed.held.union(&room.closed.early).copied().collect();
    let (press, end) = night::show(ui, &night::Column { fit, y, width }, state, &mut room.lobby.picking, &hidden, desk, friends);
    did.night = press.or(did.night.take());
    // Countdowns move.
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(20));
    end + 50.0
}

/// The page's scale at which the choices have their usual size.
const OPTIONS_AT: f32 = 0.68;

/// The picked game's choices, centred on `x` with their top at `y`.
fn options(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, width: f32, game: NightGame) {
    let Some((_, fresh)) = screen(game) else { return };
    // The same screen each frame, so that its choices stay.
    let screen = room.screens.entry(game as u64).or_insert(fresh);
    let size = room.lobby.options_size;
    let at = fit.pos(x, y) - vec2(size.x / 2.0, 0.0);
    let most = vec2(fit.len(width), ui.ctx().content_rect().height());
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, most)));
    // The size of the page's own words, as far as they can be read.
    kit::fit::flow(&mut child, (fit.k / OPTIONS_AT).max(0.8));
    child.spacing_mut().item_spacing.y = 4.0;
    room.lobby.options = screen.options(&mut child);
    let drawn = child.min_rect().size();
    let drawn = if drawn.y < 1.0 { Vec2::ZERO } else { drawn };
    if (drawn - size).length() > 0.5 {
        room.lobby.options_size = drawn;
        ui.ctx().request_repaint();
    }
}

/// The most the bet and its buttons spread out, in units.
const MOST_BET: f32 = 960.0;
/// The lit button's share of that.
const OPEN: f32 = 0.56;

/// The page: the room fills it, and the words and buttons stand in front.
fn page(room: &mut GameRoom, ui: &mut egui::Ui, sheet: Sheet, desk: &mut Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    let fit = sheet.fit;
    let (w, h) = (sheet.size.x, sheet.shown);
    let under_bar = fit.pos(0.0, crate::shell::games::bar_height(w)).y;
    let guest = crate::shell::playtest::guest(ui.ctx());
    let fair = !guest && Who::of(desk.settings.get()).opened.has(Page::Fair);
    let window = ui.max_rect().intersect(ui.ctx().content_rect());
    let over = Rect::from_min_max(egui::pos2(window.left(), under_bar), egui::pos2(window.right(), fit.pos(0.0, h).y.min(window.bottom())));
    let area = Rect::from_min_max(egui::pos2(fit.pos(0.0, 0.0).x, under_bar), egui::pos2(fit.pos(w, 0.0).x, over.bottom()));

    if room.lobby.chosen.is_none() {
        room.lobby.chosen = seen.tiles.iter().find(|t| opened(desk, t.choice)).map(|t| t.choice);
    }
    let chosen = seen.tiles.iter().position(|t| Some(t.choice) == room.lobby.chosen);
    let tile = chosen.map(|i| seen.tiles[i]);
    let kind = tile.and_then(|t| t.choice.table()).and_then(kind_of);
    let offer = kind.map(|kind| bet::offer(room, desk.igloo.get(), kind, &room.lobby.options));

    // How much of the foot the words and buttons take, in units.
    let low = h < 1100.0;
    let play_tall = if low { 70.0 } else { 112.0 };
    let width = (w - 2.0 * EDGE).min(MOST_BET);
    let notes = offer.as_ref().map(|o| bet::notes(ui, fit, width, o, true));
    // The words on who is paid what wait under the pointer: on the page stand
    // only those that say why no table can be opened.
    let tip = offer.as_ref().filter(|o| o.can_open && !o.notes.is_empty()).map(|o| o.notes.join(" "));
    // With the room the chips' glow takes over their top.
    let notes_tall = notes.as_ref().filter(|n| tip.is_none() && n.1 > 0.0).map_or(0.0, |n| n.1 + 14.0);
    let zoom = if low { 0.6 } else { 1.0 };
    let chips_tall = if offer.as_ref().is_some_and(|o| !o.chips.is_empty()) { 104.0 * zoom + 10.0 } else { 0.0 };
    let options_tall = if kind.is_some() { room.lobby.options_size.y / fit.k } else { 0.0 };
    let why = tile.and_then(|t| seen.why.iter().find(|w| w.0 == t.choice)).map(|w| w.1.clone()).unwrap_or_default();
    let said = why.now.is_some() || why.more.is_some();
    let name_size = 62.0;
    // A low window keeps the name for the lit one under the table, and gives
    // its height to the table.
    let name_tall = if low { 0.0 } else { name_size * 1.15 };
    let room_for_words = w - 2.0 * (EDGE + if guest { 0.0 } else { 24.0 + if fair { fair_wide(w) } else { corner(w) } });
    // Where the sentence takes two lines, they come out about even rather than
    // leave one word alone.
    // "Mr. Walrus" is never broken over two lines.
    let about = tile.map(|t| t.choice.about().replace("Mr. ", "Mr.\u{a0}"));
    let about_width = about.as_deref().map_or(room_for_words, |about| {
        let taken = |width: f32| fit.second_line(ui.painter(), text, 21.0, width, about);
        let full = taken(room_for_words);
        if full <= 0.0 {
            return room_for_words;
        }
        // The narrowest that takes no more lines.
        (10..20).map(|i| room_for_words * i as f32 / 20.0).find(|&width| taken(width) <= full).unwrap_or(room_for_words)
    });
    let about_more = about.as_deref().map_or(0.0, |about| fit.second_line(ui.painter(), text, 21.0, about_width, about));
    let head_tall = name_tall + 30.0 + about_more + if said { 28.0 } else { 0.0 };
    let options_room = if options_tall > 0.0 { options_tall + 10.0 } else { 0.0 };
    let controls = options_room + notes_tall + chips_tall + play_tall;
    let foot_top = h - EDGE - controls - head_tall - 8.0;
    // The names of the games stand between the table and these.
    let few = seen.tiles.len() <= stage::FEW;
    let (titles, spread, rows_tall) = lay_names(ui, fit, w, room, desk, seen);
    let tallest = titles.iter().map(|n| n.size.y).fold(0.0, f32::max);
    let names_tall = if few { tallest + fit.len(22.0) } else { rows_tall + fit.len(8.0) };

    let camera = stage::camera(area, fit.len(h - foot_top) + names_tall);
    let games: Vec<stage::Game> = seen.tiles.iter().map(|t| stage::Game { choice: t.choice, color: t.color, open: opened(desk, t.choice) }).collect();
    let since = ui.input(|i| i.time) - room.lobby.laid.1;
    if stage::falling(since, desk.moves) {
        kit::smooth::next(ui.ctx());
    }
    let scene = stage::Stage { games: &games, chosen: chosen.unwrap_or(0), dressed: desk.dressed(), cards: desk.card_look(), since, moves: desk.moves, small: low };
    // The title and its tabs, where no lamp may hang.
    let clear = Rect::from_min_max(egui::pos2(over.left(), over.top()), fit.pos(EDGE + 300.0, 205.0));
    let hits = stage::draw(ui, &camera, over, clear, &scene);

    did.nav = bar(ui, fit, w, desk);
    title(room, ui, fit);
    if !guest {
        waiting_corner(room, ui, fit, w, seen, did);
    }
    let places: Vec<Pos2> = spread
        .iter()
        .enumerate()
        .map(|(i, &by)| {
            if few {
                // Their tops on one line under the table, never on it.
                let x = stage::name_place(&camera, i, seen.tiles.len()).x;
                egui::pos2(x, stage::table_foot(&camera) + fit.len(10.0) + titles[i].size.y / 2.0)
            } else {
                egui::pos2(fit.pos(w / 2.0, 0.0).x, fit.pos(0.0, foot_top).y - rows_tall) + by
            }
        })
        .collect();
    names(room, ui, fit, &places, titles, &hits, desk, seen, did);

    let middle = w / 2.0;
    let mut y = foot_top;
    match tile {
        Some(tile) => {
            // The name in neon, then what it is and why to play it now.
            let ink = (Color32::WHITE.lerp_to_gamma(tile.color, 0.25), tile.color);
            if !low {
                fit.title_in(ui.painter(), middle, y + name_size * 0.55, Align::Center, name_size, w - 2.0 * EDGE, ink, tile.name);
                y += name_tall;
            }
            y += 30.0 + fit.two_lines(ui.painter(), middle, y + 14.0, Align::Center, text, 21.0, kit::pal::text(), about_width, about.as_deref().unwrap_or_default());
            if said {
                let line = [why.now.clone(), why.more.clone()].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
                let color = if why.hot { kit::pal::mint() } else { kit::pal::muted() };
                fit.words(ui.painter(), middle, y + 12.0, Align::Center, text, 18.0, 0.0, color, room_for_words, &line);
                y += 28.0;
            }
        }
        None => {
            fit.words(ui.painter(), middle, y + 40.0, Align::Center, text, 21.0, 0.0, kit::pal::text(), w - 2.0 * EDGE, "Pick a game and he puts it on the table.");
        }
    }
    y += 8.0;

    match tile.map(|t| t.choice) {
        Some(choice @ Choice::Page(page)) => {
            let wide = width.min(if low { 330.0 } else { 390.0 });
            let key = fit.rect(middle - wide / 2.0, h - EDGE - play_tall, wide, play_tall - 7.0);
            edge(ui, fit, key);
            if bet::play(ui, fit, key, 25.0, choice) {
                did.nav = Some(Nav::Go(page));
            }
        }
        Some(Choice::Table(game)) => {
            // The table game's own choices, its bet and its two buttons.
            options(room, ui, fit, middle, y, width, game);
            y += options_room;
            if let (Some(offer), Some((galleys, _))) = (offer, notes) {
                if tip.is_none() {
                    bet::paint_notes(ui, fit, middle, y, galleys);
                    y += notes_tall;
                }
                let mut pressed = None;
                if !offer.chips.is_empty() {
                    let wide = bet::chips_width(&offer, zoom);
                    pressed = bet::chips(ui, fit, middle - wide / 2.0, y, zoom, &offer);
                }
                // Clear of the buttons in the two corners.
                let side = if fair { fair_wide(w) } else { corner(w) };
                let span = width.min(720.0).min(w - 2.0 * (EDGE + side + 16.0));
                let (left, top) = (middle - span / 2.0, h - EDGE - play_tall);
                let open = fit.rect(left, top, span * OPEN, play_tall - 7.0);
                if offer.can_open {
                    // Alone it stands in the middle (`bet::buttons`).
                    let alone = offer.kind.pot == banada_core::pot::Pot::Only || offer.kind.fill == 0;
                    let both = open.union(fit.rect(left, top, span, play_tall - 7.0));
                    edge(ui, fit, if alone { Rect::from_center_size(both.center(), open.size()) } else { open });
                }
                let buddies = fit.rect(left + span * OPEN + 20.0, top, span - span * OPEN - 20.0, play_tall);
                did.bet = bet::buttons(ui, fit, open, buddies, &bet::Look { open: if low { 20.0 } else { 25.0 }, buddies: if low { 16.0 } else { 19.0 }, tip }, &offer).or(pressed);
            }
        }
        None => {}
    }

    corners(room, ui, fit, w, h, seen);
        if fair && !room.lobby.panel && fair_games(ui, fit, w, h) {
        did.nav = Some(Nav::Go(Page::Fair));
    }
    if !guest {
        more(room, ui, fit, w, h, if fair { FAIR_TALL + 28.0 } else { 0.0 }, seen);
    }
    panel(room, ui, fit, w, h, desk, friends, seen, did);
    ui.allocate_rect(fit.rect(0.0, 0.0, w, h), Sense::hover());
}

/// The edge a lit key stands on, as drawn.
fn edge(ui: &egui::Ui, fit: Fit, key: Rect) {
    let under = kit::pal::coral().lerp_to_gamma(kit::look().ground, 0.35);
    ui.painter().rect_filled(key.translate(vec2(0.0, fit.len(7.0))), fit.len(20.0), under);
}

/// Is this game opened to the player yet?
fn opened(desk: &Desk, choice: Choice) -> bool {
    !matches!(choice, Choice::Page(page) if !Who::of(desk.settings.get()).opened.has(page))
}

/// "Pick a game", and what to show of them.
fn title(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit) {
    let top = 112.0;
    let words = fit.title(ui.painter(), EDGE, top, Align::Min, 56.0, 420.0, "Pick a game");
    crate::shell::playtest::titled(ui.ctx(), words);
    // Nothing to sort by while no game is ridden alone, nor for a playtest's
    // guest.
    if !crate::shell::playtest::guest(ui.ctx()) && !games::shown(&Default::default(), room.closed.plinko, Filter::Solo).is_empty() {
        let chosen = Filter::ALL.iter().position(|f| f.0 == room.lobby.filter).unwrap_or(0);
        // Dark under them: a lamp may hang behind.
        ui.painter().rect_filled(fit.rect(EDGE, top + 46.0, 280.0, 44.0), fit.len(12.0), kit::look().ground);
        if let Some(i) = fit.segmented(ui, fit.rect(EDGE, top + 46.0, 280.0, 44.0), &Filter::ALL.map(|f| f.1), &kit::fit::tab_colors(), chosen) {
            room.lobby.filter = Filter::ALL[i].0;
            if !games::shown(&Default::default(), room.closed.plinko, room.lobby.filter).iter().any(|t| Some(t.choice) == room.lobby.chosen) {
                room.lobby.chosen = None;
            }
            ui.ctx().request_repaint();
        }
    }
}

/// A game's name, ready to be put under the table.
struct Name {
    galley: std::sync::Arc<egui::Galley>,
    size: Vec2,
}

/// The names, and where each goes below the first one's line (points from the
/// middle of the page): side by side, in as many rows as they take.
fn lay_names(ui: &egui::Ui, fit: Fit, w: f32, room: &GameRoom, desk: &Desk, seen: &Seen) -> (Vec<Name>, Vec<Vec2>, f32) {
    let few = seen.tiles.len() <= stage::FEW;
    let names: Vec<Name> = seen
        .tiles
        .iter()
        .map(|one| {
            let on = room.lobby.chosen == Some(one.choice);
            let color = if on { kit::look().ground } else { one.color.gamma_multiply(if opened(desk, one.choice) { 1.0 } else { 0.4 }) };
            let mut job = kit::spaced_job(&one.name.to_uppercase(), fit.font(mono_bold, 18.0), color, 0.08);
            // Long names take two lines where the games stand close.
            job.wrap.max_width = fit.len(if few { 190.0 } else { 260.0 });
            job.wrap.max_rows = 2;
            job.halign = Align::Center;
            let galley = ui.painter().layout_job(job);
            let size = galley.size() + fit.vec(26.0, 14.0);
            Name { galley, size }
        })
        .collect();
    let gap = fit.len(14.0);
    let widest = fit.len((w - 2.0 * (EDGE + 170.0)).max(400.0));
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut across = 0.0;
    for (i, name) in names.iter().enumerate() {
        if across + name.size.x > widest && across > 0.0 {
            rows.push(Vec::new());
            across = 0.0;
        }
        rows.last_mut().into_iter().for_each(|r| r.push(i));
        across += name.size.x + gap;
    }
    let mut at = vec![Vec2::ZERO; names.len()];
    let mut down = 0.0;
    for row in &rows {
        let tall = row.iter().map(|&i| names[i].size.y).fold(0.0, f32::max);
        let wide: f32 = row.iter().map(|&i| names[i].size.x + gap).sum::<f32>() - gap;
        let mut x = -wide / 2.0;
        for &i in row {
            at[i] = vec2(x + names[i].size.x / 2.0, down + tall / 2.0);
            x += names[i].size.x + gap;
        }
        down += tall + gap * 0.6;
    }
    (names, at, down)
}

/// Each game's name under the table, and its block on it, to pick it by.
#[allow(clippy::too_many_arguments)]
fn names(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, places: &[Pos2], names: Vec<Name>, hits: &[Rect], desk: &Desk, seen: &Seen, did: &mut Did) {
    let who = Who::of(desk.settings.get());
    let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
    for (i, (one, name)) in seen.tiles.iter().zip(names).enumerate() {
        let open = opened(desk, one.choice);
        let on = room.lobby.chosen == Some(one.choice);
        let rect = Rect::from_center_size(places[i], name.size);
        let sense = if open { Sense::click() } else { Sense::hover() };
        let response = ui.interact(rect, ui.scope_id().with(("room-game", one.name)), sense);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, open, on, one.name));
        let painter = ui.painter();
        let radius = fit.len(9.0);
        if on {
            kit::fit::soft(painter, rect, radius, one.color.gamma_multiply(0.6 * kit::look().glow), fit.len(16.0), false);
            painter.rect_filled(rect, radius, one.color);
        } else {
            painter.rect_filled(rect, radius, kit::look().ground.gamma_multiply(0.9));
            let line = one.color.gamma_multiply(if response.hovered() { 1.0 } else { 0.45 });
            painter.rect_stroke(rect, radius, Stroke::new(fit.len(1.5).max(1.0), line), StrokeKind::Inside);
        }
        let words = egui::pos2(rect.center().x, rect.center().y - name.galley.size().y / 2.0);
        painter.galley(words, name.galley, one.color);
        // Its block on the table picks it too, where the blocks stand apart.
        let block = hits.get(i).filter(|_| seen.tiles.len() <= stage::FEW).map(|&r| {
            let above = r.with_max_y(r.max.y.min(rect.top() - fit.len(6.0)));
            ui.interact(above, ui.scope_id().with(("room-block", one.name)), sense)
        });
        if !open {
            if let Choice::Page(page) = one.choice {
                response.tip(Opened::when(page, &who.name));
            }
            continue;
        }
        // Pointing at a name turns the table and the room to that game.
        let pointed = response.hovered() && moved;
        let pressed = response.on_hover_cursor(CursorIcon::PointingHand).clicked() || block.is_some_and(|b| b.on_hover_cursor(CursorIcon::PointingHand).clicked());
        if (pointed || pressed) && !on {
            did.shelf = Some(one.choice);
        }
    }
}

/// Top right: who is waiting. More of them, and Game Night, are in the panel.
fn waiting_corner(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, w: f32, seen: &Seen, did: &mut Did) {
    if room.lobby.panel {
        return;
    }
    let width = WAITING.min(w * 0.3);
    let at = Fit::new(fit.pos(w - EDGE - width, 0.0), fit.k);
    let top = 92.0;
    match seen.tickets.first() {
        Some(first) => {
            if waiting::corner(ui, at, top, width, seen.tickets.len() - 1, first) {
                did.ticket = Some(first.room.id);
            }
        }
        None => {
            let painter = ui.painter();
            at.words(painter, width, top + 14.0, Align::Max, mono_bold, 17.0, 0.14, kit::pal::mint(), width, "NOBODY IS WAITING");
            at.words(painter, width, top + 40.0, Align::Max, text, 17.0, 0.0, kit::pal::muted(), width, "Open a table and friends get told.");
        }
    }
}

/// How wide the buttons in the foot's corners are.
fn corner(w: f32) -> f32 {
    180.0_f32.min(w * 0.16)
}

/// How tall the Fair games key stands with its edge, and how wide it is at
/// most, in units: the approved drawing's 168 by 48 on a window of 1280 by 800.
const FAIR_TALL: f32 = 97.0;
const FAIR_WIDE: f32 = 309.0;

/// How wide it is on a page `w` wide.
fn fair_wide(w: f32) -> f32 {
    FAIR_WIDE.min(w * 0.23)
}

/// The bottom left corner: the way to the Fair games page, a mint key with its
/// scales, filled when pointed at. True when pressed.
fn fair_games(ui: &mut egui::Ui, fit: Fit, w: f32, h: f32) -> bool {
    let rect = fit.rect(EDGE, h - EDGE - FAIR_TALL, fair_wide(w), FAIR_TALL - 9.0);
    let response = ui.interact(rect.expand2(vec2(0.0, fit.len(5.0))), ui.scope_id().with("fair-games-key"), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Fair games"));
    let (over, down) = (response.hovered(), response.is_pointer_button_down_on());
    let (mint, ground, radius) = (kit::pal::mint(), kit::look().ground, fit.len(22.0));
    let face = if down { rect.translate(vec2(0.0, fit.len(5.0))) } else { rect };
    let painter = ui.painter();
    // One soft glow, stronger and wider when pointed at.
    let (blur, strength) = if over { (41.0, 1.0) } else { (26.0, 0.4) };
    kit::fit::soft(painter, face, radius, mint.gamma_multiply(strength * kit::look().glow), fit.len(blur), false);
    let edge = if over { mint.lerp_to_gamma(ground, 0.4) } else { mint };
    painter.rect_filled(rect.translate(vec2(0.0, fit.len(9.0))), radius, edge);
    painter.rect_filled(face, radius, if over { mint } else { ground });
    painter.rect_stroke(face, radius, egui::Stroke::new(fit.len(3.7).max(1.0), mint), egui::StrokeKind::Inside);
    let ink = if over { kit::pal::on_fill() } else { mint };
    // The scales, drawn in a box of 96 by 82, in three colours until filled.
    let k = fit.len(55.0) / 96.0;
    let words = painter.layout_job(kit::spaced_job("FAIR GAMES", mono_bold(fit.len(26.0).max(9.0)), ink, 0.1));
    let gap = fit.len(18.0);
    // Never past the key: the scales give way first.
    let scales = (96.0 * k + gap + words.size().x + fit.len(36.0) <= rect.width()).then_some(96.0 * k + gap).unwrap_or(0.0);
    let left = face.center().x - (scales + words.size().x) / 2.0;
    painter.galley(egui::pos2(left + scales, face.center().y - words.size().y / 2.0), words, ink);
    if scales > 0.0 {
        let at = |x: f32, y: f32| egui::pos2(left + x * k, face.center().y + (y - 41.0) * k);
        let pen = |color: Color32| Stroke::new((7.0 * k).max(1.0), if over { ink } else { color });
        for [a, b] in [[at(48.0, 10.0), at(48.0, 72.0)], [at(28.0, 76.0), at(68.0, 76.0)]] {
            painter.line_segment([a, b], pen(Color32::from_rgb(0xb9, 0xc4, 0xff)));
        }
        painter.line_segment([at(16.0, 22.0), at(80.0, 22.0)], pen(mint));
        for x in [16.0, 80.0] {
            painter.add(egui::Shape::closed_line(vec![at(x, 22.0), at(x - 12.0, 50.0), at(x + 12.0, 50.0)], pen(Color32::from_rgb(0x7f, 0xf0, 0xff))));
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Above it: the other waiting tables and Game Night, when there are any.
/// `under`: the room the Fair games key takes.
fn more(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, w: f32, h: f32, under: f32, seen: &Seen) {
    if room.lobby.panel {
        return;
    }
    let word = match (&seen.night, seen.tickets.len() > 1) {
        (Some(_), _) => Some("Game Night"),
        (None, true) => Some("All tables"),
        (None, false) => None,
    };
    let Some(word) = word else { return };
    let parts = [Part::Words(word)];
    let button = Button { size: 16.0, ..Button::outline("More tables and Game Night", &parts, kit::accent()) };
    let wide = corner(w);
    if fit.button(ui, fit.rect(EDGE, h - EDGE - 56.0 - under, wide, 56.0), &button).clicked() {
        room.lobby.panel = true;
        ui.ctx().request_repaint();
    }
}

/// Bottom right: the boards, and the rulings once there are any to read.
fn corners(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, w: f32, h: f32, seen: &Seen) {
    let wide = corner(w);
    let x = w - EDGE - wide;
    let parts = [Part::Words("Boards")];
    let button = Button { size: 16.0, ..Button::outline("Boards", &parts, kit::pal::amber()) };
    let response = fit.button(ui, fit.rect(x, h - EDGE - 56.0, wide, 56.0), &button).tip(&seen.boards).tip_off(&seen.boards);
    if response.clicked() {
        room.side.open_boards();
        ui.ctx().request_repaint();
    }
    if !cut(Cut::Thaw) {
        let parts = [Part::Words("Rulings")];
        let button = Button { size: 16.0, ..Button::outline("Rulings", &parts, kit::pal::violet()) };
        if fit.button(ui, fit.rect(x, h - EDGE - 56.0 - 62.0, wide, 48.0), &button).clicked() {
            room.side.open_rulings();
            ui.ctx().request_repaint();
        }
    }
}

/// Every waiting table and Game Night, over the right of the room.
#[allow(clippy::too_many_arguments)]
fn panel(room: &mut GameRoom, ui: &mut egui::Ui, fit: Fit, w: f32, h: f32, desk: &Desk, friends: &[Friend], seen: &Seen, did: &mut Did) {
    if !room.lobby.panel {
        return;
    }
    let width = PANEL.min(w - 2.0 * EDGE);
    let bar = crate::shell::games::bar_height(w);
    let plate = fit.rect(w - width - EDGE, bar + 8.0, width + EDGE, h - bar - 8.0);
    ui.interact(plate, ui.scope_id().with("room-panel"), Sense::click());
    ui.painter().rect_filled(plate, fit.len(22.0), kit::look().ground);
    ui.painter().rect_stroke(plate, fit.len(22.0), Stroke::new(fit.len(2.0).max(1.0), kit::look().line), StrokeKind::Inside);
    let parts = [Part::Words("Close")];
    let close = Button { size: 15.0, ..Button::outline("Close", &parts, kit::accent()) };
    if fit.button(ui, fit.rect(w - EDGE - 130.0, bar + 24.0, 110.0, 44.0), &close).clicked() {
        room.lobby.panel = false;
        ui.ctx().request_repaint();
    }
    let inner = fit.rect(w - width, bar + 80.0, width - EDGE, h - bar - 96.0);
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
    egui::ScrollArea::vertical().id_salt("room-panel-list").auto_shrink([false, false]).show(&mut child, |ui| {
        let at = Fit::new(ui.cursor().min, fit.k);
        let wide = width - 2.0 * EDGE;
        let mut y = waiting::heading(ui, at, 0.0, wide, friends);
        y = tickets(ui, at, y, wide, false, &seen.tickets, 0, did) + 28.0;
        y = night_part(room, ui, at, y, wide, desk, friends, seen, did);
        ui.allocate_rect(at.rect(0.0, 0.0, wide, y), Sense::hover());
    });
}

#[cfg(test)]
mod tests {
    use super::board_line;

    #[test]
    fn the_board_card_says_where_the_player_stands() {
        assert_eq!(board_line(&[]), "Nobody has won this month. The first place is up for grabs.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 4)]), "Jo leads. You are one win behind.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 2)]), "Jo leads. You are 3 wins behind.");
        assert_eq!(board_line(&[(Some("Jo"), 5), (None, 5)]), "You and Jo share the lead.");
        assert_eq!(board_line(&[(None, 5), (Some("Jo"), 3)]), "You lead, 2 wins ahead.");
        assert_eq!(board_line(&[(Some("Jo"), 5)]), "Jo leads. You haven't won this month.");
    }
}
