//! The other games' shared table, asked of the site (`POST /room` and the held
//! `GET /room`, `banada_core::rooms`), by the rules of `live`. What is drawn
//! is `shell::games::room`'s.

use std::sync::Arc;

use banada_core::{
    hands::Word,
    rooms::{Answer, Ask},
};

use super::{account, hands, live, log};

pub use super::hands::Problem;

pub fn read_answer(status: u16, body: &[u8]) -> Result<Answer, Problem> {
    match status {
        200 => match serde_json::from_slice::<Answer>(body) {
            Ok(answer) if answer.word == Word::Ok => Ok(answer),
            Ok(answer) if answer.word == Word::NoCard => Err(Problem::NoCard),
            _ => Err(Problem::Trouble),
        },
        _ => Err(hands::problem(status)),
    }
}

fn site(question: live::Question<Ask>) -> Result<Answer, Problem> {
    let (server, turn) = account::social_server().map_err(|_| Problem::SiteOff)?;
    let heard = match question {
        Ok(had) => server.wait_for_room(had),
        Err(ask) => server.post_answer(
            "/room",
            &serde_json::to_value(ask).map_err(|_| Problem::Trouble)?,
        ),
    };
    match heard {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_answer(status, &answer)
        }
        Err(e) => {
            log::info(format!("rooms: no answer: {e}"));
            Err(Problem::SiteOff)
        }
    }
}

impl live::Table for Answer {
    type Ask = Ask;

    fn rev(&self) -> u64 {
        self.rev
    }

    fn later(&self) -> bool {
        self.later
    }

    fn left_ms(&self) -> u64 {
        0
    }

    fn holds(ask: &Ask) -> bool {
        matches!(
            ask,
            Ask::Open { pot: Some(_), .. } | Ask::Sit { pot: Some(_), .. }
        )
    }

    fn quiet(ask: &Ask) -> bool {
        matches!(ask, Ask::PotGot { .. })
    }

    fn site() -> live::Site<Self> {
        Arc::new(site)
    }
}

pub type Service = live::Service<Answer>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sites_answers_are_read_and_unknown_games_left_out() {
        let answer =
            read_answer(200, br#"{"word":"ok","rev":4,"rooms":[{"game":"chutes"}]}"#).unwrap();
        assert_eq!((answer.rev, answer.rooms.len()), (4, 0));
        assert_eq!(read_answer(404, b""), Err(Problem::TooOld));
    }
}
