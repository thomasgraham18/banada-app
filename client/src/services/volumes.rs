//! What each kind of sound may do: its own volume and its own mute, for the
//! Sound section of the settings. Over all of them lies the volume of the whole
//! app (`sound::set_volume`).
//!
//! Until 1.0 cards, chips, buttons, bricks and Plinko shared one volume, and
//! the switches of the village and of the igloo stood in for mute: `carry_over`
//! gives each kind what it had, so that nobody hears a change.

use super::{card_sounds::USUAL_NOTCH, settings::Settings};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Music,
    Voices,
    Cards,
    /// Chips and shells, and the count of a win.
    Chips,
    /// The village and the igloo.
    Fire,
    /// Plinko, Brick by Brick, and the island's blocks.
    Games,
    Buttons,
    /// Windows plays those: they can only be muted.
    Popups,
}

impl Kind {
    /// As they stand in the settings: down the left, then down the right.
    pub const ALL: [Kind; 8] = [Kind::Music, Kind::Voices, Kind::Cards, Kind::Chips, Kind::Fire, Kind::Games, Kind::Buttons, Kind::Popups];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Music => "Music",
            Kind::Voices => "Voices",
            Kind::Cards => "Cards",
            Kind::Chips => "Chips",
            Kind::Fire => "Fire and wind",
            Kind::Games => "Plinko and bricks",
            Kind::Buttons => "Buttons",
            Kind::Popups => "Windows pop-ups",
        }
    }
}

impl Settings {
    pub fn muted(&self, kind: Kind) -> bool {
        match kind {
            Kind::Music => self.mute_music,
            Kind::Voices => self.skip_voices,
            Kind::Cards => self.skip_card_sounds,
            Kind::Chips => self.skip_chip_sounds,
            Kind::Fire => self.mute_fire,
            Kind::Games => self.skip_game_sounds,
            Kind::Buttons => self.skip_clicks,
            Kind::Popups => self.mute_popups,
        }
    }

    pub fn set_muted(&mut self, kind: Kind, to: bool) {
        match kind {
            Kind::Music => self.mute_music = to,
            Kind::Voices => self.skip_voices = to,
            Kind::Cards => self.skip_card_sounds = to,
            Kind::Chips => self.skip_chip_sounds = to,
            // Whoever touches it means the village, too.
            Kind::Fire => (self.mute_fire, self.skip_place_sounds) = (to, false),
            Kind::Games => self.skip_game_sounds = to,
            Kind::Buttons => self.skip_clicks = to,
            Kind::Popups => self.mute_popups = to,
        }
    }

    fn slot(&mut self, kind: Kind) -> Option<&mut Option<u8>> {
        Some(match kind {
            Kind::Music => &mut self.music_volume,
            Kind::Voices => &mut self.voice_volume,
            Kind::Cards => &mut self.card_volume,
            Kind::Chips => &mut self.chip_volume,
            Kind::Fire => &mut self.place_volume,
            Kind::Games => &mut self.game_volume,
            Kind::Buttons => &mut self.click_volume,
            Kind::Popups => return None,
        })
    }

    /// The notch its slider stands on (`card_sounds::NOTCHES`), muted or not.
    pub fn notch(&self, kind: Kind) -> u8 {
        match kind {
            Kind::Music => self.music_volume,
            Kind::Voices => self.voice_volume,
            Kind::Cards => self.card_volume,
            Kind::Chips => self.chip_volume,
            Kind::Fire => self.place_volume,
            Kind::Games => self.game_volume,
            Kind::Buttons => self.click_volume,
            Kind::Popups => None,
        }
        .unwrap_or(USUAL_NOTCH)
    }

    /// Moving a slider is meant to be heard: it ends the mute.
    pub fn set_notch(&mut self, kind: Kind, notch: u8) {
        if let Some(slot) = self.slot(kind) {
            *slot = Some(notch);
        }
        self.set_muted(kind, false);
    }

    /// The notch it plays at, `None` when it is muted.
    pub fn heard(&self, kind: Kind) -> Option<u8> {
        (!self.muted(kind)).then(|| self.notch(kind))
    }

    /// Settings from before every kind had its own: each gets what it had.
    pub(super) fn carry_over(&mut self) {
        if self.sound_kinds {
            return;
        }
        self.sound_kinds = true;
        (self.skip_chip_sounds, self.skip_game_sounds) = (self.skip_card_sounds, self.skip_card_sounds);
        (self.chip_volume, self.game_volume, self.click_volume) = (self.card_volume, self.card_volume, self.card_volume);
        // Village and igloo both off is the mute there is now. With only the
        // village off it stays off, until its slider or mute is touched.
        if self.skip_place_sounds && self.skip_room_sound {
            (self.mute_fire, self.skip_place_sounds) = (true, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Settings {
        let mut s = super::super::settings::lenient(serde_json::from_str(json).unwrap());
        s.carry_over();
        s
    }

    #[test]
    fn each_slider_and_mute_is_its_own() {
        for kind in Kind::ALL {
            let mut s = read("{}");
            assert!(Kind::ALL.iter().all(|&k| s.heard(k) == Some(USUAL_NOTCH)), "untouched is as it was mixed");
            s.set_muted(kind, true);
            assert!(Kind::ALL.iter().all(|&k| s.heard(k).is_none() == (k == kind)), "{kind:?}");
            if kind != Kind::Popups {
                // The slider stays where it was, and moving it is heard.
                assert_eq!(s.notch(kind), USUAL_NOTCH);
                s.set_notch(kind, 4);
                assert!(Kind::ALL.iter().all(|&k| s.heard(k) == Some(if k == kind { 4 } else { USUAL_NOTCH })), "{kind:?}");
            }
            // It is all kept.
            assert_eq!(read(&serde_json::to_string(&s).unwrap()), s);
        }
    }

    #[test]
    fn old_choices_carry_over_unheard() {
        let s = read(r#"{"skip_card_sounds":true,"card_volume":4,"place_volume":1}"#);
        for kind in [Kind::Cards, Kind::Chips, Kind::Games] {
            assert!(s.muted(kind) && s.notch(kind) == 4, "{kind:?}");
        }
        assert_eq!((s.heard(Kind::Buttons), s.heard(Kind::Fire), s.heard(Kind::Music)), (Some(4), Some(1), Some(USUAL_NOTCH)));
        // Only once: what is chosen since then stays.
        let mut s = s;
        s.set_muted(Kind::Chips, false);
        s.set_notch(Kind::Games, 0);
        let s = read(&serde_json::to_string(&s).unwrap());
        assert_eq!((s.heard(Kind::Cards), s.heard(Kind::Chips), s.heard(Kind::Games)), (None, Some(4), Some(0)));

        let only_room = read(r#"{"skip_room_sound":true}"#);
        assert!(only_room.skip_room_sound && !only_room.muted(Kind::Fire) && !only_room.skip_place_sounds);
        let mut only_village = read(r#"{"skip_place_sounds":true}"#);
        assert!(only_village.skip_place_sounds && !only_village.muted(Kind::Fire) && !only_village.skip_room_sound);
        only_village.set_notch(Kind::Fire, 3);
        assert!(!only_village.skip_place_sounds);
        let both = read(r#"{"skip_place_sounds":true,"skip_room_sound":true}"#);
        assert!(both.muted(Kind::Fire) && both.skip_room_sound);
    }

    /// A new file that plays something has to say here which slider and mute it
    /// follows, and be given `Settings::heard` of that kind by the shell.
    #[test]
    fn whatever_plays_belongs_to_a_kind() {
        const PLAYERS: [(&str, &[Kind]); 10] = [
            ("services/brick_sounds.rs", &[Kind::Games]),
            ("services/card_sounds.rs", &[Kind::Cards, Kind::Chips]),
            ("services/clicks.rs", &[Kind::Buttons]),
            ("services/igloo_sound.rs", &[Kind::Music, Kind::Fire, Kind::Cards, Kind::Chips]),
            ("services/island_sounds.rs", &[Kind::Games]),
            ("services/place_sounds.rs", &[Kind::Fire]),
            ("services/plinko_sounds.rs", &[Kind::Games]),
            ("services/table_music.rs", &[Kind::Music]),
            ("services/voices.rs", &[Kind::Voices]),
            ("shell/games/pulse.rs", &[Kind::Music]),
        ];
        fn look(folder: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let code = std::fs::read_to_string(&path).unwrap();
                    if ["Player::open", "Stream::open", "play_once("].iter().any(|way| code.contains(way)) {
                        found.push(path.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        let mut found = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        found.retain(|f| !["services/sound.rs", "services/volumes.rs", "services/tape.rs"].iter().any(|own| f.ends_with(own)));
        for file in &found {
            assert!(PLAYERS.iter().any(|p| file.ends_with(p.0)), "{file} plays something no slider reaches: give it a Kind");
        }
        assert_eq!(found.len(), PLAYERS.len());
        let kinds = Kind::ALL.iter().filter(|&&k| k != Kind::Popups);
        assert!(kinds.into_iter().all(|k| PLAYERS.iter().any(|p| p.1.contains(k))), "a slider that moves nothing");
    }
}
