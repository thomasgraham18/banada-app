use crate::{
    hands::Word,
    holdem::{
        mine, parse_answer, parse_ask, table, Answer, Ask, Card, Chair, Deck, Due, Emote, Gesture,
        Hand, Kind, Mark, Move, Phase, Rng, Shown, MAX_ASK_BYTES, SEATS,
    },
};

#[test]
fn the_asks_that_travel() {
    let sit = |seat| Ask::Sit { game: 3, ticket: 9, kind: Kind::Shells(25), seat };
    let play = |play| Ask::Move { game: 3, hand: 2, step: 5, play };
    for (ask, text) in [
        (Ask::Look, r#""look""#),
        (sit(None), r#"{"sit":{"game":3,"ticket":9,"kind":{"shells":25}}}"#),
        (sit(Some(4)), r#"{"sit":{"game":3,"ticket":9,"kind":{"shells":25},"seat":4}}"#),
        (
            Ask::Sit { game: 3, ticket: 9, kind: Kind::Chips, seat: None },
            r#"{"sit":{"game":3,"ticket":9,"kind":"chips"}}"#,
        ),
        (Ask::Back, r#""back""#),
        (Ask::Leave, r#""leave""#),
        (Ask::Queue { on: true }, r#"{"queue":{"on":true}}"#),
        (Ask::Deal { game: 3 }, r#"{"deal":{"game":3}}"#),
        (play(Move::Fold), r#"{"move":{"game":3,"hand":2,"step":5,"play":"fold"}}"#),
        (play(Move::Check), r#"{"move":{"game":3,"hand":2,"step":5,"play":"check"}}"#),
        (play(Move::Call), r#"{"move":{"game":3,"hand":2,"step":5,"play":"call"}}"#),
        (
            play(Move::Raise { to: 60 }),
            r#"{"move":{"game":3,"hand":2,"step":5,"play":{"raise":{"to":60}}}}"#,
        ),
        (Ask::Show { game: 3, hand: 2, cards: 3 }, r#"{"show":{"game":3,"hand":2,"cards":3}}"#),
        (Ask::React { what: Emote::SlowClap }, r#"{"react":{"what":"slow_clap"}}"#),
        (Ask::Got { ticket: 9 }, r#"{"got":{"ticket":9}}"#),
    ] {
        assert_eq!(serde_json::to_string(&ask).unwrap(), text);
        assert_eq!(parse_ask(text.as_bytes()), Some(ask));
    }
    assert_eq!(parse_ask(b"{}"), Some(Ask::Look));
    assert_eq!(parse_ask(br#"{"peek":{}}"#), None);
    assert_eq!(parse_ask(b"nonsense"), None);
}

#[test]
fn the_longest_ask_fits() {
    let (game, ticket) = (u64::MAX, u64::MAX);
    let (hand, step) = (u32::MAX, u32::MAX);
    for ask in [
        Ask::Sit { game, ticket, kind: Kind::Shells(u32::MAX), seat: Some(usize::MAX) },
        Ask::Move { game, hand, step, play: Move::Raise { to: u32::MAX } },
        Ask::Show { game, hand, cards: u8::MAX },
    ] {
        assert!(serde_json::to_string(&ask).unwrap().len() <= MAX_ASK_BYTES);
    }
}

#[test]
fn an_answer_goes_and_comes_back_whole() {
    let mut dice = Rng::new(1);
    let deck = Deck::shuffled(&mut |n| Some(dice.below(n))).unwrap();
    let mut hand = Hand::deal(&[500, 500, 0, 0, 0, 0], 0, (10, 20), deck).unwrap();
    hand.play(0, Move::Raise { to: 500 }).unwrap();
    hand.play(1, Move::Call).unwrap();
    while hand.next_street() {}
    hand.finish().unwrap();
    let mut chairs = vec![Chair::default(); SEATS];
    chairs[1] = Chair { key: "a".into(), real: true, tell: Some(Gesture::Yawn), ..Chair::default() };
    let answer = Answer {
        phase: Phase::Shown,
        kind: Some(Kind::Shells(50)),
        chairs,
        table: Some(table(&hand, 4, &Shown::of(&hand, [0; SEATS]))),
        mine: Some(mine(&hand, 1)),
        ticket: Some(7),
        board: vec![("a".into(), 2)],
        tusk: Some("a".into()),
        owed: vec![Due {
            ticket: 7,
            game: 1,
            kind: Kind::Chips,
            stake: 0,
            pay: 40,
            place: 1,
            of: 4,
            real: 3,
            knockouts: 2,
            marks: vec![Mark::NorthernLights],
            at: 5,
        }],
        ..Answer::default()
    };
    let text = serde_json::to_vec(&answer).unwrap();
    assert_eq!(parse_answer(&text), Some(answer));
}

#[test]
fn one_unknown_entry_does_not_lose_the_rest() {
    let due = r#"{"ticket":1,"game":2,"kind":"chips","stake":0,"pay":5,"place":1,"of":2,"real":2,"marks":["stone_face","juggler"]}"#;
    let odd = due.replace("\"chips\"", "\"salmon\"");
    let spot = r#"{"stack":9,"cards":[3,"x",60],"last":"juggle","new":1}"#;
    let table = format!(
        r#"{{"hand":1,"step":0,"street":"flop","button":0,"blinds":[10,20],"level":0,"board":[1,99,2],"pots":[30],"bet":0,"turn":null,"seats":[{spot},7],"end":7}}"#
    );
    let text = format!(
        r#"{{"word":"ok","rev":3,"phase":"acting","kind":"salmon","chairs":[{{"key":"a","reaction":{{"what":"yawn","n":1}},"tell":"moonwalk"}},7,{{"key":"c","new":1}}],"table":{table},"mine":"?","last":{{"game":1,"places":[{{"key":"a","place":1}},3]}},"board":[["a",1],["b"]],"owed":[{due},{odd},{{}}],"new":true}}"#
    );
    let answer = parse_answer(text.as_bytes()).unwrap();
    let keys: Vec<&str> = answer.chairs.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["a", "", "c", "", "", ""]);
    assert_eq!((answer.chairs[0].reaction, answer.chairs[0].tell), (None, None));
    assert_eq!((answer.kind, answer.mine, answer.rev), (None, None, 3));
    assert_eq!(answer.owed.len(), 1);
    assert_eq!(answer.owed[0].marks, [Mark::StoneFace]);
    assert_eq!(answer.board, [("a".to_owned(), 1)]);
    assert_eq!(answer.last.unwrap().places.len(), 1);
    let table = answer.table.unwrap();
    assert_eq!((table.board, table.end), (vec![Card(1), Card(2)], None));
    assert_eq!(table.seats.len(), SEATS);
    assert_eq!((table.seats[0].stack, table.seats[0].last), (9, None));
    assert_eq!((table.seats[0].cards.clone(), table.seats[1].out), (vec![Card(3)], true));
    let newer = parse_answer(br#"{"word":"closed","phase":"raffle"}"#);
    assert_eq!(newer.map(|a| (a.word, a.phase)), Some((Word::Unknown, Phase::Unknown)));
    assert_eq!(parse_answer(b"not found"), None);
}
