//! The sharing choices a player has to switch on themselves. Every new kind
//! of sharing is one entry in `ALL`: it is off until ticked, it gets its
//! switch in Settings > What friends can see, and it brings up the choices
//! screen (`shell::optins_page`, cut for now) once more, for that one.

use super::{
    cuts::{cut, Cut},
    settings::Settings,
};

/// Who gets to see it, which decides where its switch is in Settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen {
    /// Friends, in Banada.
    InBanada,
    /// Whoever can see the player's Discord profile.
    OnDiscord,
}

pub struct OptIn {
    /// Kept in `Settings::optins_seen`: never change one.
    pub id: &'static str,
    pub title: &'static str,
    /// Exactly what others will see, in plain words.
    pub words: &'static str,
    pub seen: Seen,
    pub get: fn(&Settings) -> bool,
    pub set: fn(&mut Settings, bool),
    /// Why switching it on would do nothing right now.
    pub blocked: fn(&Settings) -> Option<&'static str>,
}

pub const ALL: &[OptIn] = &[
    OptIn {
        id: "pc-card",
        title: "Show my PC card",
        words: "Friends on Banada see your processor, graphics card, how much memory you have, whether your drive is \
                an SSD or a hard disk, and a score out of 1000 worked out from those. Nothing else about your PC.",
        seen: Seen::InBanada,
        get: |s| s.share_pc_card,
        set: |s, on| s.share_pc_card = on,
        blocked: |_| None,
    },
    OptIn {
        id: "pack-activity",
        title: "Show what I install and update",
        words: "Friends on Banada see a short line under your buddy when you install or update a pack, such as \
                \"Updated Banada SMP to 2.0.3\". It goes away after 7 days.",
        seen: Seen::InBanada,
        get: |s| s.share_pack_activity,
        set: |s, on| s.share_pack_activity = on,
        blocked: |_| None,
    },
    OptIn {
        id: "song",
        title: "Show the song I'm listening to",
        words: "Friends on Banada see the title and artist of the song playing on this PC, also while Banada waits in \
                the tray. Only music players and music sites count, not videos. It is never saved, and goes away when the music stops.",
        seen: Seen::InBanada,
        get: |s| s.share_song,
        set: |s, on| s.share_song = on,
        blocked: |_| None,
    },
    OptIn {
        id: "discord-game",
        title: "Show the game I'm playing on Discord",
        words: "Your Discord profile says \"Playing\" and the name of the Steam or Epic game running on this PC, also \
                while Banada waits in the tray. Anyone who can see your profile sees it. The name is only shown \
                there: it never goes to Banada's site.",
        seen: Seen::OnDiscord,
        get: |s| s.discord_show_game,
        set: |s, on| s.discord_show_game = on,
        blocked: |s| s.hide_from_discord.then_some("This needs \"Show Banada on my Discord profile\", which is off."),
    },
];

/// The ones there are to switch on: all but the cut ones.
pub fn offered() -> impl Iterator<Item = &'static OptIn> {
    ALL.iter().filter(|o| {
        !matches!(o.id, "pc-card" if cut(Cut::PcCard))
            && !matches!(o.id, "pack-activity" if cut(Cut::PackActivity))
    })
}

/// The ones the player was never asked about.
pub fn unseen(settings: &Settings) -> Vec<&'static OptIn> {
    offered()
        .filter(|o| !settings.optins_seen.iter().any(|id| id == o.id))
        .collect()
}

/// They were asked about these.
pub fn mark_seen(settings: &mut Settings, asked: &[&OptIn]) {
    for o in asked {
        if !settings.optins_seen.iter().any(|id| id == o.id) {
            settings.optins_seen.push(o.id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_starts_off_and_unasked() {
        let s = Settings::default();
        assert_eq!(unseen(&s).len(), offered().count());
        assert!(ALL.iter().all(|o| !(o.get)(&s)));
    }

    #[test]
    fn each_has_its_own_id_and_switch() {
        for (i, o) in ALL.iter().enumerate() {
            assert!(ALL[..i].iter().all(|other| other.id != o.id), "{}", o.id);
            let mut s = Settings::default();
            (o.set)(&mut s, true);
            assert_eq!(
                ALL.iter()
                    .filter(|other| (other.get)(&s))
                    .map(|other| other.id)
                    .collect::<Vec<_>>(),
                [o.id]
            );
            (o.set)(&mut s, false);
            assert_eq!(s, Settings::default());
        }
    }

    #[test]
    fn asked_once_and_only_new_ones_again() {
        // As after an update that brought the last entry.
        let mut s = Settings::default();
        let all: Vec<_> = offered().collect();
        let (last, old) = all.split_last().unwrap();
        mark_seen(&mut s, old);
        mark_seen(&mut s, old);
        assert_eq!(s.optins_seen.len(), old.len());
        let new = unseen(&s);
        assert_eq!(new.iter().map(|o| o.id).collect::<Vec<_>>(), [last.id]);
        mark_seen(&mut s, &new);
        assert!(unseen(&s).is_empty());
    }
}
