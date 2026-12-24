//! What the player has from the owner's own stall (`banada_core::stall`):
//! buying, putting out and putting away. A thing bought is theirs for good,
//! also after it left the stall or while its picture isn't here; the id and
//! the name are all the save needs.

use banada_core::stall::{Place, Thing};
use banada_ui::scene::spots::Spot;
use serde::{Deserialize, Deserializer, Serialize};

use super::save::IglooSave;

/// The most things from the stall on the ground at once (the yard's free
/// places), and in the sky.
pub const ON_GROUND: usize = Spot::FREE.len();
pub const IN_THE_SKY: usize = 1;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Bought {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub out: bool,
}

/// The entries that can be read, each id once.
pub fn readable<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Bought>, D::Error> {
    let all = serde_json::Value::deserialize(d)?;
    let mut bought: Vec<Bought> = Vec::new();
    for entry in all.as_array().into_iter().flatten() {
        let Ok(b) = Bought::deserialize(entry) else {
            continue;
        };
        if !bought.iter().any(|have| have.id == b.id) {
            bought.push(b);
        }
    }
    Ok(bought)
}

pub fn has(save: &IglooSave, id: &str) -> bool {
    save.bought.iter().any(|b| b.id == id)
}

/// Buy it, if it is for sale today, not the player's yet and there are shells
/// for it. It goes out right away. `things`: the whole stall.
pub fn buy(save: &mut IglooSave, id: &str, today: &str, things: &[&Thing]) -> bool {
    let Some(thing) = things.iter().find(|t| t.id == id) else {
        return false;
    };
    if has(save, id) || !thing.for_sale(today) || !save.shells.pay(thing.price) {
        return false;
    }
    save.bought.push(Bought {
        id: thing.id.clone(),
        name: thing.name.clone(),
        out: false,
    });
    put_out(save, id, things);
    true
}

fn place(things: &[&Thing], id: &str) -> Option<Place> {
    things.iter().find(|t| t.id == id).and_then(|t| t.place())
}

/// The things that are by the igloo, the longest out first: of those marked
/// out and known, the newest that fit.
pub fn shown(save: &IglooSave, things: &[&Thing]) -> Vec<(String, Place)> {
    let (mut all, mut ground, mut sky) = (Vec::new(), 0, 0);
    for b in save.bought.iter().rev().filter(|b| b.out) {
        let Some(at) = place(things, &b.id) else {
            continue;
        };
        let (many, most) = match at {
            Place::Sky => (&mut sky, IN_THE_SKY),
            Place::Ground => (&mut ground, ON_GROUND),
        };
        if *many < most {
            *many += 1;
            all.push((b.id.clone(), at));
        }
    }
    all.reverse();
    all
}

/// Put a bought thing out. Where there is no room, the one that has been out
/// longest goes inside (for the sky: the one up there).
pub fn put_out(save: &mut IglooSave, id: &str, things: &[&Thing]) {
    let Some(at) = save.bought.iter().position(|b| b.id == id) else {
        return;
    };
    let mut b = save.bought.remove(at);
    b.out = true;
    // The newest out is last.
    save.bought.push(b);
    let fits: Vec<String> = shown(save, things).into_iter().map(|(id, _)| id).collect();
    for b in &mut save.bought {
        if b.out && place(things, &b.id).is_some() && !fits.contains(&b.id) {
            b.out = false;
        }
    }
}

pub fn put_away(save: &mut IglooSave, id: &str) {
    for b in save.bought.iter_mut().filter(|b| b.id == id) {
        b.out = false;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banada_core::manifest::Sha256;

    const TODAY: &str = "2026-12-22";

    pub(crate) fn thing(id: &str, place: Place, price: u32) -> Thing {
        Thing {
            id: id.into(),
            name: format!("The {id}"),
            about: "About it.".into(),
            price: price.into(),
            from: None,
            off: false,
            kind: place.word().into(),
            motion: None,
            pace: None,
            w: 8,
            h: 8,
            size: 9,
            sha256: Sha256::of_bytes(id.as_bytes()),
        }
    }

    fn stall() -> Vec<Thing> {
        use Place::{Ground, Sky};
        [
            ("one", Ground),
            ("two", Ground),
            ("three", Ground),
            ("four", Ground),
            ("five", Ground),
            ("six", Ground),
            ("seven", Ground),
            ("moon", Sky),
            ("star", Sky),
        ]
        .map(|(id, p)| thing(id, p, 100))
        .to_vec()
    }

    fn out(save: &IglooSave, things: &[&Thing]) -> Vec<String> {
        shown(save, things).into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn it_is_bought_once_and_paid_for_once() {
        let mut things = stall();
        things[1].from = Some("2027-01-01".into());
        things[2].off = true;
        let all: Vec<&Thing> = things.iter().collect();
        let mut s = IglooSave {
            shells: 250u32.into(),
            ..Default::default()
        };
        assert!(buy(&mut s, "one", TODAY, &all));
        assert!(!buy(&mut s, "one", TODAY, &all), "a second click");
        assert!(!buy(&mut s, "two", TODAY, &all), "not yet");
        assert!(!buy(&mut s, "three", TODAY, &all), "off the stall");
        assert!(!buy(&mut s, "nothing", TODAY, &all));
        assert_eq!((s.shells, s.bought.len()), (150u32.into(), 1));
        assert!(buy(&mut s, "moon", TODAY, &all));
        assert!(!buy(&mut s, "four", TODAY, &all), "too dear");
        assert_eq!(
            (s.shells, out(&s, &all)),
            (50u32.into(), vec!["one".to_owned(), "moon".to_owned()])
        );
        assert_eq!(
            s.bought[0],
            Bought {
                id: "one".into(),
                name: "The one".into(),
                out: true
            }
        );
    }

    #[test]
    fn six_on_the_ground_and_one_in_the_sky() {
        let things = stall();
        let all: Vec<&Thing> = things.iter().collect();
        let mut s = IglooSave {
            shells: 1000u32.into(),
            ..Default::default()
        };
        for id in ["moon", "one", "two", "star", "three", "four", "five", "six"] {
            assert!(buy(&mut s, id, TODAY, &all));
        }
        assert_eq!(
            out(&s, &all),
            ["one", "two", "star", "three", "four", "five", "six"],
            "the sky has one"
        );
        assert!(buy(&mut s, "seven", TODAY, &all));
        assert_eq!(
            out(&s, &all),
            ["two", "star", "three", "four", "five", "six", "seven"],
            "the longest out goes in"
        );
        put_out(&mut s, "one", &all);
        assert_eq!(
            out(&s, &all),
            ["star", "three", "four", "five", "six", "seven", "one"]
        );
        put_away(&mut s, "star");
        put_out(&mut s, "moon", &all);
        assert_eq!(
            out(&s, &all),
            ["three", "four", "five", "six", "seven", "one", "moon"]
        );
        assert_eq!(s.bought.len(), 9);
    }

    #[test]
    fn it_stays_theirs_when_it_leaves_the_stall_and_when_the_stall_is_gone() {
        let mut things = stall();
        let mut s = IglooSave {
            shells: 100u32.into(),
            ..Default::default()
        };
        assert!(buy(
            &mut s,
            "one",
            TODAY,
            &things.iter().collect::<Vec<_>>()
        ));
        things[0].off = true;
        let all: Vec<&Thing> = things.iter().collect();
        assert!(has(&s, "one") && out(&s, &all) == ["one"]);
        put_away(&mut s, "one");
        put_out(&mut s, "one", &all);
        assert_eq!(
            out(&s, &all),
            ["one"],
            "off the stall, still theirs to put out"
        );
        assert!(out(&s, &[]).is_empty() && has(&s, "one") && s.bought[0].out);
    }

    #[test]
    fn a_save_is_read_leniently_and_never_twice() {
        let text = r#"{"bought": [{"id":"one","name":"One","out":true}, 7, {"id":"one","name":"Again"}, {"name":"no id"}, {"id":"two","name":"Two"}]}"#;
        let save: IglooSave = serde_json::from_str(text).unwrap();
        assert_eq!(
            save.bought
                .iter()
                .map(|b| (b.id.as_str(), b.out))
                .collect::<Vec<_>>(),
            [("one", true), ("two", false)]
        );
        let save: IglooSave = serde_json::from_str(r#"{"shells": 4, "bought": "?"}"#).unwrap();
        assert!(save.bought.is_empty() && save.shells == 4u32);
    }
}
