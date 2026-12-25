//! The player card over whatever page is shown: your own buddy's or a
//! friend's, opened with `lineup::ask_card` from anywhere. Your own has the
//! buttons for what only you can do with it under the card.

use std::time::Instant;

use banada_core::{buddy::Standing, song::Song};
use banada_ui::{self as kit, sprite::Play};

use super::{
    lineup::{self, Place, You},
    met, page::Tab, profile, talk, unlocks::Opened, BuddyUi,
};
use crate::{
    games::{self, visits},
    services::{friends::Friends, settings::SettingsStore},
    shell::{Nav, Page},
};
use eframe::egui;

/// Where the card reads from.
pub(in crate::shell) struct Around<'a> {
    pub friends: &'a Friends,
    pub igloo: &'a games::save::IglooSave,
    /// Who publishes, for what your buddy says.
    pub owner: &'a str,
    /// What plays here, for your own card.
    pub song: Option<Song>,
}

impl BuddyUi {
    /// Draw the card if one is asked for, and do what is pressed on it.
    pub(in crate::shell) fn card_over(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, around: &Around) -> Option<Nav> {
        let ctx = ui.ctx().clone();
        let open = lineup::asked_card(&ctx);
        self.listen(settings, around.owner, open.as_deref() == Some(""));
        // "How we met" stands on its own once its button closed the card.
        if self.how_we_met {
            let save = &settings.get().buddy;
            match save.met.as_ref().and_then(|m| m.answers) {
                Some(answers) => self.how_we_met = met::window(&ctx, &save.name, &answers),
                None => self.how_we_met = false,
            }
        }
        let key = open?;
        let (friends, igloo) = (around.friends, around.igloo);
        let now = crate::shell::now_secs();
        let wake = ctx.clone();
        let you = lineup::you(settings.get(), igloo, friends.rides(), || crate::services::pc::card(move || wake.request_repaint()), around.song.clone(), now);
        let talk = self.talk.clone();
        let crowns = (friends.crown(), friends.tusk(), friends.night_crown());
        let places = lineup::people(you.as_ref(), friends.others(), &igloo.village, friends.site(), crowns, &talk, now);
        let Some(at) = places.iter().position(|p| p.key == key) else {
            lineup::close_card(&ctx);
            return None;
        };
        let people: Vec<(Option<Standing>, u32)> = places.iter().map(|p| (p.standing, p.card.best)).collect();
        let tags = profile::best_in_group(&people, at);
        let place = &places[at];
        let moves = self.moves();
        if key.is_empty() {
            return self.own_card(ui, settings, around, place, you.as_ref(), &tags, moves);
        }
        let outing_name = settings.get().buddy.name.clone();
        let how = |key: &str| friends.outing(key);
        let outing = lineup::Outing {
            name: &outing_name,
            hidden: settings.get().appear_offline,
            how: &how,
            shells: igloo.shells.up_to_u32(),
            treats_left: visits::treats_left(igloo, now),
        };
        let data = profile::CardData::of(place, None, &tags);
        let foot = profile::Foot::Friend(profile::SendFoot::of(&outing, place.key, place.treats));
        let (keep, pressed) = profile::card(&ctx, &data, &foot, moves, None, &mut |_, _| false);
        if !keep {
            lineup::close_card(&ctx);
        }
        match pressed {
            Some(profile::Pressed::Send(treat)) => Some(Nav::SendVisit(key, treat)),
            _ => None,
        }
    }

    /// While your card is open the buddy is awake and listens.
    fn listen(&mut self, settings: &mut SettingsStore, owner: &str, open: bool) {
        let was = std::mem::replace(&mut self.chatting, open);
        if open && !was {
            self.voice.answered();
            // Woken up: it has something to say.
            let silent = !settings.get().buddy_may_chat() || self.voice.speaking();
            if talk::calm(self.mood) && !silent {
                self.talk(settings, owner, |scene, m, dice| talk::speak(false, scene, m, dice));
            }
        }
        if was && !open {
            self.rename = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn own_card(&mut self, ui: &mut egui::Ui, settings: &mut SettingsStore, around: &Around, place: &Place, you: Option<&You>, tags: &[&'static str], moves: bool) -> Option<Nav> {
        let ctx = ui.ctx().clone();
        let save = settings.get().buddy.clone();
        let opened = Opened::of(&save);
        let mut data = profile::CardData::of(place, you, tags);
        // Levels show once they have thawed.
        let foot = if opened.has(Page::Levels) {
            let species = data.dressed.buddy.species;
            profile::Foot::Own(profile::OwnFoot::of(around.igloo, species))
        } else {
            data.standing = None;
            profile::Foot::None
        };
        let has_foot = matches!(foot, profile::Foot::Own(_));
        let met = save.met.as_ref().is_some_and(|m| m.answers.is_some());
        let said = self.voice.saying(Instant::now(), true).map(str::to_owned);
        let (mut tab, mut close, mut rename) = (None, false, false);
        let (keep, pressed) = profile::card(&ctx, &data, &foot, moves, said.as_deref(), &mut |ui, extra| {
            match extra {
                profile::Extra::Over(over) => {
                    if self.renaming() {
                        profile::rename_over(ui, over, self, settings);
                    }
                }
                profile::Extra::Row(shape) => {
                    if kit::small_button(ui, "Pet", true) {
                        self.pet(settings, around.owner);
                        profile::play(ui.ctx(), Play::Happy);
                    }
                    let quiet = save.memories.quiet;
                    if kit::small_button(ui, if quiet { "You can talk" } else { "Shh" }, true) {
                        self.hush(!quiet, settings, around.owner);
                    }
                    // Only a standing card with a foot has Rename on it.
                    if !(has_foot && shape == profile::Shape::Standing) {
                        rename |= kit::small_button(ui, "Change name", true);
                    }
                    if kit::small_button(ui, "Hats", true) {
                        tab = Some(Tab::Collection);
                        close = true;
                    }
                    if met && kit::small_button(ui, "How we met", true) {
                        self.how_we_met = true;
                        close = true;
                    }
                    if kit::small_button(ui, "All about", true) {
                        tab = Some(Tab::Today);
                        close = true;
                    }
                }
            }
            close
        });
        let mut go = tab.map(Nav::BuddyTab);
        match pressed {
            Some(profile::Pressed::Rename) => rename = true,
            Some(profile::Pressed::LevelUp) => go = Some(Nav::LevelUp(1)),
            Some(profile::Pressed::BuyMost) => {
                if let profile::Foot::Own(own) = &foot {
                    go = Some(Nav::LevelUp(own.most));
                }
            }
            Some(profile::Pressed::Levels) => {
                go = Some(Nav::Go(Page::Levels));
                lineup::close_card(&ctx);
            }
            _ => {}
        }
        if rename {
            self.open_rename(&save.name);
            ctx.request_repaint();
        }
        if !keep {
            lineup::close_card(&ctx);
        }
        go
    }
}
