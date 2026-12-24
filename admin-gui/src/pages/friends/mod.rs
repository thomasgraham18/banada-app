//! Friends: who they are, what they sent, the games and who gets in.
//!
//! The tabs only draw: what is pressed comes back as an `Act`, done afterwards
//! in `acts`, by the same functions the old pages called.

use banada_admin::{
    access::Access,
    accounts::Accounts,
    block::Blocked,
    community::Community,
    usage,
};
use banada_core::buddy::{Card, Picks};
use banada_ui::{
    panes::{self, Page, Place},
    sticker::Sticker,
};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};

use crate::app::App;

mod acts;
mod door;
mod everyone;
mod files;
mod friend;
mod games;
mod hours;
mod inbox;
mod likely;
mod logs;
mod open_for;
mod people;
mod pops;

pub(crate) use acts::Act;
pub use people::{Data, Filter, Key, Person};
pub use pops::Pop;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum FriendsTab {
    #[default]
    Everyone,
    Inbox,
    Games,
    Door,
}

impl FriendsTab {
    pub const ALL: [FriendsTab; 4] = [FriendsTab::Everyone, FriendsTab::Inbox, FriendsTab::Games, FriendsTab::Door];
}

/// What the page is showing and asking.
#[derive(Default)]
pub struct FriendsUi {
    /// Each friend's buddy card, read with the usage log.
    pub looks: BTreeMap<String, Card>,
    search: String,
    filter: Filter,
    /// The person opened.
    selected: Option<Key>,
    pop: Option<Pop>,
    /// A name being typed, for whom.
    name: Option<(Key, String)>,
    minecraft: Option<(Key, String)>,
    /// A PC's code being typed.
    code: String,
    /// The waiting item opened in the Inbox.
    item: Option<String>,
    /// The batch of files shown one by one.
    batch: Option<String>,
    /// The opened person's time on the owner's Minecraft server.
    hours: hours::Hours,
    log: logs::State,
    /// The closed message being edited, and the one on disk it started from.
    message: String,
    message_from: Option<String>,
    save_message: bool,
    /// A change to the games made while drawing the list beside them.
    next_games: Option<banada_admin::open_games::Choice>,
}

/// What every tab reads, owned, so that the page can change `app` afterwards.
struct Snapshot {
    accounts: Accounts,
    community: Community,
    access: Access,
    blocked: Blocked,
    owners: BTreeSet<String>,
    helping: BTreeSet<String>,
    picks: Picks,
}

impl Snapshot {
    fn of(app: &App) -> Snapshot {
        Snapshot {
            accounts: app.accounts.all.clone(),
            community: app.accounts.community.data.clone(),
            // Shown as closed with nobody approved when the file couldn't be
            // read, which is also how the server treats it.
            access: app.access.clone().unwrap_or(Access { on: true, ..Access::default() }),
            blocked: app.blocked.clone().unwrap_or_default(),
            owners: app.owner.owner().and_then(Result::ok).map(|o| o.pcs.clone()).unwrap_or_default(),
            helping: app.help.requests().iter().map(|r| r.0.id.clone()).collect(),
            picks: app.site.as_ref().map(|s| s.saved.buddies.clone()).unwrap_or_default(),
        }
    }

    fn data<'a>(&'a self, app: &'a App) -> Data<'a> {
        Data {
            friends: app.usage.as_deref().unwrap_or(&[]),
            accounts: &self.accounts,
            community: &self.community,
            access: &self.access,
            blocked: &self.blocked,
            owners: &self.owners,
            known: &app.known_pcs,
            helping: &self.helping,
            looks: &app.friends.looks,
            picks: &self.picks,
            now: usage::now_secs(),
        }
    }
}

/// Everybody waiting to be let in, as the tabs count and list them.
pub fn waiting(app: &App) -> Vec<Person> {
    Snapshot::of(app).data(app).waiting()
}

/// Let somebody waiting in: their account, or the PCs they asked with.
pub(crate) fn let_in(person: &Person) -> Act {
    match &person.key {
        Key::Account(id) => Act::Person(crate::accounts_card::Action::Approve(id.clone())),
        Key::Member(_) | Key::Pc(_) => Act::LetInPcs(person.asking.clone()),
    }
}

/// Read what isn't read yet.
fn read(app: &mut App) {
    if app.usage.is_none() {
        app.owner.forget();
        crate::usage_page::load(app);
    }
    if app.site.is_none() {
        app.site = Some(crate::server_page::SiteUi::load(app));
    }
    if let Some((root, site)) = app.ws.as_ref().map(|ws| (ws.root.clone(), ws.site())) {
        crate::owner_card::load(app, &root, &site);
        crate::signin_card::load(app, &root);
        // Both of these offer the server's roles.
        if matches!(app.friends_tab, FriendsTab::Games | FriendsTab::Door) {
            let _ = crate::signin_card::server_roles(&mut app.signin, &root, &app.egui);
        }
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    read(app);
    let mut acts = Vec::new();
    // Taken out while drawing, so that the rest of the app can be read beside it.
    let mut state = std::mem::take(&mut app.friends);
    let looks = std::mem::take(&mut state.looks);
    app.friends.looks = looks;
    // "Open their card", from Today or the Inbox: an install id.
    let focus = app.usage_focus.take();
    // Typed words stay until the saved ones change.
    let saved = app.owner.message().clone();
    if state.message_from.as_ref() != Some(&saved) {
        state.message = saved.clone();
        state.message_from = Some(saved);
    }
    let inbox_tab = (app.friends_tab == FriendsTab::Inbox).then(|| inbox::open(app));
    let mut drafts = std::mem::take(&mut app.inbox.drafts);
    let snapshot = Snapshot::of(app);
    {
        let data = snapshot.data(app);
        let people = data.people();
        if let Some(id) = focus {
            if let Some(p) = people.iter().find(|p| p.pcs.contains(&id)) {
                state.selected = Some(p.key.clone());
                state.filter = Filter::All;
                state.search.clear();
            }
        }
        match app.friends_tab {
            FriendsTab::Everyone => everyone::draw(app, ui, &mut state, &data, &people, &mut acts),
            FriendsTab::Inbox => {
                let tab = inbox_tab.unwrap_or(crate::inbox_page::Tab::Needs);
                inbox::draw(app, ui, tab, &mut state, &mut drafts, &data, &people, &mut acts);
            }
            FriendsTab::Games => games::draw(app, ui, &mut state, &data, &mut acts),
            FriendsTab::Door => door::draw(app, ui, &mut state, &data, &people, &mut acts),
        }
        pops::show(app, ui.ctx(), &mut state, &data, &people, &mut acts);
    }
    app.inbox.drafts = drafts;
    if let Some(choice) = state.next_games.take() {
        acts.push(Act::Games(choice));
    }
    let message = state.message.clone();
    let save = std::mem::take(&mut state.save_message);
    state.looks = std::mem::take(&mut app.friends.looks);
    app.friends = state;
    // Closing saves the message first, as the old button did.
    if save || acts.iter().any(|a| matches!(a, Act::Door(s) if s.contains(&open_for::Step::Close))) {
        *app.owner.message() = message;
    }
    if save {
        acts.push(Act::Owner(crate::owner_card::Press::SaveMessage));
    }
    for act in acts {
        acts::run(app, ui.ctx(), act);
    }
    if let Some((words, bad)) = app.status.take() {
        app.toast.say(words, bad);
    }
}

/// The tabs, with the page's actions at the right.
pub fn bar(app: &App, ui: &mut egui::Ui, p: Page, acts: &mut Vec<Act>, actions: impl FnOnce(&mut egui::Ui, &mut Vec<Act>)) {
    let inbox = app.help.len() + app.inbox.open_items() + usize::from(app.inbox.files.unseen());
    let places = [
        Place::new("Everyone", Sticker::LongTable).count(waiting(app).len()),
        Place::new("Inbox", Sticker::Mailbox).count(inbox),
        Place::new("Games", Sticker::Igloo21),
        Place::new("Who gets in", Sticker::Gate),
    ];
    let chosen = app.friends_tab as usize;
    let mut picked = None;
    panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| {
        if let Some(busy) = &app.busy {
            panes::st(ui, p.k, panes::AM, app.progress.as_deref().unwrap_or(busy));
        }
        actions(ui, acts);
    });
    if let Some(i) = picked {
        acts.push(Act::Tab(FriendsTab::ALL[i]));
    }
}
