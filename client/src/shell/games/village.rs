//! The Snow Market's Village tab: the decorations for the village on Home.
//! Your spot and sky and path are bought on the market's own shelves and
//! stage; the use-once things (`once`), the village's pots (`projects`) and
//! what is raised together (`raising`) have the whole width. `services::village`
//! asks the site. A pot shows what is in it and first names, never who gave
//! what. A built wishing hole takes a toss, which stays on this PC.

use banada_core::shells::Shells;
use banada_core::village::{Decor, Once, Pot, Project, SHARES_EACH};
use banada_ui::{
    fit::{Button, Part, Sheet},
    village_art::{self, Piece},
};
use eframe::egui::Align;

use super::{
    market::{aside, goods, named, own, Columns},
    *,
};
use crate::{
    games::{
        finishes::Thing,
        village::{self as rules, WISHES, WISH_PRICE},
    },
    services::village::Note,
    shell::buddy::{goal_bar, village_row},
};

mod once;
mod projects;
mod raising;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Sub {
    #[default]
    Spot,
    Sky,
    Once,
    Projects,
    Raise,
}

impl Sub {
    fn label(self) -> &'static str {
        match self {
            Sub::Spot => "Your spot",
            Sub::Sky => "Sky and path",
            Sub::Once => "Use once",
            Sub::Projects => "Projects",
            Sub::Raise => "Raising together",
        }
    }
}

#[derive(Default)]
pub(super) struct VillageTab {
    sub: Sub,
    /// The thing on the stage, or the raised one in the big picture.
    looking_at: Option<Piece>,
    trying: Option<u8>,
    reveal: bool,
}

/// Is there anything raised together to show?
fn raising_shown(desk: &Desk) -> bool {
    desk.village.goal().is_some() || !desk.igloo.get().village.raised.is_empty()
}

impl VillageTab {
    #[cfg(test)]
    pub(super) fn open(&mut self, sub: Sub) {
        self.sub = sub;
    }

    fn sub(&self, desk: &Desk) -> Sub {
        if self.sub == Sub::Raise && !raising_shown(desk) { Sub::Spot } else { self.sub }
    }

    /// These have no stage beside them.
    pub(super) fn wants_the_whole_page(&self, desk: &Desk) -> bool {
        !matches!(self.sub(desk), Sub::Spot | Sub::Sky)
    }

    pub(super) fn on_the_spot(&self) -> bool {
        self.sub == Sub::Spot
    }

    /// The five small shelves' names, from `beside` (left, middle), on to more
    /// lines where `width` ends. Returns where the page goes on.
    pub(super) fn subs(&mut self, ui: &mut egui::Ui, fit: Fit, desk: &Desk, width: f32, beside: (f32, f32)) -> f32 {
        let painter = ui.painter().clone();
        let chosen = self.sub(desk);
        let (mut x, mut y) = beside;
        let all = [Sub::Spot, Sub::Sky, Sub::Once, Sub::Projects, Sub::Raise];
        for sub in all.into_iter().filter(|s| *s != Sub::Raise || raising_shown(desk)) {
            let galley = painter.layout_no_wrap(sub.label().to_owned(), fit.font(text, 24.0), kit::pal::muted());
            let wide = galley.size().x / fit.k;
            if x + wide > width + 1.0 {
                (x, y) = (0.0, y + 56.0);
            }
            let rect = fit.rect(x, y - 24.0, wide, 48.0);
            let response = ui.interact(rect, ui.scope_id().with(("sub", sub.label())), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sub == chosen, sub.label()));
            let ink = match () {
                _ if sub == chosen => kit::accent(),
                _ if response.hovered() => kit::pal::warm_white(),
                _ => kit::pal::muted(),
            };
            painter.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, ink);
            if sub == chosen {
                painter.rect_filled(fit.rect(x, y + 21.0, wide, 3.0), 0.0, kit::accent());
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                (self.sub, self.looking_at, self.trying) = (sub, None, None);
                ui.ctx().request_repaint();
            }
            x += wide + 30.0;
        }
        y + 30.0
    }

    /// The decorations of the chosen section.
    fn things(&self, desk: &Desk) -> Vec<Decor> {
        rules::section(self.sub(desk) == Sub::Spot).collect()
    }

    fn picked(&self, desk: &Desk) -> Decor {
        let things = self.things(desk);
        match self.looking_at {
            Some(Piece::Decor(d)) if things.contains(&d) => d,
            _ => things[0],
        }
    }

    /// Under the tabs, from `y`; `lowest`: where the words under it would
    /// stand on an empty page. Returns how far down it reaches.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn body(&mut self, ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &mut Desk, week: u64, y: f32, lowest: f32) -> f32 {
        // In the middle of the room there is, by how tall it was.
        match self.sub(desk) {
            Sub::Once => once::show(ui, fit, at, desk, y, lowest),
            Sub::Projects => projects::show(ui, fit, at, desk, y, lowest),
            Sub::Raise => raising::show(self, ui, fit, at, desk, y, lowest),
            Sub::Spot | Sub::Sky => {
                let things = self.things(desk);
                let picked = self.picked(desk);
                let goods: Vec<goods::Good> = things.iter().map(|&d| good(d, week, desk)).collect();
                let sheet = Sheet { fit, arrangement: if at.small { kit::fit::Arrangement::Small } else { kit::fit::Arrangement::Full }, size: vec2(at.aside.0 + at.aside.1, 0.0), beside: 0.0, shown: 0.0 };
                let (columns, height) = goods::shape(&sheet, at, things.len(), false);
                let tall = goods::tall(things.len(), columns, height);
                let top = y + ((lowest - y - tall) / 2.0).max(0.0);
                let chosen = things.iter().position(|d| *d == picked);
                if let Some(i) = goods::shelves(ui, fit, 0.0, top, at.left, columns, height, &goods, chosen) {
                    (self.looking_at, self.trying, self.reveal) = (Some(Piece::Decor(things[i])), None, true);
                }
                top + tall
            }
        }
    }

    /// The picked decoration on the stage. Returns how far down it reaches.
    pub(super) fn stage(&mut self, ui: &mut egui::Ui, fit: Fit, place: (f32, f32, f32, f32), desk: &mut Desk, week: u64) -> f32 {
        let thing = self.picked(desk);
        let save = desk.igloo.get();
        let on = save.village.uses(thing);
        let subject = aside::Subject {
            name: thing.label(),
            words: rules::about(thing),
            thing: Some(Thing::Decor(thing)),
            owned: save.village.owned.contains(&thing),
            on_stall: rules::on_the_stall(thing, week),
            price: rules::price(thing).into(),
            toggle: if on { "Put it away" } else { "Put it out" },
            floe: false,
        };
        let trying = self.trying;
        let (bottom, act) = aside::show(ui, fit, place, desk, &subject, trying, |ui, painter, rect, desk| {
            let mut finishes = desk.igloo.get().finishes.clone();
            if let Some(n) = trying {
                finishes.insert(Thing::Decor(thing).key(), finishes::Finished { best: n, shown: n });
            }
            let d = desk.dressed();
            // One clock for the buddy and for Banadium's shimmer.
            let time = buddy::alive(ui, &d, desk.moves);
            let ground = rect.top() + rect.height() * kit::backdrop::FEET;
            village_row::preview(painter, rect, ground, Piece::Decor(thing), &d, &finishes, time);
        });
        match act {
            Some(aside::Act::Buy) => {
                desk.igloo.update(|s| rules::buy(s, thing, week));
            }
            Some(aside::Act::Toggle) => {
                desk.igloo.update(|s| rules::toggle(s, thing));
            }
            Some(aside::Act::Try(n)) => self.trying = n,
            _ => {}
        }
        if std::mem::take(&mut self.reveal) && place.2 >= place.0 + place.2 {
            // Only where the stage stands under the shelves.
            ui.scroll_to_rect(fit.rect(place.0, place.1, place.2, bottom - place.1), None);
        }
        bottom
    }
}

/// One thing for the spot, sky or path.
fn good<'a>(thing: Decor, week: u64, desk: &Desk) -> goods::Good<'a> {
    let save = desk.igloo.get();
    let price = rules::price(thing);
    let state = if save.village.uses(thing) {
        goods::State::InUse
    } else if save.village.owned.contains(&thing) {
        goods::State::Yours
    } else if !rules::on_the_stall(thing, week) {
        goods::State::Resting
    } else {
        goods::State::Price { words: Shells::from(price).short(), can: save.shells >= price, back: rules::just_in(thing, week) }
    };
    let finish = finishes::shown(&save.finishes, Thing::Decor(thing));
    let flag = glow(desk);
    let art = Box::new(move |painter: &Painter, rect: Rect| {
        kit::finish::paint(painter, finish, None, |p| village_art::paint_fit(p, Piece::Decor(thing), rect, flag));
    });
    goods::Good { name: thing.label(), state, art }
}

/// The art's flag flies in the buddy's own glow.
fn glow(desk: &Desk) -> Color32 {
    art::glow_color(desk.dressed().buddy.glow)
}

/// Words in `x`'s column, `y` their first line's middle, on to more lines,
/// named for screen readers and tests. Returns how much lower that makes what
/// follows.
#[allow(clippy::too_many_arguments)]
fn said(ui: &mut egui::Ui, fit: Fit, x: f32, y: f32, align: Align, units: f32, color: Color32, width: f32, words: &str) -> f32 {
    let painter = ui.painter().clone();
    let more = fit.two_lines(&painter, x, y, align, text, units, color, width, words);
    let left = match align {
        Align::Min => x,
        Align::Center => x - width / 2.0,
        Align::Max => x - width,
    };
    named(ui, fit.rect(left, y - units * 0.6, width, units * 1.2 + more), words, words);
    more
}

/// How much lower `said` makes what follows.
fn lines(ui: &egui::Ui, fit: Fit, units: f32, width: f32, words: &str) -> f32 {
    fit.second_line(ui.painter(), text, units, width, words)
}

/// "1,240 / 2,000", or only what it takes while the site can't say what is in
/// it.
fn pot_words(project: Project, pot: Option<&Pot>) -> String {
    let goal = Shells::from(project.pot()).words();
    match pot {
        Some(pot) => format!("{} / {goal}", Shells::from(pot.put.min(project.pot())).words()),
        None => format!("Pot of {goal}"),
    }
}

/// Who chipped in, by first name. Never how much.
fn names_line(pot: Option<&Pot>) -> String {
    match pot.map(|p| p.names.as_slice()) {
        None => String::new(),
        Some([]) => "Nobody has chipped in yet.".to_owned(),
        Some(names) => format!("Chipped in: {}", names.join(", ")),
    }
}

fn share(project: Project, pot: Option<&Pot>) -> f32 {
    pot.map_or(0.0, |p| p.put.min(project.pot()) as f32 / project.pot() as f32)
}

/// The chips: what the button says, its name's middle, and the shells.
fn chips(project: Project, pot: Option<&Pot>) -> [(&'static str, &'static str, u32); 4] {
    let rest = project.pot().saturating_sub(pot.map_or(0, |p| p.put));
    [("10", "10", 10), ("50", "50", 50), ("100", "100", 100), ("The rest", "the rest", rest)]
}

/// Why some of the chips can't be pressed, if the purse is the reason.
fn purse_words(project: Project, pot: Option<&Pot>, shells: u32) -> Option<String> {
    let chips = chips(project, pot);
    let short: Vec<&str> = chips.iter().filter(|(.., n)| *n > shells).map(|(_, how, _)| *how).collect();
    let (last, others) = short.split_last()?;
    let least = chips.iter().map(|(.., n)| *n).filter(|n| *n > 0).min()?;
    if least > shells {
        return Some(format!("{} more to chip in.", Shells::from(least - shells).count()));
    }
    let which = if others.is_empty() { (*last).to_owned() } else { format!("{} or {last}", others.join(", ")) };
    Some(format!("Not enough shells for {which}."))
}
