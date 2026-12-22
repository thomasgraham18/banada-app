//! What of the buddy's things is open yet. A new buddy starts with Snow Run,
//! the Pantry, Igloo 21 and Brick by Brick; Polar Pulse and the levels thaw a
//! few days later, and the Snow Market once it has grown up a stage. A buddy that was
//! here before this keeps everything (`BuddySave::gradual`).

use banada_core::buddy::Stage;

use super::growth;
use crate::{services::settings::BuddySave, shell::Page};

/// The day together on which the later games open.
pub const GAMES_DAY: u32 = 4;
/// The stage the Snow Market opens at.
const MARKET_STAGE: Stage = Stage::Fledgling;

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
            News::Games => "Polar Pulse, levels and solo Igloo Hold'em have thawed.",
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

impl Opened {
    pub fn of(save: &BuddySave) -> Opened {
        if save.gradual != Some(true) {
            return Opened { games: true, market: true };
        }
        let grown = growth::stage(save) >= MARKET_STAGE;
        Opened { games: grown || save.days >= GAMES_DAY, market: grown }
    }

    /// Igloo Hold'em's page is open from the start; its solo side thaws with
    /// the later games.
    pub fn solo_holdem(self) -> bool {
        self.games
    }

    /// Can this page be gone to?
    pub fn has(self, page: Page) -> bool {
        match page {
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
        if save.gradual != Some(true) {
            return None;
        }
        let open = Opened::of(save);
        let news: Vec<News> = [(News::Games, open.games), (News::Market, open.market)]
            .into_iter()
            .filter(|(news, open)| *open && save.told_open & news.bit() == 0)
            .map(|(news, _)| news)
            .collect();
        let told = news.iter().fold(save.told_open, |told, news| told | news.bit());
        (!news.is_empty()).then_some((told, news))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::account::Keep;

    fn new_buddy(days: u32) -> BuddySave {
        BuddySave { name: "Biscuit".into(), days, gradual: Some(true), ..BuddySave::default() }
    }

    fn open_pages(save: &BuddySave) -> Vec<Page> {
        let all = [Page::SnowRun, Page::Pantry, Page::Igloo21, Page::Holdem, Page::PolarPulse, Page::Bricks, Page::SnowMarket];
        all.into_iter().filter(|p| Opened::of(save).has(*p)).collect()
    }

    #[test]
    fn a_new_buddy_opens_as_it_grows() {
        assert_eq!(open_pages(&new_buddy(1)), [Page::SnowRun, Page::Pantry, Page::Igloo21, Page::Holdem, Page::Bricks]);
        assert_eq!(open_pages(&new_buddy(GAMES_DAY - 1)).len(), 5);
        assert!(!Opened::of(&new_buddy(GAMES_DAY - 1)).has(Page::Levels));
        assert!(Opened::of(&new_buddy(GAMES_DAY)).has(Page::Levels));
        assert_eq!(open_pages(&new_buddy(GAMES_DAY)).len(), 6);
        assert_eq!(open_pages(&new_buddy(Stage::Fledgling.from_day())).len(), 7);
    }

    #[test]
    fn a_buddy_from_before_keeps_everything() {
        for gradual in [None, Some(false)] {
            let save = BuddySave { gradual, ..new_buddy(1) };
            assert_eq!(open_pages(&save).len(), 7);
            assert!(Opened::of(&save).solo_holdem());
            assert_eq!(Opened::news(&save), None);
        }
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
        let keep = |gradual| Keep { name: "Biscuit".into(), gradual, ..Keep::default() };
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
