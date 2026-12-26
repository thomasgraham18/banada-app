use banada_core::{buddy::Gift, pretend::Chosen};

use super::*;

fn card() -> Card {
    Card {
        name: "Pixel".into(),
        buddy: Buddy::of("x"),
        days: 2,
        hat: None,
        best: 0,
        extra: 0,
        feats: vec![],
        grown: None,
        night: None,
        worn: None,
        pulse: Vec::new(),
        deck: None,
        camo: None,
    }
}

fn row() -> Row {
    Row {
        key: "k".into(),
        card: Some(card()),
        purse: Some(Purse { shells: 10u32.into(), sardines: 3, ..Purse::default() }),
        pc: None,
        hatched: 0,
        hats: vec!["toque".into()],
        reroll: None,
        visits: 0,
        spot: Vec::new(),
        last: 0,
        gifts: vec![],
        standing: Some(Standing { level: 7, prestige: 1, ..Standing::default() }),
    }
}

fn draft(own: bool) -> Draft {
    Draft::new(Base::of(&row(), own))
}

fn other_glow(d: &Draft) -> Glow {
    let now = d.look.as_ref().unwrap().glow;
    Glow::ALL.iter().copied().find(|g| *g != now).unwrap()
}

#[test]
fn only_what_was_changed_is_sent() {
    let mut d = draft(false);
    assert_eq!((d.changes().len(), d.gift()), (0, None));
    let glow = other_glow(&d);
    d.look.as_mut().unwrap().glow = glow;
    let edit = d.gift().unwrap().edit.unwrap();
    assert_eq!(edit.buddy.unwrap().glow, glow);
    assert_eq!((edit.name, edit.set_stage, edit.hats, edit.night, edit.worn, edit.purse), (None, false, None, None, None, None));
    // Amounts travel in the same gift.
    d.igloo.put_treat(Amount::Sardines, -9, d.base.purse.as_ref());
    d.igloo.shells = "2".into();
    let gift = d.gift().unwrap();
    assert_eq!((gift.sardines, gift.shells), (-3, ShellChange { less: false, by: Shells::pow10(6).times(2) }));
    assert!(gift.edit.is_some());
}

#[test]
fn each_change_can_be_undone() {
    let mut d = draft(true);
    let glow = other_glow(&d);
    d.look.as_mut().unwrap().glow = glow;
    d.look.as_mut().unwrap().name = "Mochi".into();
    d.wear(Some(Hat::ALL[1]));
    d.pick_age(Age::Look(2));
    d.level(30);
    d.igloo.put_treat(Amount::Salmon, 4, None);
    d.thing(Item::ALL[0]);
    let list = d.changes();
    assert_eq!(list.len(), 7, "{list:?}");
    for (part, _) in list {
        d.undo(part);
    }
    assert_eq!(d, draft(true));
    d.level(30);
    d.clear();
    assert_eq!(d, draft(true));
}

#[test]
fn the_owners_looks_and_rank_are_worn_for_show() {
    let mut d = draft(true);
    d.pick_animal(None);
    d.pick_age(Age::Look(3));
    d.prestige(10);
    d.master(4);
    let edit = d.gift().unwrap().edit.unwrap();
    let worn = edit.worn.unwrap();
    assert!(worn.alien);
    assert_eq!((worn.look, worn.rank.unwrap().prestige, worn.rank.unwrap().master), (3, 10, 4));
    // The real animal, age and standing are left alone.
    assert_eq!((edit.buddy, edit.set_stage, edit.night), (None, false, None));

    // Wearing it, then taking it all off.
    let mut on = row();
    on.card.as_mut().unwrap().worn = Some(worn);
    let mut d = Draft::new(Base::of(&on, true));
    d.pick_animal(Some(card().buddy.species));
    d.pick_age(Age::Real);
    d.back_to_real_rank();
    d.look.as_mut().unwrap().rank.branch = None;
    assert_eq!(d.gift().unwrap().edit.unwrap().worn, Some(Worn::default()));

    // A friend is never sent any of it.
    let mut d = draft(false);
    d.level(30);
    assert_eq!(d.gift(), None);
}

#[test]
fn an_ordinary_age_takes_a_look_off() {
    let mut d = draft(true);
    d.pick_age(Age::Look(1));
    assert!(d.look.as_ref().unwrap().starborn());
    d.pick_age(Age::Stage(Stage::Hatchling));
    let look = d.look.as_ref().unwrap();
    assert_eq!((look.look, look.night), (0, false));
    d.pick_age(Age::Starborn);
    assert_eq!(d.gift().unwrap().edit.unwrap().night, Some(true));
}

#[test]
fn set_exactly_and_give_or_take_are_never_both_sent() {
    let mut d = draft(false);
    d.igloo.shells = "5".into();
    d.igloo.put_treat(Amount::Jellies, 2, None);
    d.igloo.exact = true;
    // Switched over with nothing set: nothing of the typed amounts goes.
    assert_eq!(d.gift(), None);
    d.igloo.set_shells = "1234".into();
    d.igloo.put_set(Amount::Sardines, 8);
    d.thing(Item::ALL[0]);
    let gift = d.gift().unwrap();
    assert!(gift.shells.is_zero() && gift.jellies == 0 && gift.give.is_empty());
    let purse = gift.edit.unwrap().purse.unwrap();
    assert_eq!((purse.shells, purse.sardines), (1234u32.into(), 8));
    assert_eq!(purse.owned, [word(Item::ALL[0])]);
    d.igloo.exact = false;
    let gift = d.gift().unwrap();
    assert_eq!((gift.jellies, gift.edit), (2, None));
    assert_eq!(gift.give, [word(Item::ALL[0])]);
}

#[test]
fn what_is_still_on_its_way_counts_as_made() {
    let mut on = row();
    let mut first = draft(false);
    first.look.as_mut().unwrap().name = "Mochi".into();
    on.gifts = vec![(first.gift().unwrap(), false)];
    let base = Base::of(&on, false);
    assert_eq!(base.look.as_ref().unwrap().name, "Mochi");
    // A draft that was open meanwhile has nothing left to send.
    first.rebase(base);
    assert_eq!(first.gift(), None);
}

#[test]
fn a_gift_reads_like_a_sentence() {
    let g = Gift { shells: 50.into(), sardines: -1, jellies: 2, give: vec!["bow_tie".into()], take: vec!["sled".into()], ..Gift::default() };
    assert_eq!(describe(&g), "+50 shells, \u{2212}1 sardine, +2 aurora jellies, gives Bow tie, takes Little sled");
}

#[test]
fn shells_are_typed_with_a_size_up_to_a_full_purse() {
    let mut d = draft(false);
    (d.igloo.shells, d.igloo.unit, d.igloo.less) = ("2.5".into(), 3, true);
    assert_eq!(d.igloo.change(), Some(ShellChange { less: true, by: Shells::pow10(8).times(25) }));
    d.igloo.shells = "lots".into();
    assert_eq!((d.igloo.change(), d.gift()), (None, None));
    d.igloo.exact = true;
    d.igloo.set_shells = "9".repeat(199);
    assert_eq!(d.igloo.exact_shells(Shells::ZERO), Shells::PURSE);
    assert_eq!(words(1_500u32.into()), "1,500");
}

#[test]
fn the_pretend_friend_goes_to_the_app_and_back() {
    let mut d = Draft::new(pretend_base());
    d.pick_animal(None);
    d.pick_age(Age::Look(2));
    let told = chosen(d.look.as_ref().unwrap(), Extras { wear: None, crown: 1 });
    assert_eq!((told.alien, told.species, told.starborn, told.stage, told.look, told.crown), (true, UNDER_ALIEN, true, Stage::Elder, 2, 1));
    assert_eq!(told.branch, Some(Branch::Army).filter(|b| *b != Branch::of(UNDER_ALIEN)));
    let text = serde_json::to_string(&told).unwrap();
    assert_eq!(serde_json::from_str::<Chosen>(&text).unwrap(), told);
}
