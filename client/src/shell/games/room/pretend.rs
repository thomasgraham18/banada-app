//! Made-up states of the game room for looking at its screens (UI-testing
//! builds only).

use std::sync::Arc;

use banada_core::{
    buddy::Friend,
    gamenight::{Guest, NightState, NightView, Phase, Rsvp},
    gamenight_result::NightGame,
    open_games::Closed,
    pot::PotState,
    rooms::{Answer, RoomView, SeatView},
};

use super::{kind_of, now_ms, GameRoom};
use crate::{games::save::Igloo, services::rooms::Service};

impl GameRoom {
    /// `night <state>` of the screen tests: what the site might say, with
    /// the lineup's friends at the table.
    pub(in crate::shell) fn test_night(&mut self, state: &str, friends: &[Friend]) {
        let now = now_ms() / 1000;
        let phase = match state {
            "planned" => Some(Phase::Planned),
            "doors" => Some(Phase::Doors),
            "playing" => Some(Phase::Playing),
            _ => None,
        };
        let guest = |key: &str, i: usize| {
            let votes = if i.is_multiple_of(2) {
                vec![NightGame::Holdem]
            } else {
                vec![NightGame::Igloo21, NightGame::Holdem]
            };
            let rsvp = Some(if i == 3 { Rsvp::Maybe } else { Rsvp::In });
            Guest {
                key: key.to_owned(),
                rsvp,
                votes,
                seated: phase != Some(Phase::Planned) && i < 3,
                ..Default::default()
            }
        };
        let night = phase.map(|phase| NightView {
            at: if phase == Phase::Planned {
                now + 7 * 3600
            } else {
                now
            },
            caller: friends.first().map_or_else(String::new, |f| f.key.clone()),
            phase,
            guests: std::iter::once("me")
                .chain(friends.iter().map(|f| f.key.as_str()))
                .enumerate()
                .map(|(i, k)| guest(k, i))
                .collect(),
            game: (phase == Phase::Playing).then(|| "igloo21".to_owned()),
            round: 4,
        });
        let crown = friends.get(1).map(|f| f.key.clone()).into_iter().collect();
        self.pretend = (state != "off").then(|| NightState {
            night,
            crown,
            won: 2,
            you: "me".to_owned(),
            now,
            ..Default::default()
        });
    }

    /// `waiting` of the screen tests: a site that takes buy-ins, two friends
    /// waiting at open tables (one for shells), and a village whose work makes
    /// the chips 14K, 80K and 330K.
    pub(in crate::shell) fn test_waiting(&mut self, igloo: &mut Igloo, friends: &[Friend]) -> bool {
        // Of the made-up lineup.
        let owned = |name: &str| friends.iter().find(|f| f.owner == name);
        let (Some(alex), Some(kim)) = (owned("Alex"), owned("Kim")) else {
            return false;
        };
        igloo.update(|s| s.bricks.crew = [0, 0, 0, 2, 0, 0]);
        let table = |id, game, host: &Friend, stake| RoomView {
            id,
            game,
            seats: vec![SeatView {
                key: host.key.clone(),
                buddy: false,
                away: false,
            }],
            host: Some(host.key.clone()),
            invited: Vec::new(),
            slow: false,
            your: None,
            started: false,
            over: false,
            stake,
            settling: false,
            winners: Vec::new(),
            turn: Vec::new(),
            left_ms: None,
            view: None,
        };
        let answer = Answer {
            rooms: vec![
                table(1, NightGame::Chess, alex, Some(50)),
                table(2, NightGame::FourInARow, kim, None),
            ],
            night: NightState {
                won: 2,
                you: "me".to_owned(),
                now: now_ms() / 1000,
                ..Default::default()
            },
            pot: Some(PotState::default()),
            ..Answer::default()
        };
        self.service = Some(Service::fake(Arc::new(move |_| Ok(answer.clone()))));
        (self.closed, self.pretend) = (Closed::default(), None);
        if let Some(kind) = kind_of(NightGame::Dice) {
            self.pick_stake(kind, 50);
        }
        true
    }
}
