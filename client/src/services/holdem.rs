//! Igloo Hold'em's friends' table, asked of the site (`POST /holdem` and the
//! held `GET /holdem`, `banada_core::holdem`), by the rules of `live`. What
//! the shells make of an answer is `games::economy::holdem`'s; what is drawn
//! is `shell::games::holdem::friends`'s.

use std::sync::Arc;

use banada_core::{
    hands::Word,
    holdem::{parse_answer, Answer, Ask},
};

use super::{account, hands, live, log};

pub use super::hands::Problem;

#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub mod fake;

pub fn read_answer(status: u16, body: &[u8]) -> Result<Answer, Problem> {
    match status {
        200 => match parse_answer(body) {
            Some(answer) if answer.word == Word::Ok => Ok(answer),
            Some(answer) if answer.word == Word::NoCard => Err(Problem::NoCard),
            _ => Err(Problem::Trouble),
        },
        _ => Err(hands::problem(status)),
    }
}

fn site(question: live::Question<Ask>) -> Result<Answer, Problem> {
    let (server, turn) = account::social_server().map_err(|_| Problem::SiteOff)?;
    let heard = match question {
        Ok(had) => server.wait_for_holdem(had),
        Err(ask) => server.post_answer(
            "/holdem",
            &serde_json::to_value(ask).map_err(|_| Problem::Trouble)?,
        ),
    };
    match heard {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_answer(status, &answer)
        }
        Err(e) => {
            log::info(format!("hold'em table: no answer: {e}"));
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
        self.left_ms
    }

    fn holds(ask: &Ask) -> bool {
        matches!(ask, Ask::Sit { .. })
    }

    fn quiet(ask: &Ask) -> bool {
        matches!(ask, Ask::Got { .. } | Ask::React { .. })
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
    fn the_sites_answers_are_read() {
        assert_eq!(
            read_answer(200, br#"{"word":"ok","rev":4}"#).map(|a| a.rev),
            Ok(4)
        );
        assert_eq!(
            read_answer(200, br#"{"word":"no_card"}"#),
            Err(Problem::NoCard)
        );
        assert_eq!(read_answer(200, b"nonsense"), Err(Problem::Trouble));
        assert_eq!(read_answer(404, b""), Err(Problem::TooOld));
        assert_eq!(read_answer(530, b""), Err(Problem::SiteOff));
    }
}
