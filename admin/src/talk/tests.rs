use std::fs;

use banada_core::{
    buddy::{parse_lineup, Buddy, Card, CardPost},
    gamenight_result::Moment,
};

use super::*;
use crate::{access::Access, gamenight::Book};

const DAY: u64 = 24 * 3600;
/// Noon, 2026-12-22.
const NOW: u64 = 20_809 * DAY + DAY / 2;

fn day(secs: u64) -> u64 {
    secs / DAY
}

fn game(game: NightGame, players: &[&str], winners: &[&str]) -> Finished {
    let keys = |all: &[&str]| all.iter().map(|k| (*k).to_owned()).collect();
    Finished { game, started: NOW, ended: NOW, players: keys(players), winners: keys(winners), moment: None, pot: false }
}

/// A book whose friends aren't new any more.
fn known(keys: &[&str]) -> Book {
    let mut book = Book::default();
    let played = keys.iter().map(|k| ((*k).to_owned(), QUIET_GAMES));
    book.talk_mut().played.extend(played);
    book
}

#[test]
fn nobody_new_is_ruled_on() {
    let mut book = known(&["a"]);
    let chess = game(NightGame::Chess, &["a", "new"], &["new"]);
    for _ in 0..QUIET_GAMES {
        play(&mut book, &chess, NOW);
    }
    assert!(words(&book, NOW).is_empty(), "{:?}", words(&book, NOW));
    play(&mut book, &chess, NOW);
    assert!(words(&book, NOW).is_empty(), "the streak was at three");
    play(&mut book, &game(NightGame::Chess, &["a", "new"], &["a"]), NOW);
    for _ in 0..3 {
        play(&mut book, &chess, NOW);
    }
    assert!(words(&book, NOW).contains(&STREAK.to_owned()));
}

fn play(book: &mut Book, done: &Finished, now: u64) {
    book.report(done, false, now, day);
}

fn holder(book: &Book, game: NightGame) -> Option<String> {
    book.talk_view().talk.holders.get(&game).map(|h| h.key.clone())
}

fn words(book: &Book, now: u64) -> Vec<String> {
    book.talk_view().lines(now, |k| Some(k.to_owned())).into_iter().map(|l| l.word).collect()
}

fn holds(book: &Book, key: &str, friends: &[&str]) -> Vec<String> {
    let friends: Vec<String> = friends.iter().map(|f| (*f).to_owned()).collect();
    book.talk_view().holds(key, false, false, friends.iter())
}

#[test]
fn a_month_is_the_calendars() {
    assert_eq!(month_of(0), 1970 * 12);
    assert_eq!(month_of(20_809), 2026 * 12 + 11);
    assert_eq!(month_of(20_818), 2026 * 12 + 11);
    assert_eq!(month_of(20_819), 2027 * 12);
    // A leap day.
    assert_eq!(month_of(19_782), 2024 * 12 + 1);
    assert_eq!(month_of(19_783), 2024 * 12 + 2);
}

#[test]
fn a_trophy_moves_to_one_winner_among_enough_friends() {
    use NightGame::{Chess, Dice, Holdem, Igloo21};
    let mut book = known(&["a", "b", "c"]);
    play(&mut book, &game(Dice, &["a", "b"], &["a"]), NOW);
    assert_eq!(holder(&book, Dice), None, "two aren't enough");
    play(&mut book, &game(Dice, &["a", "b", "c"], &["a"]), NOW);
    assert_eq!(holder(&book, Dice).as_deref(), Some("a"));
    play(&mut book, &game(Dice, &["a", "b", "c"], &["b", "c"]), NOW);
    play(&mut book, &game(Dice, &["a", "b", "c"], &[]), NOW);
    assert_eq!(holder(&book, Dice).as_deref(), Some("a"), "a shared win or a draw leaves it");
    play(&mut book, &game(Chess, &["a", "b"], &["b"]), NOW);
    assert_eq!(holder(&book, Chess).as_deref(), Some("b"));
    for none in [Holdem, Igloo21] {
        play(&mut book, &game(none, &["a", "b", "c"], &["a"]), NOW);
        assert_eq!(holder(&book, none), None);
    }
    assert!(!words(&book, NOW).contains(&DETHRONED.to_owned()));
    play(&mut book, &game(Chess, &["a", "b"], &["a"]), NOW + 3 * DAY);
    let lines = book.talk_view().lines(NOW + 3 * DAY, |k| Some(k.to_owned()));
    let gone = lines.iter().find(|l| l.word == DETHRONED).unwrap();
    assert_eq!((gone.about.as_str(), gone.by.as_deref(), gone.n), ("b", Some("a"), 3));
    // Newest first, then the Tusk and the Night Crown, then the kept ones.
    let held = book.talk_view().holds("a", true, true, std::iter::empty());
    assert_eq!(held[..5], ["chess", "dice", "tusk", "night_crown", "igloo21_bronze"].map(String::from));
}

#[test]
fn trophies_are_kept_at_one_ten_and_fifty() {
    use NightGame::Chess;
    let mut book = Book::default();
    let mut kept = |wins: u32| {
        while book.talk_view().wins.get("a").and_then(|w| w.get(&Chess)).copied().unwrap_or(0) < wins {
            play(&mut book, &game(Chess, &["a", "b"], &["a"]), NOW);
        }
        holds(&book, "a", &[]).into_iter().filter(|w| w.starts_with("chess_")).collect::<Vec<_>>()
    };
    assert_eq!(kept(1), ["chess_bronze"]);
    assert_eq!(kept(9).len(), 1);
    assert_eq!(kept(10), ["chess_silver", "chess_bronze"]);
    assert_eq!(kept(49).len(), 2);
    assert_eq!(kept(50), ["chess_gold", "chess_silver", "chess_bronze"]);
}

#[test]
fn trophies_across_games() {
    let mut book = Book::default();
    play(&mut book, &game(NightGame::Chess, &["a", "b"], &["a"]), NOW);
    assert!(holds(&book, "a", &["a", "b"]).contains(&EVERY_FRIEND.to_owned()));
    assert!(!holds(&book, "a", &["a", "b", "c"]).contains(&EVERY_FRIEND.to_owned()));
    assert!(!holds(&book, "a", &["a"]).contains(&EVERY_FRIEND.to_owned()), "nobody to beat");
    for every in EVERY {
        assert!(!holds(&book, "a", &[]).contains(&EVERY_GAME.to_owned()));
        play(&mut book, &game(every, &["a", "b"], &["a"]), NOW);
    }
    assert!(holds(&book, "a", &[]).contains(&EVERY_GAME.to_owned()));
    let mut view = book.talk_view();
    view.nights.insert("a".into(), 3);
    assert!(view.holds("a", false, false, std::iter::empty()).contains(&THREE_NIGHTS.to_owned()));
}

#[test]
fn a_streak_and_a_first_win() {
    use NightGame::FourInARow;
    let mut book = known(&["a", "b"]);
    let win = |book: &mut Book, who: &str| play(book, &game(FourInARow, &["a", "b"], &[who]), NOW);
    let streaks = |book: &Book| words(book, NOW).iter().filter(|w| *w == STREAK).count();
    win(&mut book, "a");
    assert_eq!(words(&book, NOW), [FIRST_WIN]);
    win(&mut book, "a");
    // A draw ends the run.
    play(&mut book, &game(FourInARow, &["a", "b"], &[]), NOW);
    win(&mut book, "a");
    win(&mut book, "a");
    assert_eq!(streaks(&book), 0);
    win(&mut book, "a");
    assert_eq!(streaks(&book), 1);
    win(&mut book, "a");
    assert_eq!(streaks(&book), 1, "told once a run");
    assert_eq!(words(&book, NOW).iter().filter(|w| *w == FIRST_WIN).count(), 1);
}

#[test]
fn table_talk_is_short_and_recent() {
    let mut book = known(&["a", "b"]);
    let mut done = game(NightGame::Chess, &["a", "b"], &[]);
    let moment = |about: &str, by: Option<&str>| Some(Moment { word: "quick_mate".into(), about: about.into(), by: by.map(str::to_owned), n: 4 });
    for wrong in [moment("z", None), moment("a", Some("z"))] {
        done.moment = wrong;
        play(&mut book, &done, NOW);
    }
    assert!(words(&book, NOW).is_empty(), "only about players");
    done.moment = moment("a", Some("b"));
    for i in 0..25 {
        play(&mut book, &done, NOW + i);
    }
    assert_eq!(words(&book, NOW + 30).len(), MOST_LINES);
    assert_eq!(book.talk_view().lines(NOW + 30, |k| Some(k.to_owned()))[0].at, NOW + 5);
    assert!(words(&book, NOW + KEPT_SECS + 24).is_empty());
}

fn away(to: &str) -> AwayPost {
    AwayPost { game: "chess".into(), buddy_of: to.into(), won: false }
}

#[test]
fn away_news_is_taken_once_a_day_from_and_about_friends() {
    let mut talk = Talk::default();
    let friend = |k: &str| ["a", "b", "c"].contains(&k);
    assert!(!talk.away("a", &away("a"), NOW, day, friend), "their own buddy");
    assert!(!talk.away("a", &away("z"), NOW, day, friend), "no friend");
    assert!(!talk.away("a", &AwayPost { game: "tag".into(), ..away("b") }, NOW, day, friend), "no such game");
    assert!(talk.away("a", &away("b"), NOW, day, friend));
    assert!(!talk.away("a", &away("b"), NOW + 60, day, friend), "once a day");
    assert!(talk.away("a", &away("c"), NOW, day, friend));
    assert!(talk.away("a", &AwayPost { game: "dice".into(), ..away("b") }, NOW, day, friend));
    assert!(talk.away("c", &away("b"), NOW, day, friend));
    assert!(talk.away("a", &away("b"), NOW + DAY, day, friend), "the next day");
    let view = |talk: &Talk, now| Snapshot { talk: talk.clone(), ..Snapshot::default() }.away("b", now, |k| Some(k.to_owned()));
    let news = view(&talk, NOW + DAY);
    assert_eq!(news.len(), 4);
    assert!(news[0].id.starts_with("away-") && news[0].by == "a");
    assert!(view(&talk, NOW + DAY + KEPT_SECS).is_empty());
    // Thirty friends on one day: the newest twenty stay.
    let mut talk = Talk::default();
    for i in 0..30 {
        assert!(talk.away(&format!("f{i}"), &away("b"), NOW, day, |_| true));
    }
    assert_eq!(view(&talk, NOW).len(), MOST_AWAY);
    assert_eq!(view(&talk, NOW)[0].by, "f10");
}

#[test]
fn a_rename_takes_everything_along() {
    let mut book = known(&["pc", "b"]);
    for _ in 0..2 {
        play(&mut book, &game(NightGame::Chess, &["pc", "b"], &["pc"]), NOW);
    }
    let talk = book.talk_mut();
    assert!(talk.away("pc", &away("b"), NOW, day, |_| true));
    assert!(talk.away("b", &away("pc"), NOW, day, |_| true));
    book.rename("pc", "me");
    play(&mut book, &game(NightGame::Chess, &["me", "b"], &["me"]), NOW);
    assert_eq!(holder(&book, NightGame::Chess).as_deref(), Some("me"));
    assert!(words(&book, NOW).contains(&STREAK.to_owned()));
    let view = book.talk_view();
    assert!(!format!("{:?}", view.talk).contains("\"pc\""));
    assert_eq!(view.away("me", NOW, |k| Some(k.to_owned())).len(), 1);
    assert!(!book.talk_mut().away("me", &away("b"), NOW, day, |_| true), "still once a day");
    let board = book.talk_view().board(Some("chess"), &[("me".to_owned(), "M".to_owned())].into(), NOW, day).board.unwrap();
    let top = vec![Tally { key: "M".into(), wins: 3 }];
    assert_eq!((board.holder.as_deref(), board.month, board.all), (Some("M"), top.clone(), top));
}

#[test]
fn the_board_keeps_two_months() {
    let mut book = Book::default();
    play(&mut book, &game(NightGame::Chess, &["a", "b"], &["a"]), NOW);
    play(&mut book, &game(NightGame::Dice, &["a", "b"], &["a"]), NOW + 40 * DAY);
    let friends: BTreeMap<String, String> = [("a".to_owned(), "A".to_owned())].into();
    let all = book.talk_view().board(None, &friends, NOW + 40 * DAY, day).all.unwrap();
    assert_eq!(all.month, [Tally { key: "A".into(), wins: 1 }]);
    assert_eq!(book.talk_view().talk.months.len(), 2);
    play(&mut book, &game(NightGame::Dice, &["a", "b"], &["a"]), NOW + 100 * DAY);
    assert_eq!(book.talk_view().talk.months.len(), 1);
}

#[test]
fn the_lineup_shows_trophies_and_keeps_quiet_friends_out_of_the_talk() {
    const SAM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const JO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let dir = std::env::temp_dir().join(format!("banada-talk-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut access = Access::default();
    access.set_approved(SAM, true).unwrap();
    access.set_approved(JO, true).unwrap();
    access.save(&dir).unwrap();
    let people = People::load(&dir, access);
    let lineup = Lineup::open(&dir);
    let post = |id: &str, quiet_games: bool| {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of(id), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let post = CardPost { card: Some(card), quiet_games, ..CardPost::default() };
        lineup.post(id, id, true, &serde_json::to_vec(&post).unwrap(), &people, NOW).unwrap()
    };
    post(JO, false);
    let mut book = known(&[SAM, JO]);
    play(&mut book, &game(NightGame::Chess, &[SAM, JO], &[SAM]), NOW);
    let mut view = book.talk_view();
    view.sitting.insert(SAM.into(), NightGame::Chess);
    lineup.set_talk(view);
    let answer = post(SAM, false);
    let sam = |answer: &str| {
        let friends = parse_lineup(answer.as_bytes()).unwrap();
        friends.into_iter().find(|f| f.key == people.public_key(SAM)).unwrap()
    };
    assert_eq!(sam(&answer).holds, ["chess", "chess_bronze", "every_friend"]);
    assert_eq!(sam(&answer).at.as_deref(), Some("chess"));
    assert_eq!(parse_moments(answer.as_bytes()).len(), 1);
    assert!(!answer.contains(SAM) && !answer.contains(JO) && !answer.contains("\"away\""));
    post(SAM, true);
    assert!(!post(JO, false).contains("\"moments\""));
    let _ = fs::remove_dir_all(&dir);
}
