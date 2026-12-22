//! The table as one friend may see it.
//!
//! **Never in an answer:** a deck or seed; an undealt card; a folded card (but
//! the asker's own, in `mine`); a hole card before a showdown or an all-in
//! runout; anyone's `ticket`, `owed` or `marks` but the asker's; a buddy's
//! equity or style. Cards come only from `holdem::table` (which takes no
//! viewer) and from `holdem::mine` for the asker's own seat.

use banada_core::{
    hands::Word,
    holdem::{self, Answer, Chair, Phase, Reaction, Shown, SEATS},
    table::REACT_SHOW_MS,
};

use super::{ledger, Room, Stage};

impl Room {
    /// The table as `key` (their key on this site) may see it.
    pub fn answer(&self, key: &str, now: u64) -> Answer {
        if !self.friends.contains_key(key) {
            return Answer { word: Word::NoCard, ..Answer::default() };
        }
        let public = |site: &str| self.friends.get(site).map(|p| p.key.clone());
        let mine = self.seat_of(key);
        let (phase, until) = match self.stage {
            Stage::Lobby { start } => (Phase::Lobby, start),
            Stage::Acting { .. } => (Phase::Acting, self.turn_ends()),
            Stage::Dealing { until } => (Phase::Dealing, Some(until)),
            Stage::Choosing { until } => (Phase::Choosing, Some(until)),
            Stage::Shown { until } => (Phase::Shown, Some(until)),
            Stage::Settling { .. } => (Phase::Shown, None),
        };
        let hand = self.play.as_ref().and_then(|p| Some((p, p.game.hand()?)));
        let board = if ledger::month((self.clock)(now / 1000)) == self.ledger.month {
            let mut board: Vec<(String, u32)> = self.ledger.wins.iter().filter_map(|(site, n)| Some((public(site)?, *n))).collect();
            board.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            board
        } else {
            Vec::new()
        };
        let owed = self.ledger.dues.get(key).into_iter().flatten().filter(|d| (now / 1000).saturating_sub(d.at) < ledger::OWED_SECS).cloned().collect();
        Answer {
            word: Word::Ok,
            rev: self.rev,
            later: false,
            phase,
            left_ms: until.map_or(0, |d| d.saturating_sub(now)),
            game: self.number,
            kind: self.kind,
            late: self.may_sit_late(key),
            chairs: (0..SEATS).map(|i| self.chair(i, key, now)).collect(),
            table: hand.map(|(p, h)| holdem::table(h, p.game.hand_no(), &Shown::of(h, p.chose))),
            mine: hand.zip(mine).filter(|((_, h), i)| h.seat(*i).is_some_and(|s| s.in_hand)).map(|((_, h), i)| holdem::mine(h, i)),
            ticket: mine.and_then(|i| Some(self.seats[i].as_ref()?.ticket)),
            settling: matches!(self.stage, Stage::Settling { .. }),
            queued: self.queued(key),
            last: self.last.clone(),
            board,
            tusk: self.ledger.tusk.as_deref().and_then(public),
            owed,
        }
    }

    fn chair(&self, i: usize, asker: &str, now: u64) -> Chair {
        let sitter = self.seats[i].as_ref();
        let chair = match &self.play {
            Some(play) => {
                let Some(who) = play.game.who(i) else { return Chair::default() };
                let tell = play.tell.filter(|t| t.0 == i).map(|t| t.1);
                Chair { key: who.key.clone(), real: who.real, tell, ..Chair::default() }
            }
            None => match (sitter, &self.reserved[i]) {
                (Some(s), _) => Chair { key: self.friends.get(&s.site).map(|p| p.key.clone()).unwrap_or_default(), real: true, ..Chair::default() },
                (None, Some((site, _))) => {
                    let key = self.friends.get(site).map(|p| p.key.clone()).unwrap_or_default();
                    return Chair { key, you: site == asker, real: true, reserved: true, ..Chair::default() };
                }
                (None, None) => return Chair::default(),
            },
        };
        let Some(sitter) = sitter else { return chair };
        let reaction = sitter.reaction.filter(|(.., at)| now.saturating_sub(*at) < REACT_SHOW_MS).map(|(what, n, _)| Reaction { what, n });
        Chair { you: sitter.site == asker, away: sitter.absent(&self.friends), reaction, ..chair }
    }
}
