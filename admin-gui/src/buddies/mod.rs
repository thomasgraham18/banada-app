//! The Buddies page: every friend's buddy and igloo, as their app last told
//! the site, changed on one card and sent together. What is picked waits as a
//! draft (`draft`) until it is sent; it travels like any gift
//! (`Gift::edit` for the buddy itself), the site hands it to the friend's app
//! with the lineup, and the app puts it in once (`banada_admin::buddies`).
//! Because the page reads the files, it also shows what a separately running
//! server wrote. The Village and the Snow Market are its other two places.

mod about;
mod animal;
mod art;
mod aura;
mod card;
mod data;
mod draft;
mod frame;
mod hats;
mod igloo;
mod play;
mod pretend;
mod rank;
mod top;
mod village;
mod who;

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use banada_admin::{buddies, usage, village as raising};
use banada_core::{buddy::Species, village::Goal};
use banada_ui::{fit, panes::style};
use eframe::egui::{self, pos2, Rect};

use crate::app::App;
use draft::Draft;
use frame::Frame;
use style::K;

/// The pretend friend's place in the list: no Discord id or install id.
const PRETEND: &str = "pretend-friend";
/// How long a line at the foot stays.
const TOAST: Duration = Duration::from_millis(4200);

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Place {
    #[default]
    Buddies,
    Village,
    Market,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Hash)]
enum Tab {
    #[default]
    Animal,
    Colours,
    Aura,
    Hats,
    Rank,
    Igloo,
    About,
    Who,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Animal => "Animal",
            Tab::Colours => "Colours",
            Tab::Aura => "Aura",
            Tab::Hats => "Hats",
            Tab::Rank => "Rank",
            Tab::Igloo => "Igloo",
            Tab::About => "About",
            Tab::Who => "Who they are",
        }
    }
}

/// What was pressed, done after drawing.
pub enum Act {
    Send(String),
    Cancel(String, String),
    /// `true`: the igloos too.
    Wipe(bool),
    /// What the group raises next.
    Raise(Goal),
    OpenPretend,
}

/// What the tabs need to know about who is picked.
pub struct Shown<'a> {
    k: K,
    wide: bool,
    small: bool,
    key: &'a str,
    /// Their first name.
    who: &'a str,
    /// The owner's own buddy.
    own: bool,
    pretend: bool,
    /// Which animals others have.
    taken: Vec<(Species, String)>,
}

impl Shown<'_> {
    /// The alien, the three looks and the rank are there to pick.
    fn everything(&self) -> bool {
        self.own || self.pretend
    }

    fn taken(&self, species: Species) -> Option<&str> {
        self.taken.iter().find(|(s, _)| *s == species).map(|(_, who)| who.as_str())
    }

    /// The least width of a tile in a grid that fills: larger on an ultrawide.
    fn least(&self, units: f32) -> f32 {
        if self.wide {
            units * 1.35
        } else {
            units
        }
    }

    fn picture(&self, units: f32) -> f32 {
        if self.wide {
            units.max(84.0)
        } else {
            units
        }
    }
}

/// A friend's buddy as this page draws it, for the other pages. `None`: they
/// don't share it.
pub fn dressed(row: &buddies::Row, own: bool) -> Option<banada_ui::buddy::Dressed> {
    let base = draft::Base::of(row, own);
    base.look.map(|look| animal::drawn(&look, base.natural))
}

pub use play::{play_card, play_over, play_popup};

/// Everything the page keeps, apart from the Snow Market's.
#[derive(Default)]
struct Page {
    reading: data::Reading,
    place: Place,
    /// The one picked in the list.
    picked: Option<String>,
    tab: Tab,
    /// Unsent changes, per friend: kept while Admin is open.
    drafts: HashMap<String, Draft>,
    pretend: pretend::Pretend,
    /// The "Play a friend" pop-up is open.
    playing: bool,
    card: card::CardState,
    rolls: u32,
    /// The last thing done, its colour and when.
    toast: Option<(String, bool, Instant)>,
    /// "Reset all buddies" was pressed: the question is open, with its "clear
    /// the igloos too" switch.
    wiping: Option<bool>,
}

#[derive(Default)]
pub struct BuddiesUi {
    page: Page,
    /// The owner's own things on the friends' stall.
    pub stall: crate::stall_card::StallUi,
}

impl BuddiesUi {
    /// Read the files again next frame.
    pub fn refresh(&mut self) {
        self.page.reading.refresh();
    }

    /// "Give a gift" on a friend's card leads here, with them picked.
    pub fn pick_friend(&mut self, key: &str) {
        self.page.place = Place::Buddies;
        self.page.picked = Some(key.to_owned());
    }

    /// "Open a pretend friend" elsewhere in Admin leads here.
    pub fn pick_pretend(&mut self) {
        self.page.place = Place::Buddies;
        self.page.picked = Some(PRETEND.to_owned());
        self.page.tab = Tab::Who;
        self.page.pretend.forget();
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    // The page is taken out while drawing: the Snow Market's part needs `app`.
    let mut page = std::mem::take(&mut app.buddies_ui.page);
    let mut acts = Vec::new();
    egui::CentralPanel::default().frame(egui::Frame::new().fill(style::BACK)).show(ui, |ui| {
        show(app, ui, &mut page, &mut acts);
    });
    for act in acts {
        done(app, &mut page, act);
    }
    app.buddies_ui.page = page;
}

fn show(app: &mut App, ui: &mut egui::Ui, page: &mut Page, acts: &mut Vec<Act>) {
    let area = ui.max_rect();
    let ctx = ui.ctx().clone();
    let boost = banada_ui::neon::boost(ctx.content_rect().width() * ctx.zoom_factor());
    let frame = frame::frame(area, fit::unzoomed(&ctx, area.size()), boost);
    let k = K(frame.k);
    let Some(ws) = &app.ws else {
        k.say(ui, frame.body.min, frame.body.width(), 15.0, style::MUT, "Open a workspace first.");
        return;
    };
    let (root, site) = (ws.root.clone(), ws.site());
    if page.reading.keep(&ctx, &usage::dir_for_site(&site), &app.known_pcs) {
        // What wasn't touched follows the site.
        if let Some(data) = &page.reading.data {
            page.drafts.retain(|key, draft| {
                if key == PRETEND {
                    return true;
                }
                let Some(person) = data.person(key) else { return false };
                draft.rebase(draft::Base::of(&person.row, data.own.as_deref() == Some(key)));
                true
            });
        }
    }
    let Some(data) = page.reading.data.take() else { return };
    page.pretend.watch(&ctx);

    // Someone is always picked.
    if page.picked.as_deref().is_none_or(|p| p != PRETEND && data.person(p).is_none()) {
        page.picked = Some(data.own.clone().or_else(|| data.people.first().map(|p| p.row.key.clone())).unwrap_or_else(|| PRETEND.to_owned()));
    }
    let key = page.picked.clone().unwrap_or_else(|| PRETEND.to_owned());
    let pretend = key == PRETEND;
    if pretend {
        page.pretend.look_up(&root);
    }
    let draft_for = |drafts: &HashMap<String, Draft>, key: &str| {
        drafts.get(key).cloned().unwrap_or_else(|| {
            let base = match data.person(key) {
                Some(p) => draft::Base::of(&p.row, data.own.as_deref() == Some(key)),
                None => draft::pretend_base(),
            };
            Draft::new(base)
        })
    };
    let mut draft = draft_for(&page.drafts, &key);
    let person = data.person(&key);
    let who = person.map_or_else(|| "Pretend".to_owned(), |p| p.who().to_owned());
    let taken = Species::ALL.iter().filter_map(|&s| Some((s, data.taken(s, &key)?.to_owned()))).collect();
    let shown = Shown {
        k,
        wide: frame.wide,
        small: frame.small,
        key: &key,
        who: &who,
        own: data.own.as_deref() == Some(key.as_str()),
        pretend,
        taken,
    };

    // The places and, among the buddies, the purse.
    let (place, _) = top::places(ui, k, frame.small, frame.bar, page.place);
    if let Some(place) = place {
        page.place = place;
    }
    match page.place {
        Place::Buddies => {
            top::purse(ui, &shown, frame.bar, &draft);
            let list = entries(&data, &page.drafts);
            let clicked = top::people(ui, k, frame.small, frame.people, &list, &key, |key| Some(draft_for(&page.drafts, key)));
            card_side(ui, &shown, &frame, page, &mut draft, person, acts);
            tabs(ui, &shown, &frame, page, &mut draft, person, &data, acts);
            page.drafts.insert(key.clone(), draft);
            if let Some(clicked) = clicked.filter(|c| *c != key) {
                page.picked = Some(clicked);
                page.card = card::CardState::default();
            }
        }
        Place::Village => {
            let mut toast = None;
            scroll(ui, k, frame.body, "village", |ui| village::draw(ui, k, &data, &mut page.wiping, &mut toast, acts));
            if let Some(words) = toast {
                page.toast = Some((words, false, Instant::now()));
            }
        }
        Place::Market => scroll(ui, k, frame.body, "market", |ui| {
            let (progress, status, busy) = (app.progress.clone(), app.status.clone(), app.busy.clone());
            ui.horizontal(|ui| crate::stall_card::publish_button(app, ui));
            ui.add_space(8.0);
            crate::mods_page::status_line(ui, &progress, &status, &busy);
            crate::stall_card::draw(app, ui);
        }),
    }
    village::question(&ctx, k, &mut page.wiping, acts);
    toast(&ctx, k, area, page);
    page.reading.data = Some(data);
}

/// A scrolling part of the page, with the room the tiles' glow needs.
fn scroll(ui: &mut egui::Ui, k: K, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, body: impl FnOnce(&mut egui::Ui)) {
    let side = k.l(14.0);
    let outer = Rect::from_min_max(pos2(rect.left() - side, rect.top()), pos2(rect.right() + side, rect.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(outer));
    child.set_clip_rect(outer.intersect(ui.clip_rect()));
    let ui = &mut child;
    ui.spacing_mut().scroll = egui::style::ScrollStyle { bar_width: k.l(6.0).max(4.0), bar_inner_margin: 2.0, bar_outer_margin: 0.0, ..egui::style::ScrollStyle::solid() };
    ui.visuals_mut().widgets.inactive.bg_fill = style::EDGE;
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let margin = egui::Margin { left: side as i8, right: (side - k.l(10.0)).max(2.0) as i8, top: k.l(8.0) as i8, bottom: k.l(20.0) as i8 };
        egui::Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            body(ui);
        });
    });
}

fn entries(data: &data::Data, drafts: &HashMap<String, Draft>) -> Vec<top::Entry> {
    let mut list: Vec<top::Entry> = data
        .people
        .iter()
        .map(|p| {
            let key = &p.row.key;
            let draft = drafts.get(key);
            let name = draft.and_then(|d| d.look.as_ref()).map(|l| l.name.clone()).or_else(|| p.row.card.as_ref().map(|c| c.name.clone()));
            let tag = match () {
                _ if data.own.as_ref() == Some(key) => Some(("You", style::CY)),
                _ if draft.is_some_and(|d| !d.changes().is_empty()) => Some(("Not sent", style::AM)),
                _ if p.row.gifts.iter().any(|(_, got)| !got) => Some(("Waiting", style::MUT)),
                _ => None,
            };
            top::Entry { key: key.clone(), who: p.who().to_owned(), under: name.unwrap_or_else(|| "Buddy not shared".to_owned()), tag, pretend: false }
        })
        .collect();
    list.push(top::Entry { key: PRETEND.to_owned(), who: "Pretend friend".to_owned(), under: "Only on your PC".to_owned(), tag: None, pretend: true });
    list
}

fn card_side(ui: &mut egui::Ui, s: &Shown, frame: &Frame, page: &mut Page, draft: &mut Draft, person: Option<&data::Person>, acts: &mut Vec<Act>) {
    let note = page.pretend.note.clone();
    let line = match &note {
        Some((words, _)) => words.as_str(),
        None if page.pretend.hatch => "They hatch a buddy themselves, as a new friend does.",
        None => "They skip the hatch and start with this buddy.",
    };
    let foot = if s.pretend {
        let color = match note {
            Some((_, true)) => style::AM,
            Some((_, false)) => style::MI,
            None => style::MUT,
        };
        let button = if page.pretend.running() { "Start over" } else { "Open Banada as them" };
        card::Foot::Pretend { line, color, button, ready: !page.pretend.persona.name.trim().is_empty() }
    } else if draft.look.is_none() {
        card::Foot::NotShared
    } else {
        card::Foot::Changes
    };
    let standing = person.is_some_and(|p| p.row.standing.is_some());
    card::draw(ui, s, frame.card, draft, &mut page.card, foot, standing, acts);
}

#[allow(clippy::too_many_arguments)]
fn tabs(ui: &mut egui::Ui, s: &Shown, frame: &Frame, page: &mut Page, draft: &mut Draft, person: Option<&data::Person>, data: &data::Data, acts: &mut Vec<Act>) {
    let k = s.k;
    let tabs: Vec<Tab> = match () {
        _ if s.pretend => vec![Tab::Animal, Tab::Colours, Tab::Aura, Tab::Hats, Tab::Rank, Tab::Who],
        _ if draft.look.is_none() => draft.base.purse.iter().map(|_| Tab::Igloo).chain([Tab::About]).collect(),
        _ => {
            let mut all = vec![Tab::Animal, Tab::Colours, Tab::Aura, Tab::Hats];
            if s.own {
                all.push(Tab::Rank);
            }
            all.extend([Tab::Igloo, Tab::About]);
            all
        }
    };
    let mut tab = page.tab;
    if !tabs.contains(&tab) {
        tab = tabs[0];
    }
    let items: Vec<(&str, String, bool)> = tabs.iter().map(|t| (t.label(), t.label().to_owned(), *t == Tab::Rank)).collect();
    let (high, size, pad, spacing) = if frame.small { (38.0, 11.5, 9.0, 0.02) } else { (42.0, 13.0, 20.0, 0.12) };
    let chosen = tabs.iter().position(|t| *t == tab).unwrap_or(0);
    let (_, clicked) = style::segmented(ui, k, frame.tabs.min, frame.tabs.width(), high, size, pad, spacing, &items, chosen);
    if let Some(i) = clicked {
        tab = tabs[i];
        page.tab = tab;
    }
    let pane = Rect::from_min_max(pos2(frame.tabs.left(), frame.tabs.top() + k.l(high + if frame.small { 8.0 } else { 14.0 })), frame.tabs.max);
    let mut cheer = false;
    scroll(ui, k, pane, (tab, s.key), |ui| match tab {
        Tab::Animal => {
            let (taken, all) = data.claimed;
            let side = match () {
                _ if all == 0 => String::new(),
                _ if taken >= all => format!("All {all} animals are taken: new friends get a repeat"),
                _ => format!("{taken} of {all} animals are taken. Each new friend rolls among the rest"),
            };
            animal::animals(ui, s, draft, &side, &mut cheer);
        }
        Tab::Colours => animal::colours(ui, s, draft),
        Tab::Aura => aura::draw(ui, s, draft, &mut page.rolls),
        Tab::Hats => hats::draw(ui, s, draft, s.pretend.then_some(&mut page.pretend.extras), &mut cheer),
        Tab::Rank => rank::draw(ui, s, draft),
        Tab::Igloo => igloo::draw(ui, s, draft),
        Tab::About => {
            if let Some(person) = person {
                about::draw(ui, s, &person.row, acts);
            }
        }
        Tab::Who => who::draw(ui, s, &mut page.pretend),
    });
    if cheer {
        page.card.play = Some((banada_ui::sprite::Play::Happy, ui.input(|i| i.time)));
    }
}

/// The line at the foot of the page that says what was done.
fn toast(ctx: &egui::Context, k: K, area: Rect, page: &mut Page) {
    let Some((words, bad, since)) = &page.toast else { return };
    let left = TOAST.saturating_sub(since.elapsed());
    if left.is_zero() {
        page.toast = None;
        return;
    }
    ctx.request_repaint_after(left);
    let color = if *bad { style::ER } else { style::MI };
    egui::Area::new(egui::Id::unique("buddies-toast"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(area.center().x, area.bottom() - k.l(28.0)))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(style::BACK)
                .stroke(egui::Stroke::new(k.l(1.5).max(1.0), color))
                .corner_radius(k.l(12.0))
                .inner_margin(k.v(20.0, 12.0))
                .shadow(egui::Shadow { offset: [0, 0], blur: k.l(20.0) as u8, spread: 0, color: style::faint(color, 0.33) })
                .show(ui, |ui| {
                    ui.set_max_width(area.width() * 0.9);
                    ui.label(egui::RichText::new(words).font(k.font(banada_ui::text_medium, 15.0)).color(color));
                });
        });
}

/// Do what was pressed.
fn done(app: &mut App, page: &mut Page, act: Act) {
    let Some(ws) = &app.ws else { return };
    let (root, site) = (ws.root.clone(), ws.site());
    let dir = usage::dir_for_site(&site);
    let now = data::now();
    let said: Result<String, String> = match act {
        Act::Send(key) => {
            let Some(draft) = page.drafts.get_mut(&key) else { return };
            let Some(gift) = draft.gift() else { return };
            let data = page.reading.data.as_ref();
            let own = data.is_some_and(|d| d.own.as_deref() == Some(key.as_str()));
            let who = data.and_then(|d| d.person(&key)).map(|p| p.who().to_owned()).unwrap_or_default();
            let name = draft.look.as_ref().map(|l| l.name.trim().to_owned()).unwrap_or_default();
            match buddies::send_gift(&dir, &key, gift, now) {
                Ok(_) => {
                    draft.clear();
                    page.card.play = None;
                    Ok(if own { format!("{name} has it on.") } else { format!("Sent. It arrives the next time {who}\u{2019}s Banada is open.") })
                }
                Err(e) => Err(format!("Couldn\u{2019}t send that: {e}")),
            }
        }
        Act::Cancel(key, id) => match buddies::cancel_gift(&dir, &key, &id) {
            Ok(true) => Ok("Taken back before it arrived.".to_owned()),
            Ok(false) => Err("It already arrived. Send the opposite to undo it.".to_owned()),
            Err(e) => Err(format!("Couldn\u{2019}t take it back: {e}")),
        },
        Act::Wipe(everything) => match buddies::wipe(&dir, everything, now) {
            Ok(_) => {
                // Drafts were about the old buddies.
                page.drafts.retain(|k, _| k == PRETEND);
                Ok("Buddies wiped. Each friend hatches again the next time their Banada is open.".to_owned())
            }
            Err(e) => Err(format!("Couldn\u{2019}t wipe the buddies: {e}")),
        },
        Act::Raise(goal) => match raising::pick_goal(&dir, goal, &data::active(&dir)) {
            Ok(true) => Ok(format!("{} is being raised. Friends see it within a minute.", goal.label())),
            Ok(false) => Err("Shares are already in the one being raised, or that one stands already.".to_owned()),
            Err(e) => Err(format!("Couldn\u{2019}t pick it: {e}")),
        },
        Act::OpenPretend => {
            play::open(page, &root, &site);
            return;
        }
    };
    page.toast = Some(match said {
        Ok(words) => (words, false, Instant::now()),
        Err(words) => (words, true, Instant::now()),
    });
    page.reading.refresh();
}
