//! What stands where in the player's yard on Home: the one place that says it.
//! Every bought thing has a place of its own (`home`); where Arrange moved one
//! to is kept in `IglooSave::places`. Whatever a save says, no two things ever
//! stand in one place.

use std::collections::BTreeMap;

use banada_core::{
    stall::{Place, Thing as Stalled},
    village::Decor,
};
use banada_ui::{
    scene::spots::{Room, Spot},
    Item,
};
use serde::{Deserialize, Deserializer};

use super::{finishes, market, save::IglooSave, stall, village};

/// Where things were moved to, by `Thing::key`. No entry: its own place.
pub type Places = BTreeMap<String, Spot>;

/// Something of the player's that stands on the ground.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Thing {
    /// From the Snow Market or the village.
    Own(finishes::Thing),
    /// From the owner's stall, by its id.
    Stall(String),
}

/// The place that is this thing's own. `None`: it doesn't stand in the yard
/// (worn, in the sky, on an igloo and so on).
pub fn home(thing: finishes::Thing) -> Option<Spot> {
    Some(match thing {
        finishes::Thing::Item(item) => match item {
            Item::Sled => Spot::Sled,
            Item::Snowman => Spot::Snowman,
            Item::FishingHole => Spot::FishingHole,
            Item::IceRink => Spot::IceRink,
            Item::Mailbox => Spot::Mailbox,
            Item::Snowdrops => Spot::Snowdrops,
            Item::Campfire => Spot::Campfire,
            _ => return None,
        },
        finishes::Thing::Decor(decor) => match decor {
            Decor::Flag => Spot::Flag,
            Decor::Spruce => Spot::Spruce,
            Decor::SnowLantern => Spot::SnowLantern,
            Decor::Stones => Spot::Stones,
            Decor::Chair => Spot::Chair,
            Decor::FishRack => Spot::FishRack,
            Decor::Fort => Spot::Fort,
            _ => return None,
        },
    })
}

/// The thing whose own place this is; `None`: one of the free ones.
pub fn belongs(spot: Spot) -> Option<finishes::Thing> {
    finishes::Thing::all().find(|t| home(*t) == Some(spot))
}

impl Thing {
    fn key(&self) -> String {
        match self {
            Thing::Own(thing) => thing.key(),
            Thing::Stall(id) => format!("stall:{id}"),
        }
    }

    /// Its own place. What is from the owner's stall has none, and takes a
    /// free one.
    pub fn home(&self) -> Option<Spot> {
        match self {
            Thing::Own(thing) => home(*thing),
            Thing::Stall(_) => None,
        }
    }

    fn room(&self) -> Room {
        self.home().map_or(Room::Small, Spot::room)
    }

    fn fits(&self, spot: Spot) -> bool {
        self.home().is_none_or(|home| spot.holds(home))
    }
}

/// Everything of the player's that can stand in the yard, each with whether it
/// is out. `things`: the owner's stall, as far as it can be drawn.
pub fn owned(save: &IglooSave, things: &[&Stalled]) -> Vec<(Thing, bool)> {
    let items = save
        .owned
        .iter()
        .map(|i| (finishes::Thing::Item(*i), save.uses(*i)));
    let decor = save
        .village
        .owned
        .iter()
        .map(|d| (finishes::Thing::Decor(*d), save.village.uses(*d)));
    let mut all: Vec<(Thing, bool)> = items
        .chain(decor)
        .filter(|(t, _)| home(*t).is_some())
        .map(|(t, out)| (Thing::Own(t), out))
        .collect();
    let out = stall::shown(save, things);
    for bought in &save.bought {
        if things
            .iter()
            .any(|t| t.id == bought.id && t.place() == Some(Place::Ground))
        {
            all.push((
                Thing::Stall(bought.id.clone()),
                out.iter().any(|(id, _)| *id == bought.id),
            ));
        }
    }
    all
}

fn out(save: &IglooSave, things: &[&Stalled]) -> Vec<Thing> {
    owned(save, things)
        .into_iter()
        .filter_map(|(thing, out)| out.then_some(thing))
        .collect()
}

/// Where each of the things that are out stands.
pub fn standing(save: &IglooSave, things: &[&Stalled]) -> Vec<(Thing, Spot)> {
    assign(&save.places, &out(save, things))
}

/// Those that need the most room choose first. Among equals, what was moved
/// goes where it was put; then each takes its own place, or else the first
/// free one that holds it.
fn assign(places: &Places, things: &[Thing]) -> Vec<(Thing, Spot)> {
    let mut standing: Vec<(Thing, Spot)> = Vec::new();
    for room in [Room::Rink, Room::Large, Room::Medium, Room::Small] {
        for moved in [true, false] {
            for thing in things.iter().filter(|t| t.room() == room) {
                if standing.iter().any(|(t, _)| t == thing) {
                    continue;
                }
                let free =
                    |spot: &Spot| thing.fits(*spot) && standing.iter().all(|(_, at)| at != spot);
                let spot = if moved {
                    places.get(&thing.key()).copied().filter(free)
                } else {
                    thing
                        .home()
                        .filter(free)
                        .or_else(|| Spot::FREE.iter().chain(Spot::ALL).copied().find(free))
                };
                if let Some(spot) = spot {
                    standing.push((thing.clone(), spot));
                }
            }
        }
    }
    standing
}

/// How everything would stand with `thing` at `spot`, whoever is there taking
/// its place. `None`: it can't go there.
fn moved(
    save: &IglooSave,
    things: &[&Stalled],
    thing: &Thing,
    spot: Spot,
) -> Option<Vec<(Thing, Spot)>> {
    let mut all = out(save, things);
    if !all.contains(thing) {
        all.push(thing.clone());
    }
    let mut standing = assign(&save.places, &all);
    let mine = standing.iter().position(|(t, _)| t == thing)?;
    let from = standing[mine].1;
    if !thing.fits(spot) {
        return None;
    }
    if let Some((other, at)) = standing
        .iter_mut()
        .find(|(t, at)| *at == spot && t != thing)
    {
        if !other.fits(from) {
            return None;
        }
        *at = from;
    }
    standing[mine].1 = spot;
    Some(standing)
}

/// Could `thing`, out or not, be put at `spot`?
pub fn can_go(save: &IglooSave, things: &[&Stalled], thing: &Thing, spot: Spot) -> bool {
    moved(save, things, thing, spot).is_some()
}

/// Move a thing that is out. Where another stands they change places, if both
/// fit; otherwise nothing happens.
pub fn move_to(save: &mut IglooSave, things: &[&Stalled], thing: &Thing, spot: Spot) -> bool {
    if !out(save, things).contains(thing) {
        return false;
    }
    let Some(standing) = moved(save, things, thing, spot) else {
        return false;
    };
    // What was put away gives up a place somebody else now has.
    save.places
        .retain(|_, place| standing.iter().all(|(_, at)| at != place));
    // Every place is written down, so that nothing else shifts later.
    for (thing, at) in standing {
        if thing.home() == Some(at) {
            save.places.remove(&thing.key());
        } else {
            save.places.insert(thing.key(), at);
        }
    }
    true
}

/// Put a bought thing out, or away.
pub fn set_out(save: &mut IglooSave, things: &[&Stalled], thing: &Thing, wanted: bool) {
    match thing {
        Thing::Own(finishes::Thing::Item(item)) if save.uses(*item) != wanted => {
            market::toggle(save, *item)
        }
        Thing::Own(finishes::Thing::Decor(decor)) if save.village.uses(*decor) != wanted => {
            village::toggle(save, *decor);
        }
        Thing::Own(_) => {}
        Thing::Stall(id) if wanted => stall::put_out(save, id, things),
        Thing::Stall(id) => stall::put_away(save, id),
    }
}

/// Something done in Arrange.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    Move(Thing, Spot),
    /// Put it out, at a place if one was picked.
    Out(Thing, Option<Spot>),
    Away(Thing),
}

impl Change {
    pub fn apply(&self, save: &mut IglooSave, things: &[&Stalled]) {
        match self {
            Change::Move(thing, spot) => {
                move_to(save, things, thing, *spot);
            }
            Change::Out(thing, spot) => {
                set_out(save, things, thing, true);
                if let Some(spot) = spot {
                    move_to(save, things, thing, *spot);
                }
            }
            Change::Away(thing) => set_out(save, things, thing, false),
        }
    }
}

/// A place this Banada doesn't know is left out, never the igloo.
pub(super) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Places, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, spot)| Some((key.clone(), Spot::deserialize(spot).ok()?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::stall::tests::thing;

    fn own(item: Item) -> Thing {
        Thing::Own(finishes::Thing::Item(item))
    }

    fn decor(decor: Decor) -> Thing {
        Thing::Own(finishes::Thing::Decor(decor))
    }

    /// Everything bought, and all of it out.
    fn everything() -> IglooSave {
        let mut save = IglooSave {
            owned: Item::ALL.to_vec(),
            out: Item::ALL.to_vec(),
            ..Default::default()
        };
        (save.village.owned, save.village.out) = (Decor::ALL.to_vec(), Decor::ALL.to_vec());
        save
    }

    fn at(save: &IglooSave, things: &[&Stalled], thing: &Thing) -> Option<Spot> {
        standing(save, things)
            .into_iter()
            .find(|(t, _)| t == thing)
            .map(|(_, s)| s)
    }

    /// All of them are somewhere they fit, and nowhere twice.
    fn sound(save: &IglooSave, things: &[&Stalled]) {
        let all = standing(save, things);
        assert_eq!(all.len(), out(save, things).len(), "{:?}", save.places);
        for (n, (thing, spot)) in all.iter().enumerate() {
            assert!(thing.fits(*spot), "{thing:?} at {spot:?}");
            assert!(
                all[n + 1..].iter().all(|(_, other)| other != spot),
                "two at {spot:?}"
            );
        }
    }

    #[test]
    fn every_thing_that_stands_has_a_place_of_its_own() {
        let ground = Item::ALL.iter().copied().filter(|i| i.on_the_ground());
        assert!(ground
            .clone()
            .all(|i| home(finishes::Thing::Item(i)).is_some()));
        let mut all: Vec<Spot> = finishes::Thing::all().filter_map(home).collect();
        let many = all.len();
        assert_eq!(
            many,
            ground.count()
                + Decor::ALL
                    .iter()
                    .filter(|d| d.place() == banada_core::village::Place::Spot && !d.on_igloo())
                    .count()
        );
        all.sort();
        all.dedup();
        assert_eq!(all.len(), many, "no two share one");
        assert_eq!(
            all,
            Spot::ALL
                .iter()
                .copied()
                .filter(|s| !s.is_free())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn an_old_save_shows_what_was_out_each_in_its_own_place() {
        let text = r#"{"owned":["sled","snowman","mailbox"],"out":["sled","mailbox"],"village":{"owned":["flag","chair"],"out":["chair"]}}"#;
        let save: IglooSave = serde_json::from_str(text).unwrap();
        assert!(save.places.is_empty());
        assert_eq!(
            standing(&save, &[]),
            [
                (own(Item::Sled), Spot::Sled),
                (decor(Decor::Chair), Spot::Chair),
                (own(Item::Mailbox), Spot::Mailbox)
            ]
        );
        assert_eq!(
            owned(&save, &[]).iter().filter(|(_, out)| !out).count(),
            2,
            "the rest stays away"
        );
    }

    #[test]
    fn everything_owned_can_be_out_at_once() {
        let things: Vec<Stalled> = (0..7)
            .map(|n| thing(&format!("t{n}"), Place::Ground, 1))
            .collect();
        let all: Vec<&Stalled> = things.iter().collect();
        let mut save = everything();
        for t in &things {
            save.bought.push(stall::Bought {
                id: t.id.clone(),
                name: t.name.clone(),
                out: false,
            });
            stall::put_out(&mut save, &t.id, &all);
        }
        sound(&save, &all);
        assert_eq!(
            standing(&save, &all).len(),
            7 + 7 + 6,
            "the oldest of the stall's went in"
        );
        assert_eq!(at(&save, &all, &Thing::Stall("t0".into())), None);
        for (n, spot) in Spot::FREE.into_iter().enumerate() {
            assert_eq!(
                at(&save, &all, &Thing::Stall(format!("t{}", n + 1))),
                Some(spot),
                "in order"
            );
        }
    }

    #[test]
    fn moving_swaps_where_both_fit_and_is_kept() {
        let mut save = everything();
        assert!(move_to(&mut save, &[], &own(Item::Sled), Spot::Chair));
        assert_eq!(
            (
                at(&save, &[], &own(Item::Sled)),
                at(&save, &[], &decor(Decor::Chair))
            ),
            (Some(Spot::Chair), Some(Spot::Sled))
        );
        // An empty place, which it leaves again for its own.
        assert!(move_to(&mut save, &[], &decor(Decor::Flag), Spot::Free2));
        assert_eq!(at(&save, &[], &decor(Decor::Flag)), Some(Spot::Free2));
        assert!(move_to(&mut save, &[], &decor(Decor::Flag), Spot::Flag));
        assert!(move_to(&mut save, &[], &own(Item::Sled), Spot::Sled));
        assert!(
            save.places.is_empty(),
            "everything is home: {:?}",
            save.places
        );
        sound(&save, &[]);
    }

    #[test]
    fn what_is_too_big_stays_where_it_is() {
        let mut save = everything();
        let before = save.clone();
        assert!(
            !can_go(&save, &[], &decor(Decor::Spruce), Spot::Free1),
            "a spruce on a middling place"
        );
        assert!(!move_to(&mut save, &[], &own(Item::IceRink), Spot::Spruce));
        // The spruce would take the snowman, which has no room for it.
        assert!(!move_to(&mut save, &[], &own(Item::Snowman), Spot::Spruce));
        assert_eq!(save, before);
        save.out.retain(|i| *i != Item::Sled);
        assert!(
            !move_to(&mut save, &[], &own(Item::Sled), Spot::Free1),
            "not out"
        );
    }

    #[test]
    fn a_thing_coming_out_finds_room_wherever_others_were_moved() {
        let mut save = everything();
        // A sled where the spruce goes, and stones where the sled goes.
        save.places = [
            ("item:sled".to_owned(), Spot::Spruce),
            ("decor:stones".to_owned(), Spot::Sled),
        ]
        .into();
        sound(&save, &[]);
        assert_eq!(
            at(&save, &[], &decor(Decor::Spruce)),
            Some(Spot::Spruce),
            "the bigger one has its own"
        );
        assert_eq!(at(&save, &[], &own(Item::Sled)), Some(Spot::Sled));
        save.village.out.retain(|d| *d != Decor::Spruce);
        assert_eq!(
            at(&save, &[], &own(Item::Sled)),
            Some(Spot::Spruce),
            "and gives it back to whoever was there"
        );
    }

    #[test]
    fn a_save_with_nonsense_in_it_still_never_stacks_two() {
        let text = r#"{"places":{"item:sled":"free1","item:snowman":"free1","decor:flag":"nowhere","decor:spruce":"free4","item:ice_rink":"sled","what":7}}"#;
        let mut save = everything();
        save.places = serde_json::from_str::<IglooSave>(text).unwrap().places;
        assert_eq!(save.places.len(), 4, "unknown places are dropped");
        sound(&save, &[]);
        assert_eq!(standing(&save, &[]), standing(&save, &[]));
        assert!(serde_json::from_str::<IglooSave>(r#"{"places":3}"#)
            .unwrap()
            .places
            .is_empty());
    }

    #[test]
    fn put_out_at_a_place_and_put_away() {
        let mut save = everything();
        save.out.retain(|i| *i != Item::Campfire);
        Change::Out(own(Item::Campfire), Some(Spot::Free1)).apply(&mut save, &[]);
        assert_eq!(at(&save, &[], &own(Item::Campfire)), Some(Spot::Free1));
        Change::Away(own(Item::Campfire)).apply(&mut save, &[]);
        assert!(!save.uses(Item::Campfire));
        Change::Out(own(Item::Campfire), None).apply(&mut save, &[]);
        assert_eq!(
            at(&save, &[], &own(Item::Campfire)),
            Some(Spot::Free1),
            "where it was left"
        );
    }
}
