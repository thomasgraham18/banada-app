//! The simple Banada: what somebody without a buddy gets (and who asked for
//! just the useful stuff). One scene with the Minecraft sign and its button
//! (`home`), the other useful things behind four pictures, and Mr. Walrus with
//! somebody stuck in the ice. Saying yes is today's first meeting, then the
//! lights come on (`reveal`).

mod home;
mod layout;
mod reveal;
#[cfg(test)]
mod tests;
pub mod words;

use banada_ui::{self as kit, space, text, text_strong};
use eframe::egui::{self, Margin, RichText};

use super::{activity, buddy, check_page, hours_page, settings_page, space_page, App, Nav, Page};
use crate::{
    features::{Cx, GameServer, Sign, SignState},
    services::{
        account::Step,
        background,
        notify::Level,
        settings::{Settings, SettingsStore},
    },
};

/// Does this person get the simple Banada? Somebody with no buddy who never
/// asked for one and never had one (a reset hatches as it always did), or who
/// put theirs away.
pub fn simple(s: &Settings) -> bool {
    let had_one = !s.buddy.residents.is_empty() || s.buddy.gradual == Some(false);
    s.just_useful || s.buddy.name.is_empty() && !s.wants_buddy && !had_one
}

/// Settings' and Mr. Walrus's "Bring {name} back": the same buddy, no new ice.
pub fn bring_back(settings: &mut SettingsStore) {
    settings.update(|s| (s.just_useful, s.wants_buddy, s.reveal_due) = (false, false, true));
}

/// What the simple Banada keeps between frames.
pub(super) struct Simple {
    /// "Start the game when it's done".
    start_after: bool,
    /// Mr. Walrus's offer is up, in the middle of the first download.
    offer: bool,
    /// Or because he was asked about the ice.
    asked: bool,
    /// Something is installed already, so a download isn't the first one.
    had_pack: bool,
    pub(super) reveal: reveal::Reveal,
    /// UI-testing builds: `do sign`'s made-up sign.
    #[cfg(feature = "ui-testing")]
    pub fake: Option<SignState>,
}

impl Default for Simple {
    fn default() -> Self {
        Simple {
            start_after: true,
            offer: false,
            asked: false,
            had_pack: false,
            reveal: Default::default(),
            #[cfg(feature = "ui-testing")]
            fake: None,
        }
    }
}

/// The pages behind one picture, in the order of the switch between them.
fn places(ids: &[&str]) -> [Vec<Page>; 4] {
    let feature = |id: &str| ids.iter().position(|i| *i == id).map(Page::Feature);
    let pages = |all: &[Option<Page>]| all.iter().copied().flatten().collect::<Vec<_>>();
    let disk = (!crate::services::pretend::on()).then_some(Page::Space);
    [
        pages(&[feature("mods"), feature("minecraft")]),
        pages(&[feature("downloads"), feature("send")]),
        pages(&[
            Some(Page::CheckPc),
            feature("winutil"),
            disk,
            Some(Page::Hours),
        ]),
        pages(&[feature("requests")]),
    ]
}

/// Has the person been let in? Nobody has to be until signing in is set up.
fn let_in(s: &Settings) -> bool {
    !s.sign_in_ready || s.account.as_ref().is_some_and(|a| a.approved)
}

/// What the big button has to wait for, if anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open,
    /// Not signed in: a press asks Discord.
    SignIn,
    /// Signed in, waiting for the owner's yes.
    Owner,
}

/// What is installed already can always be played.
fn gate(s: &Settings, state: Option<&SignState>) -> Gate {
    let have = matches!(
        state,
        Some(SignState::Ready | SignState::Update | SignState::Working { .. })
    );
    match &s.account {
        _ if have || let_in(s) => Gate::Open,
        Some(_) => Gate::Owner,
        None => Gate::SignIn,
    }
}

impl App {
    /// The pack on the sign, and which feature's it is.
    fn sign(&self) -> Option<(usize, Sign)> {
        #[cfg(feature = "ui-testing")]
        if let Some(state) = self.simple.fake.clone() {
            let i = self.features.iter().position(|f| f.id() == "minecraft")?;
            return Some((
                i,
                Sign {
                    entry_id: "made-up".into(),
                    state,
                },
            ));
        }
        self.features
            .iter()
            .enumerate()
            .find_map(|(i, f)| f.sign().map(|s| (i, s)))
    }

    /// Lights to be seen, over everything else.
    pub(super) fn reveal_waits(&self) -> bool {
        let settings = self.settings.get();
        settings.reveal_due
            && buddy::has_buddy(settings)
            && !self.buddy.has_the_window(&self.settings)
    }

    fn press_sign(&mut self, i: usize, start: bool, ctx: &egui::Context) {
        #[cfg(feature = "ui-testing")]
        if self.simple.fake.is_some() {
            self.simple.fake = Some(SignState::Working {
                share: Some(0.0),
                left: None,
                words: "Getting it ready".into(),
            });
            return;
        }
        let App {
            features,
            tasks,
            notes,
            settings,
            ..
        } = self;
        features[i].press_sign(
            start,
            &mut Cx {
                tasks,
                notes,
                settings,
                egui: ctx,
            },
        );
    }

    fn start_after(&mut self, start: bool) {
        self.simple.start_after = start;
        for feature in &mut self.features {
            feature.start_after(start);
        }
    }

    /// Every frame, also from the tray: a press that waited for a yes goes by
    /// itself, and the offer comes with the first download.
    pub(super) fn poll_simple(&mut self, ctx: &egui::Context) {
        let sign = self.sign();
        let state = sign.as_ref().map(|(_, s)| &s.state);
        let settings = self.settings.get();
        let is_simple = simple(settings);
        // Waiting for the owner's yes: ask, so it goes on by itself.
        if is_simple
            && !settings.just_useful
            && settings.sign_in_ready
            && settings.account.as_ref().is_some_and(|a| !a.approved)
        {
            let wait = self.account.wait_for_yes(&mut self.settings, ctx);
            ctx.request_repaint_after(wait);
        }
        let settings = self.settings.get();
        if settings.press_pending {
            if let_in(settings) {
                if let (
                    Some((i, _)),
                    Some(
                        SignState::Install
                        | SignState::Update
                        | SignState::Ready
                        | SignState::Failed(_),
                    ),
                ) = (&sign, state)
                {
                    // Not into a game while they are with the ice.
                    let start = is_simple && self.simple.start_after;
                    self.settings.update(|s| s.press_pending = false);
                    if self.hidden && self.settings.get().account.is_some() {
                        let body = "You're let in. Minecraft is on its way.";
                        background::pop_up(self.settings.get(), "You're in", body, &self.show, ctx);
                        self.notes.push(Level::Success, "You're in", body);
                    }
                    self.press_sign(*i, start, ctx);
                }
            } else if settings.account.is_none() && self.account.step() == Step::Idle {
                // Signing in was stopped or failed: nothing is owed.
                self.settings.update(|s| s.press_pending = false);
            }
        }
        match state {
            Some(SignState::Ready | SignState::Update) => self.simple.had_pack = true,
            Some(SignState::Working { .. }) => {
                let settings = self.settings.get();
                if is_simple
                    && !settings.just_useful
                    && !settings.offer_made
                    && !self.simple.had_pack
                {
                    self.simple.offer = true;
                    self.settings.update(|s| s.offer_made = true);
                }
                return;
            }
            _ => {}
        }
        self.simple.offer = false;
    }

    /// The whole window of the simple Banada, under the title bar.
    pub(super) fn simple_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let owner = self.owner();
        self.close_blocked_banner(ui);
        self.help.show(ui, &owner, &mut self.notes);
        self.update_banner(ui);
        ui.painter()
            .rect_filled(ui.available_rect_before_wrap(), 0, kit::look().ground);
        let ids: Vec<&str> = self.features.iter().map(|f| f.id()).collect();
        let places = places(&ids);
        let page = self.page;
        // Minecraft's page is also where the sign's questions are asked.
        let group = places.iter().find(|p| p.contains(&page));
        match page {
            Page::Settings | Page::Activity => {
                self.simple_page(ui, &[Page::Settings, Page::Activity])
            }
            _ => match group {
                Some(group) => self.simple_page(ui, group),
                None => {
                    // A buddy's page that was open last: not here.
                    self.page = Page::Home;
                    self.simple_home(ui, &places);
                }
            },
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && self.page != Page::Home
            && !egui::Popup::is_any_open(&ctx)
        {
            self.go(Page::Home);
        }
        kit::window::resize_edges(ui);
    }

    fn simple_home(&mut self, ui: &mut egui::Ui, places: &[Vec<Page>; 4]) {
        let ctx = ui.ctx().clone();
        let sign = self.sign();
        let settings = self.settings.get();
        let state = sign.as_ref().map(|(_, s)| s.state.clone());
        let server = sign
            .as_ref()
            .and_then(|(i, _)| self.features[*i].game_server());
        #[cfg(feature = "ui-testing")]
        let server = server.or(self
            .simple
            .fake
            .as_ref()
            .map(|_| GameServer::Awake { players: 3 }));
        let moves = self.buddy.moves();
        let working = matches!(state, Some(SignState::Working { .. }));
        let friend = if settings.just_useful && !settings.buddy.name.is_empty() {
            home::Walrus::Away(settings.buddy.name.clone())
        } else if self.simple.offer || self.simple.asked {
            let left = match &state {
                Some(SignState::Working { left, .. }) => *left,
                _ => None,
            };
            let said = if self.simple.offer {
                words::downloading(left)
            } else {
                words::PRESSED.to_owned()
            };
            home::Walrus::Offer {
                said,
                carries_on: working,
            }
        } else if settings.offer_declined {
            home::Walrus::Quiet
        } else {
            home::Walrus::Greets
        };
        let view = home::View {
            gate: gate(settings, state.as_ref()),
            state,
            server: server.map(|s| match s {
                GameServer::Asleep => None,
                GameServer::Awake { players } => Some(players),
            }),
            offline: self.content.offline(),
            in_browser: self.account.step() != Step::Idle,
            problem: self.account.problem().map(str::to_owned),
            owner: self.owner(),
            start_after: self.simple.start_after,
            walrus: friend,
            movies: !places[3].is_empty(),
            moves,
        };
        let shown = home::show(ui, &view);
        let owner = self.owner();
        self.help
            .popup_from(&shown.help, &owner, egui::RectAlign::BOTTOM_END);
        let Some(action) = shown.action else { return };
        ctx.request_repaint();
        match action {
            home::Action::Press => match view.gate {
                // The same press that asks opens the browser.
                Gate::SignIn => {
                    self.settings.update(|s| s.press_pending = true);
                    self.account.sign_in(&ctx);
                }
                Gate::Owner => {}
                Gate::Open => match sign {
                    Some((i, s)) if s.state == SignState::Asks => self.go(Page::Feature(i)),
                    Some((i, _)) => self.press_sign(i, self.simple.start_after, &ctx),
                    None => {
                        if let Some(&page) = places[0].last() {
                            self.go(page);
                        }
                    }
                },
            },
            home::Action::CancelSignIn => {
                self.account.cancel();
                self.settings.update(|s| s.press_pending = false);
            }
            home::Action::StartAfter(on) => self.start_after(on),
            home::Action::Open(n) => {
                if let Some(&page) = places[n].first() {
                    self.go(page);
                }
            }
            home::Action::Settings => self.go(Page::Settings),
            home::Action::WhoIsIt => self.simple.asked = true,
            home::Action::NotNow => {
                (self.simple.offer, self.simple.asked) = (false, false);
                self.settings.update(|s| s.offer_declined = true);
            }
            home::Action::Crack => {
                (self.simple.offer, self.simple.asked) = (false, false);
                // The game must not jump in front of the ice.
                self.start_after(false);
                self.settings.update(|s| {
                    (s.wants_buddy, s.door_later, s.reveal_due) = (true, false, true);
                });
                self.simple.reveal = Default::default();
            }
            home::Action::BringBack => {
                self.simple.reveal = Default::default();
                bring_back(&mut self.settings);
            }
        }
    }

    /// A page opened from a picture (or Settings): "Back", and the switch
    /// between the picture's pages when there are several.
    fn simple_page(&mut self, ui: &mut egui::Ui, group: &[Page]) {
        let ctx = ui.ctx().clone();
        let page = self.page;
        let labels: Vec<String> = group
            .iter()
            .map(|p| match p {
                // "WinUtil" says nothing to somebody who only came for Minecraft.
                Page::Feature(i) if self.features[*i].id() == "winutil" => {
                    "Apps & tweaks".to_owned()
                }
                Page::Feature(i) => self.features[*i].title().to_owned(),
                Page::Hours => "Game hours".to_owned(),
                Page::CheckPc => "Check my PC".to_owned(),
                Page::Space => "Disk space".to_owned(),
                Page::Activity => "Activity".to_owned(),
                _ => "Settings".to_owned(),
            })
            .collect();
        let message = self
            .content
            .message()
            .filter(|_| page == Page::Settings)
            .map(str::to_owned);
        let owner = self.owner();
        let mut go = None;
        egui::Panel::top("simple-bar")
            .frame(
                egui::Frame::new().inner_margin(Margin::symmetric(space::L as i8, space::S as i8)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = layout::LEAST_PRESS;
                    if kit::secondary_button(ui, "Back", true) {
                        go = Some(Page::Home);
                    }
                    if group.len() > 1 {
                        ui.add_space(space::M);
                        let chosen = group.iter().position(|p| *p == page).unwrap_or(0);
                        for (n, label) in labels.iter().enumerate() {
                            if ui
                                .selectable_label(
                                    n == chosen,
                                    RichText::new(label).font(text_strong(15.0)),
                                )
                                .clicked()
                            {
                                go = Some(group[n]);
                            }
                        }
                    }
                });
                if let Some(message) = &message {
                    ui.label(
                        RichText::new(format!("From {owner}: {message}"))
                            .font(text(15.0))
                            .color(kit::pal::warm_white()),
                    );
                }
            });
        let mut nav = None;
        {
            let desk_away = self.desk_buddy.away();
            let App {
                features,
                tasks,
                notes,
                settings,
                updates,
                content,
                report,
                settings_tab,
                pc_check,
                disk_space,
                hours,
                account,
                past_help,
                ..
            } = self;
            let mut cx = Cx {
                tasks,
                notes,
                settings,
                egui: &ctx,
            };
            match page {
                Page::Feature(i) => {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new())
                        .show(ui, |ui| features[i].ui(ui, &mut cx));
                }
                Page::CheckPc => {
                    nav = check_page::show(ui, pc_check, |ui| {
                        settings_page::report_card(ui, report, updates, content)
                    })
                }
                Page::Space => {
                    space_page::show(ui, disk_space, cx.settings.get().prism_exe.clone())
                }
                Page::Hours => {
                    hours_page::show(ui, hours, cx.settings, false, None);
                }
                Page::Activity => {
                    let repaint = ctx.clone();
                    past_help.look(move || repaint.request_repaint());
                    activity::show(
                        ui,
                        &mut cx,
                        past_help.sessions(),
                        content.owner().unwrap_or("the owner"),
                    );
                }
                _ => {
                    nav = settings_page::show(
                        ui,
                        &mut cx,
                        None,
                        settings_tab,
                        updates,
                        content,
                        report,
                        account,
                        desk_away,
                    )
                }
            }
        }
        match nav {
            Some(Nav::Go(to)) => go = Some(to),
            Some(Nav::CheckContent) => {
                let repaint = ctx.clone();
                self.content.check_now(move || repaint.request_repaint());
            }
            _ => {}
        }
        if let Some(to) = go {
            self.go(to);
            ctx.request_repaint();
        }
    }
}
