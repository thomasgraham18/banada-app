//! Settings: the sections at the left, their options, and a picture that
//! shows what they do. The options are one list (`options`), which the search
//! looks through too.

mod cards;
mod doors;
mod draw;
mod options;
mod parts;
mod report;
mod sound;

pub(super) use sound::trying;

pub use report::{ReportForm, WITH_NOTE};

use std::time::{Duration, Instant};

use banada_ui::{
    self as kit, fit, mono,
    pieces::{self, Plan, Press, Shape, Size},
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke, StrokeKind};

use self::{
    draw::Desk,
    options::{Facts, Id, Opt},
};
use super::{buddy, page_frame, sign_in, Nav, Page};
use crate::{
    features::Cx,
    services::{
        account::Account,
        content::{self, ContentChecks},
        desk_buddy,
        updates::{Status, Updates},
        year::{self, Year},
    },
};

/// The page's sections.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tab {
    #[default]
    Look,
    Open,
    Sound,
    /// Only with a buddy showing.
    Buddy,
    Friends,
    /// The PC tools.
    Pc,
    Updates,
    Help,
    Credits,
}

impl Tab {
    const ALL: [Tab; 9] = [Tab::Look, Tab::Open, Tab::Sound, Tab::Buddy, Tab::Friends, Tab::Pc, Tab::Updates, Tab::Help, Tab::Credits];

    /// `buddy`: the name of the one showing.
    fn name(self, buddy: &str) -> &str {
        match self {
            Tab::Look => "Look",
            Tab::Open => "Open and close",
            Tab::Sound => "Sound",
            Tab::Buddy => buddy,
            Tab::Friends => "Friends",
            Tab::Pc => "This PC",
            Tab::Updates => "Updates",
            Tab::Help => "Help",
            Tab::Credits => "Credits",
        }
    }
}

/// A question, or something to read, over the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Useful,
    SignOut,
    /// "Everything that's sent".
    Sent,
    /// What goes with a note.
    WithNote,
    /// A font's licence, or all of them.
    Licence(super::credits::Read),
    /// Not a question: "Go to it" wants the Help section.
    GoHelp,
}

/// Where the page stands.
#[derive(Default)]
pub struct State {
    pub tab: Tab,
    find: String,
    ask: Option<Ask>,
    /// This year's hours, and when they were read.
    hours: Option<(Instant, Option<u32>)>,
}

impl State {
    /// Show `tab`, leaving any search.
    pub fn open(&mut self, tab: Tab) {
        self.tab = tab;
        self.find.clear();
        self.ask = None;
    }
}

/// What the page is told about the rest of Banada.
#[derive(Default)]
pub struct Around {
    /// WinUtil's page, where there is one.
    pub winutil: Option<Page>,
    /// Why the buddy stays off the desktop.
    pub desk_away: Option<desk_buddy::Reason>,
    /// A friend's first name, for "What they see of you".
    pub friend: Option<String>,
    /// The song playing: title and artist.
    pub song: Option<(String, String)>,
    /// How many things the last Check my PC found, if it ran since Banada did.
    pub pc_found: Option<usize>,
    /// Whether pictures may move.
    pub moves: bool,
}

/// The year's file is read again this often.
const READ_AGAIN: Duration = Duration::from_secs(10);

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    cx: &mut Cx,
    state: &mut State,
    around: &Around,
    updates: &mut Updates,
    content: &mut ContentChecks,
    report: &mut ReportForm,
    account: &mut Account,
) -> Option<Nav> {
    let mut nav = None;
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        pieces::page(ui, "settings", |ui, size| {
            let has = buddy::has_buddy(cx.settings.get());
            if state.tab == Tab::Buddy && !has {
                state.tab = Tab::Look;
            }
            if state.tab == Tab::Pc && state.hours.is_none_or(|h| h.0.elapsed() > READ_AGAIN) {
                state.hours = Some((Instant::now(), hours_this_year(cx)));
            }
            let mut desk = Desk {
                cx,
                around,
                updates,
                content,
                account,
                hours: state.hours.and_then(|h| h.1),
                ask: &mut state.ask,
                nav: None,
            };
            body(ui, size, &mut desk, report, &mut state.tab, &mut state.find);
            nav = desk.nav.take();
        });
    });
    // "Go to it" is this page's own move.
    if state.ask == Some(Ask::GoHelp) {
        state.open(Tab::Help);
        nav = None;
        ui.ctx().request_repaint();
    }
    asks(ui, cx, state, account, content);
    nav
}

/// Minutes of games this year, if any were counted.
fn hours_this_year(cx: &Cx) -> Option<u32> {
    let now = year::year_of(&crate::services::local_date())?;
    let kept = Year::load(&year::who(cx.settings.get()), now)?;
    let minutes = kept.games.values().fold(0u32, |sum, m| sum.saturating_add(year::total(m)));
    (minutes > 0).then_some(minutes)
}

fn facts(desk: &Desk) -> Facts {
    let day = &desk.cx.settings.get().pc_watch.day;
    let checked = (!day.is_empty()).then(|| if *day == crate::services::local_date() { "today".to_owned() } else { day.clone() });
    let app_line = match desk.updates.status() {
        Status::NotChecked => "Not checked yet.".to_owned(),
        Status::Checking => "Checking for updates...".to_owned(),
        Status::UpToDate { checked_at } => format!("Checked at {checked_at}."),
        Status::Available(r) => format!("Banada {} is available.", r.version),
        Status::Failed(message) => message.clone(),
    };
    Facts { owner: desk.content.owner().map(str::to_owned), content_line: content::ContentChecks::line(desk.content), app_line, checked }
}

/// The columns: the sections, the chosen one's options, and its card.
fn body(ui: &mut egui::Ui, size: Size, desk: &mut Desk, report: &mut ReportForm, tab: &mut Tab, find: &mut String) {
    let settings = desk.cx.settings.get();
    let has = buddy::has_buddy(settings);
    let name = settings.buddy.name.clone();
    let list = options::all(settings, &facts(desk));
    let searching = !find.trim().is_empty();
    let shown = *tab;
    let side = !searching && !matches!(shown, Tab::Pc | Tab::Credits | Tab::Sound);
    let vast = size.shape == Shape::Vast;

    // The sections' column has a width of its own; the others share the rest.
    let gap = size.px(match size.shape {
        Shape::Vast => 72.0,
        Shape::Usual => 48.0,
        Shape::Narrow | Shape::Tiny => 32.0,
    });
    let nav = size.px(match size.shape {
        Shape::Vast => 340.0,
        Shape::Usual => 290.0,
        Shape::Narrow | Shape::Tiny => 212.0,
    });
    let columns = if side && !size.narrow() { 3 } else { 2 };
    let rest = (ui.available_width() - nav - gap * (columns - 1) as f32).max(1.0);
    let ratio = if vast { 0.95 } else { 0.86 };
    let weights: Vec<f32> = if columns == 3 { vec![nav, rest / (1.0 + ratio), rest * ratio / (1.0 + ratio)] } else { vec![nav, rest] };
    let narrow_row = [(0, nav), (1, rest)];
    let plan = Plan { usual: &weights, vast: &weights, narrow: &[&narrow_row] };

    let mut picked = None;
    pieces::columns(ui, size, "settings", &plan, |ui, column| match column {
        0 => {
            pieces::title(ui, size, "Settings");
            ui.add_space(size.px(12.0) - ui.spacing().item_spacing.y);
            pieces::search(ui, size, find, "Find a setting");
            ui.add_space(size.px(18.0) - ui.spacing().item_spacing.y);
            ui.spacing_mut().item_spacing.y = size.px(4.0);
            for t in Tab::ALL.into_iter().filter(|t| *t != Tab::Buddy || has) {
                let new = t == Tab::Updates && desk.updates.available().is_some();
                if section(ui, size, desk, t, t.name(&name), t == shown && !searching, new) {
                    picked = Some(t);
                }
            }
        }
        1 => {
            ui.spacing_mut().item_spacing.y = 0.0;
            // A new place starts at its top.
            ui.push_id((shown as u8, searching), |ui| {
                if searching {
                    ui.set_max_width(ui.available_width().min(size.px(900.0)));
                    picked = picked.or(results(ui, size, desk, &list, &find.trim().to_lowercase(), &name));
                } else if shown == Tab::Credits {
                    if let Some(read) = super::credits::show(ui, size) {
                        *desk.ask = Some(Ask::Licence(read));
                    }
                } else if shown == Tab::Sound {
                    sound::page(ui, size, desk, &list);
                } else {
                    group(ui, size, desk, &list, shown);
                }
            });
            if side && size.narrow() {
                ui.add_space(size.px(30.0));
                cards::show(ui, size, desk, report, shown);
            }
        }
        _ => cards::show(ui, size, desk, report, shown),
    });
    if let Some(t) = picked {
        *tab = t;
        find.clear();
        ui.ctx().request_repaint();
    }
}

/// One place in the list at the left.
#[allow(clippy::too_many_arguments)]
fn section(ui: &mut egui::Ui, size: Size, desk: &Desk, tab: Tab, name: &str, chosen: bool, new: bool) -> bool {
    let narrow = size.narrow();
    let (high, art, left, apart, units) = if narrow { (49.0, vec2(38.0, 36.0), 7.0, 9.0, 16.5) } else { (62.0, vec2(50.0, 46.0), 11.0, 14.0, 18.0) };
    let art = vec2(size.px(art.x), size.px(art.y));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(high)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
    let painter = ui.painter();
    let color = if chosen {
        pieces::shine(painter, size, rect, 16.0, kit::accent(), (0.42, 16.0), (0.13, 14.0));
        painter.rect_stroke(rect, size.px(16.0), Stroke::new(size.px(2.0).max(1.5), kit::accent()), StrokeKind::Inside);
        kit::accent()
    } else if response.hovered() {
        kit::pal::text()
    } else {
        kit::pal::muted()
    };
    let square = egui::Rect::from_min_size(pos2(rect.left() + size.px(left), rect.center().y - art.y / 2.0), art);
    let picture = |painter: &egui::Painter, what: Sticker| sticker::paint_in(painter, sticker::fitted(square, what, 0.5), what, Default::default());
    match tab {
        Tab::Look => picture(painter, Sticker::IconLook),
        Tab::Open => picture(painter, Sticker::IconOpen),
        Tab::Sound => picture(painter, Sticker::IconSound),
        Tab::Buddy => kit::buddy3d::paint_head(painter, &buddy::of(desk.cx.settings.get()), egui::Rect::from_center_size(square.center(), vec2(art.y, art.y)), 1.0),
        Tab::Friends => picture(painter, Sticker::IconFriends),
        Tab::Pc => picture(painter, Sticker::IconPc),
        Tab::Updates => picture(painter, Sticker::IconUpdates),
        Tab::Help => picture(painter, Sticker::IconHelp),
        Tab::Credits => picture(painter, Sticker::IconCredits),
    }
    let mut right = rect.right() - size.px(14.0);
    if new && !narrow {
        let galley = painter.layout_no_wrap("New".to_owned(), size.font(mono, 14.5), kit::pal::coral());
        let pad = vec2(size.px(9.0), size.px(2.0));
        let tag = egui::Rect::from_min_size(pos2(right - galley.size().x - 2.0 * pad.x, rect.center().y - galley.size().y / 2.0 - pad.y), galley.size() + 2.0 * pad);
        painter.rect_stroke(tag, size.px(8.0), Stroke::new(size.px(1.5).max(1.0), kit::pal::coral()), StrokeKind::Inside);
        painter.galley(tag.min + pad, galley, kit::pal::coral());
        right = tag.left() - size.px(6.0);
    }
    let x = square.right() + size.px(apart);
    let galley = fit::line(painter, (right - x).max(1.0), fit::LEAST_TEXT, size.font(text_strong, units), 0.0, color, name);
    painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    pieces::focus_ring(painter, size, rect, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A section's options, under the names of their groups.
fn group(ui: &mut egui::Ui, size: Size, desk: &mut Desk, list: &[Opt], tab: Tab) {
    let mut last = "";
    for o in list.iter().filter(|o| o.tab == tab) {
        if o.group != last {
            if !last.is_empty() {
                ui.add_space(size.px(32.0));
            }
            last = o.group;
            pieces::label(ui, size, o.group);
            ui.add_space(size.px(6.0));
            // What the switches under here can't do just now.
            if o.group == "What friends see in Banada" {
                let s = desk.cx.settings.get();
                let why = if !buddy::has_buddy(s) {
                    Some("You have no buddy showing yet, so friends see nothing of you for now.")
                } else if s.skip_usage_id {
                    Some("\u{201c}Send Banada's activity log\u{201d} in Help is off, so friends see nothing of you in Banada.")
                } else {
                    None
                };
                if let Some(why) = why {
                    parts::para(ui, size, why, text, 15.5, kit::pal::amber());
                }
            }
        }
        draw::option(ui, size, desk, o);
    }
}

/// The sections with something besides options, and what people would type for it.
const BESIDE: [(Tab, &str, &str); 2] = [
    (Tab::Help, "Report a problem", "report a problem bug broken crash feedback help from the owner"),
    (Tab::Credits, "Credits", "credits licences licenses made by thanks music fonts"),
];

fn beside(find: &str) -> Vec<(Tab, &'static str, &'static str)> {
    BESIDE.into_iter().filter(|(.., words)| find.split_whitespace().all(|w| words.contains(w))).collect()
}

/// Everything that matches, each under its section's name. The section to go
/// to, if one was pressed.
fn results(ui: &mut egui::Ui, size: Size, desk: &mut Desk, list: &[Opt], find: &str, buddy: &str) -> Option<Tab> {
    let tools: Vec<&str> = doors::list(desk).iter().filter(|d| d.found(find)).map(|d| d.name).collect();
    let hits: Vec<&Opt> = list.iter().filter(|o| !matches!(o.id, Id::Doors) && o.found(find, o.tab.name(buddy))).collect();
    let beside = beside(find);
    let n = tools.len() + hits.len() + beside.len();
    if n == 0 {
        pieces::middle(ui, size, "nothing", 520.0, |ui| {
            pieces::nothing(ui, size, Sticker::IconCheck, "Nothing by that name", "Try another word, like \u{201c}sound\u{201d}, \u{201c}friends\u{201d} or \u{201c}size\u{201d}.");
        });
        return None;
    }
    pieces::label(ui, size, &format!("{n} found"));
    ui.add_space(size.px(6.0));
    let mut go = None;
    let section = |ui: &mut egui::Ui, tab: Tab| {
        let name = tab.name(buddy);
        ui.add_space(size.px(8.0));
        let galley = ui.painter().layout_no_wrap(name.to_owned(), size.font(mono, 14.5), kit::accent());
        let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, size.px(30.0)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Go to {name}")));
        let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        if response.hovered() {
            ui.painter().hline(rect.x_range(), at.y + galley.size().y, Stroke::new(1.0, kit::accent()));
        }
        ui.painter().galley(at, galley, kit::accent());
        pieces::focus_ring(ui.painter(), size, rect, &response);
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked().then_some(tab)
    };
    for (tab, title, _) in beside {
        ui.push_id(("found-beside", title), |ui| {
            go = go.or(section(ui, tab));
            if Press::new(title).quiet().show(ui, size) {
                go = Some(tab);
            }
        });
    }
    for (i, name) in tools.iter().enumerate() {
        ui.push_id(("found-tool", i), |ui| {
            go = go.or(section(ui, Tab::Pc));
            doors::doors(ui, size, desk, Some(name));
        });
    }
    for (i, o) in hits.into_iter().enumerate() {
        ui.push_id(("found", i), |ui| {
            go = go.or(section(ui, o.tab));
            draw::option(ui, size, desk, o);
        });
    }
    go
}

/// The question over the page, if there is one.
fn asks(ui: &mut egui::Ui, cx: &mut Cx, state: &mut State, account: &mut Account, content: &ContentChecks) {
    let Some(ask) = state.ask else { return };
    let size = Size::at(ui);
    let name = cx.settings.get().buddy.name.clone();
    let accent = kit::accent();
    let words = |ui: &mut egui::Ui, what: &str| drop(parts::para(ui, size, what, text, 17.0, kit::pal::text()));
    let okay = |ui: &mut egui::Ui, label: &str| Press::new(label).show(ui, size);
    // Done with when true.
    let (done, close) = match ask {
        Ask::Useful => pieces::ask(ui, size, "useful", accent, "Just the useful stuff?", |ui| {
            words(ui, &format!("{name} and the games go away, and Banada keeps mods, Minecraft, files and movies. {name} is kept just as it is, and you can bring it back here."));
            ui.horizontal_wrapped(|ui| {
                if Press::new("Switch to it").show(ui, size) {
                    cx.settings.update(|s| (s.just_useful, s.offer_declined) = (true, true));
                    return true;
                }
                Press::new("Stay").quiet().show(ui, size)
            })
            .inner
        }),
        Ask::SignOut => pieces::ask(ui, size, "signout", accent, "Sign out of Banada?", |ui| {
            words(ui, "Your buddy, your friends, Request help and Send files go with your account. Packs and updates still work.");
            ui.horizontal_wrapped(|ui| {
                if Press::new("Sign out").show(ui, size) {
                    account.sign_out(cx.settings);
                    return true;
                }
                Press::new("Stay signed in").quiet().show(ui, size)
            })
            .inner
        }),
        Ask::Sent => pieces::ask(ui, size, "sent", accent, "Everything that's sent", |ui| {
            for paragraph in sent(sign_in::offered(cx.settings.get())) {
                words(ui, &paragraph);
            }
            okay(ui, "Okay")
        }),
        Ask::WithNote => pieces::ask(ui, size, "with-note", accent, "What goes with your note", |ui| {
            words(ui, report::WITH_NOTE);
            if let Some(owner) = content.owner() {
                words(ui, &format!("It goes to {owner}."));
            }
            okay(ui, "Okay")
        }),
        Ask::Licence(read) => {
            let (title, licence) = read.words();
            pieces::ask(ui, size, "licence", accent, title, |ui| {
                // Long ones: Close stays in sight under them.
                let most = (ui.ctx().content_rect().height() - size.px(330.0)).max(size.px(150.0));
                parts::long(ui, size, licence, most);
                okay(ui, "Close")
            })
        }
        Ask::GoHelp => (true, false),
    };
    if done || close {
        state.ask = None;
        ui.ctx().request_repaint();
    }
}

/// What Banada tells its own site, in full. `accounts`: signing in is offered.
fn sent(accounts: bool) -> [String; 4] {
    let accounts = if accounts {
        "If you sign in with Discord, the site keeps your Discord name, picture and number, which of your PCs are yours, \
         and your buddy, and your Minecraft name if you save one. "
    } else {
        ""
    };
    [
        "Banada sends a random code with each request to its own site, along with its version. The code is made on this PC \
         and says nothing about you. The person who runs the server uses it to let this PC get packs, so if they ask, send \
         them this PC's code. Like any website, the site also notes the internet address each request comes from."
            .to_owned(),
        "If an install fails, Banada adds what Check my PC finds, so they can help. Banada also sends them its activity log \
         (what it did, what was slow or broke), without paths, file names you send, messages or passwords."
            .to_owned(),
        format!(
            "{accounts}Friends on the same server see your buddy, your first name, whether Banada is running, and whether you \
             are installing or updating a pack, playing it or getting help. Turn off \u{201c}Send Banada's activity log\u{201d} \
             to stay out of that, or use Appear offline under Friends."
        ),
        "Nothing about your town goes to Banada. If you set one for the village's weather, the town you type and then its \
         place to about 10 km go to Open-Meteo, which also sees your internet address."
            .to_owned(),
    ]
}

#[cfg(test)]
mod tests;
