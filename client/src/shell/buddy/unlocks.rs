//! What of the buddy's things is open yet. A new buddy starts with Snow Run,
//! the Pantry, Igloo 21 and Brick by Brick; Polar Pulse and the levels thaw a
//! few days later, and the Snow Market once it has grown up a stage. A buddy that was
//! here before this keeps everything (`BuddySave::gradual`), and so does one
//! that hatched after a reset (`BuddySave::residents`, or `had_one_before`).

use std::path::Path;

use banada_core::{
    buddy::{Feat, Stage},
    open_games::{shelved, Game},
};
use banada_ui::buddy::Hat;

use super::growth;
use crate::{
    services::cuts::{cut, Cut},
    services::settings::{BuddySave, Settings},
    shell::Page,
};

/// The day together on which the later games open.
pub const GAMES_DAY: u32 = 4;
/// The stage the Snow Market opens at.
const MARKET_STAGE: Stage = Stage::Fledgling;

/// A game put away for more work: no tile, button or line leads to its page.
pub fn shelved_page(page: Page) -> bool {
    let game = match page {
        Page::SnowRun => Game::SnowRun,
        Page::PolarPulse => Game::PolarPulse,
        _ => return false,
    };
    shelved(game)
}

/// An achievement nobody can win now, because its game is shelved or it was
/// cut: not shown until it is won.
pub fn shelved_feat(feat: Feat) -> bool {
    matches!(feat, Feat::IceLegs | Feat::Avalanche | Feat::GoneFishing) && shelved(Game::SnowRun)
        || pc_chore(feat) && cut(Cut::PcChores)
}

/// An achievement for looking after the PC.
pub fn pc_chore(feat: Feat) -> bool {
    use Feat::{CalmWinter, ClearSkies, DugOut, Handy, Lookout, MendedNet, WeatherReport};
    matches!(
        feat,
        Handy | WeatherReport | ClearSkies | DugOut | Lookout | MendedNet | CalmWinter
    )
}

/// The achievements a player is shown: every one that can be won, and any won.
pub fn feats_shown(won: &[Feat]) -> impl Iterator<Item = Feat> + '_ {
    Feat::ALL
        .iter()
        .copied()
        .filter(move |f| won.contains(f) || !shelved_feat(*f))
}

/// The same for the hats.
pub fn hats_shown(won: &[Hat]) -> impl Iterator<Item = Hat> + '_ {
    Hat::ALL
        .into_iter()
        .filter(move |h| won.contains(h) || !shelved_feat(h.feat()))
}

/// Which of the later things are open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Opened {
    /// Polar Pulse, the levels and solo Igloo Hold'em.
    games: bool,
    market: bool,
}

/// Something that has just opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum News {
    Games,
    Market,
}

impl News {
    fn bit(self) -> u8 {
        match self {
            News::Games => 1,
            News::Market => 2,
        }
    }

    pub fn title(self, buddy: &str) -> String {
        match self {
            News::Games => format!("{buddy} dug up more games"),
            News::Market => format!("{buddy} is big enough for the Snow Market"),
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            News::Games => "Levels and solo Igloo Hold'em have thawed.",
            News::Market => "It is open now: things to spend your shells on.",
        }
    }

    /// What the buddy says about it.
    pub fn said(self) -> &'static str {
        match self {
            News::Games => "Look what I dug up. More games!",
            News::Market => "I'm big enough to go shopping now. Snow Market?",
        }
    }
}

/// Does it open as it grows? Never once a reset has moved an older buddy into
/// the village: a reset takes no places away.
fn gradual(save: &BuddySave) -> bool {
    save.gradual == Some(true) && save.residents.is_empty()
}

/// A reset from a Banada that kept no residents (0.32.0): did the copy it put
/// aside in the data folder hold another buddy than this one? Then the player
/// keeps everything, hatched again or not yet. Looked at when Banada starts.
pub fn had_one_before(settings: &mut Settings, data: &Path) {
    let now = &settings.buddy;
    if now.gradual == Some(false) {
        return;
    }
    let another = |number: u32| {
        let kept = std::fs::read(
            data.join(format!("before-wipe-{number}"))
                .join("buddy.json"),
        )
        .ok();
        kept.and_then(|b| serde_json::from_slice::<BuddySave>(&b).ok())
            // The same buddy: it hatched after the wipe and was left alone.
            .is_some_and(|old| {
                !old.name.is_empty() && (old.hatched_at, &old.name) != (now.hatched_at, &now.name)
            })
    };
    if (1..=settings.buddy_wipe).any(another) {
        settings.buddy.gradual = Some(false);
    }
}

impl Opened {
    pub fn of(save: &BuddySave) -> Opened {
        if !gradual(save) {
            return Opened {
                games: true,
                market: true,
            };
        }
        let grown = growth::stage(save) >= MARKET_STAGE;
        Opened {
            games: grown || save.days >= GAMES_DAY,
            market: grown,
        }
    }

    /// Igloo Hold'em's page is open from the start; its solo side thaws with
    /// the later games.
    pub fn solo_holdem(self) -> bool {
        self.games
    }

    /// Can this page be gone to?
    pub fn has(self, page: Page) -> bool {
        match page {
            page if shelved_page(page) => false,
            Page::PolarPulse | Page::Levels => self.games,
            Page::SnowMarket => self.market,
            _ => true,
        }
    }

    /// Said of a page that isn't open yet.
    pub fn when(page: Page, buddy: &str) -> String {
        match page {
            Page::SnowMarket => format!("When {buddy} grows up"),
            _ => "In a few days".to_owned(),
        }
    }

    /// What has opened and not been announced, with what `told_open` then
    /// becomes. Never for a buddy that had everything from the start.
    pub fn news(save: &BuddySave) -> Option<(u8, Vec<News>)> {
        if !gradual(save) {
            return None;
        }
        let open = Opened::of(save);
        let news: Vec<News> = [(News::Games, open.games), (News::Market, open.market)]
            .into_iter()
            .filter(|(news, open)| *open && save.told_open & news.bit() == 0)
            .map(|(news, _)| news)
            .collect();
        let told = news
            .iter()
            .fold(save.told_open, |told, news| told | news.bit());
        (!news.is_empty()).then_some((told, news))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::account::Keep;

    fn new_buddy(days: u32) -> BuddySave {
        BuddySave {
            name: "Biscuit".into(),
            days,
            gradual: Some(true),
            ..BuddySave::default()
        }
    }

    fn open_pages(save: &BuddySave) -> Vec<Page> {
        let all = [
            Page::SnowRun,
            Page::Pantry,
            Page::Igloo21,
            Page::Holdem,
            Page::PolarPulse,
            Page::Bricks,
            Page::SnowMarket,
        ];
        all.into_iter()
            .filter(|p| Opened::of(save).has(*p))
            .collect()
    }

    #[test]
    fn a_new_buddy_opens_as_it_grows() {
        // Snow Run and Polar Pulse are put away: never there, however it grew.
        assert_eq!(
            open_pages(&new_buddy(1)),
            [Page::Pantry, Page::Igloo21, Page::Holdem, Page::Bricks]
        );
        assert_eq!(open_pages(&new_buddy(GAMES_DAY - 1)).len(), 4);
        assert!(!Opened::of(&new_buddy(GAMES_DAY - 1)).has(Page::Levels));
        assert!(Opened::of(&new_buddy(GAMES_DAY)).has(Page::Levels));
        assert_eq!(open_pages(&new_buddy(GAMES_DAY)).len(), 4);
        assert_eq!(open_pages(&new_buddy(Stage::Fledgling.from_day())).len(), 5);
    }

    #[test]
    fn a_buddy_from_before_keeps_everything() {
        for gradual in [None, Some(false)] {
            let save = BuddySave {
                gradual,
                ..new_buddy(1)
            };
            assert_eq!(open_pages(&save).len(), 5);
            assert!(Opened::of(&save).solo_holdem());
            assert_eq!(Opened::news(&save), None);
        }
    }

    #[test]
    fn a_reset_takes_no_places_away() {
        let mut settings = Settings {
            buddy: new_buddy(30),
            ..Settings::default()
        };
        settings.buddy.hats.clear();
        let wipe = banada_core::buddy::Wipe {
            number: 1,
            at: 100,
            everything: 1,
        };
        assert_eq!(super::super::wipe(&mut settings, &wipe), Some(true));
        // It hatches again as `first_meeting` has it.
        settings.buddy.name = "Toast".into();
        settings.buddy.days = 1;
        settings.buddy.gradual = settings.buddy.gradual.or(Some(true));
        assert_eq!(open_pages(&settings.buddy).len(), 5);
        assert_eq!(Opened::news(&settings.buddy), None);
        // The account brings the old one along to another PC.
        let mut other = new_buddy(1);
        other.take(&settings.buddy.keep());
        assert_eq!(open_pages(&other).len(), 5);
    }

    #[test]
    fn a_reset_on_0_32_0_is_found_in_its_copy() {
        let data = std::env::temp_dir().join(format!("banada-before-wipe-{}", std::process::id()));
        let kept = data.join("before-wipe-2");
        std::fs::create_dir_all(&kept).unwrap();
        let write = |buddy: &BuddySave| {
            std::fs::write(kept.join("buddy.json"), serde_json::to_vec(buddy).unwrap()).unwrap()
        };
        let run = |buddy: BuddySave| {
            let mut settings = Settings {
                buddy,
                buddy_wipe: 2,
                ..Settings::default()
            };
            had_one_before(&mut settings, &data);
            settings.buddy.gradual
        };
        let now = BuddySave {
            hatched_at: 500,
            ..new_buddy(1)
        };
        write(&BuddySave {
            name: "Old".into(),
            hatched_at: 7,
            ..BuddySave::default()
        });
        assert_eq!(run(now.clone()), Some(false));
        // Reset, and not hatched again yet.
        assert_eq!(run(BuddySave::default()), Some(false));
        // A new friend whose own buddy was put aside and left alone.
        write(&now);
        assert_eq!(run(now.clone()), Some(true));
        std::fs::remove_dir_all(&data).unwrap();
        assert_eq!(run(now), Some(true));
    }

    #[test]
    fn solo_holdem_thaws_on_day_four() {
        assert!(!Opened::of(&new_buddy(GAMES_DAY - 1)).solo_holdem());
        assert!(Opened::of(&new_buddy(GAMES_DAY)).solo_holdem());
    }

    #[test]
    fn each_opening_is_announced_once() {
        assert_eq!(Opened::news(&new_buddy(1)), None);
        let mut save = new_buddy(GAMES_DAY);
        let (told, news) = Opened::news(&save).unwrap();
        assert_eq!(news, [News::Games]);
        save.told_open = told;
        assert_eq!(Opened::news(&save), None);
        save.days = Stage::Fledgling.from_day();
        assert_eq!(Opened::news(&save).unwrap().1, [News::Market]);
    }

    #[test]
    fn accounts_never_close_what_was_open() {
        let keep = |gradual| Keep {
            name: "Biscuit".into(),
            gradual,
            ..Keep::default()
        };
        for (mine, theirs, both) in [
            (Some(true), Some(false), Some(false)),
            (Some(false), Some(true), Some(false)),
            (None, Some(true), Some(true)),
            (Some(true), None, Some(true)),
            (None, None, None),
        ] {
            let mut a = keep(mine);
            a.merge(&keep(theirs));
            assert_eq!(a.gradual, both, "{mine:?} {theirs:?}");
        }
    }
}
