//! What the panel says about a thing, and what its button does.

use banada_core::village::SHARES_EACH;

use super::{pick::Has, *};
use crate::{
    games::{
        camos, decks,
        village::{self, WISHES, WISH_PRICE},
    },
    services::village::Note,
    shell::buddy::goal_bar,
};

pub(super) struct Told {
    pub name: String,
    pub about: String,
    pub more: More,
    /// Who chipped in.
    pub who: String,
    pub deed: Deed,
    /// The few words under the button, and whether they are good news.
    pub under: (String, bool),
}

/// What stands between the words and the button.
pub(super) enum More {
    Nothing,
    /// The finishes: the dearest bought, the one shown, and the next with its
    /// price.
    Finishes { thing: Thing, best: u8, on: u8, next: Option<(u8, Shells)> },
    /// The colours of the floe.
    Floe,
    /// How full a pot is; `chips`: how much to chip in is picked here.
    Pot { full: f32, words: String, tip: String, chips: Option<usize> },
}

pub(super) enum Deed {
    Nothing,
    /// The page's coral button.
    Go { words: &'static str, shells: Option<Shells>, name: String, enabled: bool, act: Act },
    /// For what is theirs already; `on`: it is in use.
    Key { words: &'static str, on: bool, tip: String, act: Act },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Act {
    Buy,
    /// Put it on or out, or take it off again.
    Toggle,
    Finish,
    Chip(u32),
    Share,
    Use,
    Wish,
}

/// "144 more to go", or nothing with enough shells.
fn more_to_go(price: Shells, have: Shells) -> String {
    let short = price.saturating_sub(have);
    if short.is_zero() { String::new() } else { format!("{} more to go", short.short()) }
}

/// What the site has to say, before what the purse has.
fn or(first: Option<String>, then: String) -> (String, bool) {
    let good = [Note::Done, Note::Chipped, Note::Topped, Note::Shared].map(Note::words);
    match first {
        Some(words) => {
            let mint = good.contains(&words.as_str());
            (words, mint)
        }
        None => (then, false),
    }
}

pub(super) fn of(pick: &Pick, desk: &Desk, shelf: &Shelf, now: Now, trying: Option<u8>, amount: usize) -> Told {
    let save = desk.igloo.get();
    let mut told = Told { name: pick.name(shelf).to_owned(), about: pick.about(shelf).to_owned(), more: More::Nothing, who: String::new(), deed: Deed::Nothing, under: Default::default() };
    match pick {
        Pick::Once(once) => {
            let price = Shells::from(once.price());
            let offline = desk.settings.get().appear_offline;
            let left = desk.village.left_today(save, *once);
            let short = more_to_go(price, save.shells);
            let quiet = match left {
                0 => "No more today".to_owned(),
                _ if !short.is_empty() => short,
                n => format!("{n} left today"),
            };
            told.under = or(desk.village.status(save, offline), quiet);
            let name = format!("Use {}, {} shells", once.label(), price.words());
            told.deed = Deed::Go { words: "Use", shells: Some(price), name, enabled: desk.village.can_use(save, *once, offline), act: Act::Use };
        }
        Pick::Project(project) => {
            let pot = desk.village.pot(*project);
            if save.village.built(*project) || pot.as_ref().is_some_and(|p| p.put >= project.pot()) {
                built(&mut told, *project, save);
            } else {
                let shells = pots::amount(*project, pot.as_ref(), amount);
                told.more = More::Pot { full: pots::share(*project, pot.as_ref()), words: pots::words(*project, pot.as_ref()), tip: String::new(), chips: Some(amount) };
                told.who = pots::who(pot.as_ref());
                let said = desk.village.closed_words().map(str::to_owned).or_else(|| desk.village.chip_status(save, *project));
                told.under = or(said, more_to_go(shells.into(), save.shells));
                let name = format!("Chip in {} for {}", Shells::from(shells).count(), project.label());
                told.deed = Deed::Go { words: "Chip in", shells: None, name, enabled: desk.village.can_chip(save, *project, shells), act: Act::Chip(shells) };
            }
        }
        Pick::Goal(goal) => match desk.village.goal().filter(|(g, _)| g == goal && !save.village.raised.contains(g)) {
            Some((_, news)) => {
                let price = village::share_price(save);
                let words = format!("{} / {} shares", news.given.min(news.needed), news.needed);
                let tip = format!("{}. A share is 24 hours of your village's work.", goal_bar::names_words(news).trim_end_matches('.'));
                told.more = More::Pot { full: goal_bar::fraction(news), words, tip, chips: None };
                let short = more_to_go(price, save.shells);
                let quiet = match news.mine {
                    n if n >= SHARES_EACH => "You've given all ten.".to_owned(),
                    _ if !short.is_empty() => short,
                    n => format!("You've given {n} of {SHARES_EACH}"),
                };
                told.under = or(desk.village.share_status(save), quiet);
                let name = format!("Give a share to {}, {} shells", goal.label(), price.words());
                told.deed = Deed::Go { words: "Give", shells: Some(price), name, enabled: desk.village.can_share(save, price), act: Act::Share };
            }
            None => told.under = ("It stands in your village.".into(), true),
        },
        _ => kept(&mut told, pick, desk, shelf, now, trying),
    }
    told
}

/// A project that stands. The wishing hole takes a toss a day.
fn built(told: &mut Told, project: banada_core::village::Project, save: &IglooSave) {
    if project != banada_core::village::Project::Wish {
        told.under = ("Built. It stands in your village.".into(), true);
    } else if save.today.wished {
        let wish = save.village.last_wish.and_then(|i| WISHES.get(usize::from(i)));
        told.under = (wish.map_or("One wish a day.", |w| *w).to_owned(), true);
    } else {
        let price = Shells::from(WISH_PRICE);
        let name = format!("Toss a shell, {} shells", price.words());
        told.deed = Deed::Go { words: "Toss", shells: Some(price), name, enabled: save.shells >= price, act: Act::Wish };
        told.under = (more_to_go(price, save.shells), false);
    }
}

/// Things that are bought once and kept.
fn kept(told: &mut Told, pick: &Pick, desk: &Desk, shelf: &Shelf, now: Now, trying: Option<u8>) {
    let save = desk.igloo.get();
    let has = pick.has(desk, shelf, now);
    let price = pick.price(shelf);
    let on = has == Has::InUse;
    // A camo is never for sale: one not reached yet only says what opens it.
    if let Some(camo) = pick.camo().filter(|_| has == Has::No) {
        told.under.0 = format!("{} opens it. Earned only, never sold.", Pick::opens(camo));
        return;
    }
    match has {
        Has::Rests => {
            told.under.0 = "Back on Monday".into();
            return;
        }
        Has::No => {
            told.under.0 = more_to_go(price, save.shells);
            let name = format!("Buy · {} shells", price.short());
            told.deed = Deed::Go { words: "Buy", shells: Some(price), name, enabled: save.shells >= price, act: Act::Buy };
            return;
        }
        Has::Yours | Has::InUse => {}
    }
    if let Some(thing) = pick.thing() {
        let best = finishes::best(&save.finishes, thing);
        let next = finishes::next(save, thing);
        let trying = trying.filter(|n| *n > best);
        told.more = More::Finishes { thing, best, on: trying.unwrap_or_else(|| finishes::shown(&save.finishes, thing)), next };
        if let (Some(tried), Some((n, cost))) = (trying, next) {
            if tried == n {
                let finish = kit::finish::name(n);
                let short = more_to_go(cost, save.shells);
                told.under.0 = if short.is_empty() { finish.to_owned() } else { format!("{finish}: {short}") };
                let name = format!("Buy {finish} · {}", cost.short());
                told.deed = Deed::Go { words: "Buy", shells: Some(cost), name, enabled: save.shells >= cost, act: Act::Finish };
            } else {
                told.under.0 = format!("{} comes first.", kit::finish::name(n));
            }
            return;
        }
    }
    let arrange = "On Home, Arrange moves it around.";
    let (words, tip) = match pick {
        Pick::Deck(None) | Pick::Chips(None) | Pick::CardCamo(None) | Pick::ChipCamo(None) if on => {
            told.under.0 = "In use".into();
            return;
        }
        Pick::Deck(_) | Pick::Chips(_) => {
            told.under.0 = if on { "In use".into() } else { String::new() };
            let plain = if matches!(pick, Pick::Deck(_)) { "Plain cards" } else { "Plain chips" };
            (if on { plain } else { "Use" }, String::new())
        }
        Pick::CardCamo(_) | Pick::ChipCamo(_) => {
            told.under.0 = if on { "In use".into() } else { String::new() };
            (if on { "Take off" } else { "Use" }, String::new())
        }
        Pick::Item(item) if item.is_worn() => (if on { "Take off" } else { "Wear" }, String::new()),
        Pick::Item(item) if item.is_frame() || rules::tab(*item) == rules::Tab::Games => {
            if rules::retired(*item) {
                told.under.0 = "No longer sold. Yours to keep.".into();
            }
            if *item == Item::FloeColours && on {
                told.more = More::Floe;
            }
            (if on { "Turn off" } else { "Use" }, String::new())
        }
        Pick::Stall(_) if pick.entry(shelf).is_none_or(|e| e.picture.is_none()) => {
            told.under.0 = "Yours. Its picture isn't here yet.".into();
            return;
        }
        Pick::Item(item) => {
            let day = save.got_on.iter().find(|(i, _)| i == item).and_then(|(_, day)| buddy::day_words(day));
            let since = day.map_or_else(String::new, |day| format!("Yours since {day}. "));
            (if on { "Put away" } else { "Put out" }, format!("{since}{arrange}"))
        }
        _ => (if on { "Put away" } else { "Put out" }, arrange.to_owned()),
    };
    told.deed = Deed::Key { words, on, tip, act: Act::Toggle };
}

impl Act {
    /// The button was pressed.
    pub(super) fn go(self, pick: &Pick, desk: &mut Desk, shelf: &Shelf, now: Now) {
        let things = super::super::stall::on_hand(shelf);
        let on = pick.has(desk, shelf, now) == Has::InUse;
        match (self, pick) {
            (Act::Buy, Pick::Item(item)) => {
                if desk.igloo.update(|s| rules::buy(s, *item, now.week, now.today)) && item.is_worn() {
                    put_on(desk.settings, *item);
                }
            }
            (Act::Buy, Pick::Decor(thing)) => {
                desk.igloo.update(|s| village::buy(s, *thing, now.week));
            }
            (Act::Buy, Pick::Deck(Some(deck))) => {
                desk.igloo.update(|s| decks::buy(s, *deck));
            }
            (Act::Buy, Pick::Chips(Some(set))) => {
                desk.igloo.update(|s| decks::buy_chips(s, *set));
            }
            (Act::Buy, Pick::Stall(id)) => {
                desk.igloo.update(|s| crate::games::stall::buy(s, id, now.today, &things));
            }
            (Act::Toggle, Pick::Item(item)) if item.is_worn() => {
                if on {
                    desk.settings.update(|s| s.buddy.wear = None);
                } else {
                    put_on(desk.settings, *item);
                }
            }
            (Act::Toggle, Pick::Item(item)) => desk.igloo.update(|s| rules::toggle(s, *item)),
            (Act::Toggle, Pick::Decor(thing)) => {
                desk.igloo.update(|s| village::toggle(s, *thing));
            }
            (Act::Toggle, Pick::Deck(deck)) => desk.igloo.update(|s| decks::play_with(s, deck.filter(|_| !on))),
            (Act::Toggle, Pick::Chips(set)) => desk.igloo.update(|s| decks::chips_with(s, set.filter(|_| !on))),
            (Act::Toggle, Pick::CardCamo(camo)) => desk.igloo.update(|s| camos::wear_cards(s, camo.filter(|_| !on))),
            (Act::Toggle, Pick::ChipCamo(camo)) => desk.igloo.update(|s| camos::wear_chips(s, camo.filter(|_| !on))),
            (Act::Toggle, Pick::Stall(id)) => {
                desk.igloo.update(|s| if on { crate::games::stall::put_away(s, id) } else { crate::games::stall::put_out(s, id, &things) });
            }
            (Act::Finish, _) => {
                if let Some(thing) = pick.thing() {
                    desk.igloo.update(|s| finishes::buy_finish(s, thing));
                }
            }
            (Act::Chip(shells), Pick::Project(project)) => {
                desk.village.chip(desk.igloo, *project, shells);
            }
            (Act::Share, _) => {
                desk.village.share(desk.igloo);
            }
            (Act::Use, Pick::Once(once)) => {
                let offline = desk.settings.get().appear_offline;
                desk.village.use_it(desk.igloo, *once, offline);
            }
            (Act::Wish, _) => {
                // Any number will do for which line.
                let roll = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 1000);
                desk.igloo.update(|s| village::wish(s, roll));
            }
            _ => {}
        }
    }
}
