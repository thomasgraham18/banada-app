use super::*;
use crate::services::{notify::Notifications, village::Village};

#[test]
fn a_pot_says_its_shells_and_names_and_why_a_chip_is_out_of_reach() {
    let pot = |put, names: &[&str]| Pot { put, names: names.iter().map(|n| (*n).to_owned()).collect() };
    let some = pot(1240, &["Sam", "Jo"]);
    assert_eq!(pot_words(Project::Arch, Some(&some)), "1,240 / 2,000");
    assert_eq!(pot_words(Project::Arch, None), "Pot of 2,000");
    assert_eq!(names_line(Some(&some)), "Chipped in: Sam, Jo");
    assert_eq!(names_line(Some(&pot(0, &[]))), "Nobody has chipped in yet.");
    assert_eq!(names_line(None), "");
    assert_eq!(chips(Project::Arch, Some(&some))[3].2, 760);
    assert_eq!(purse_words(Project::Arch, Some(&some), 760), None);
    assert_eq!(purse_words(Project::Arch, Some(&some), 759).unwrap(), "Not enough shells for the rest.");
    assert_eq!(purse_words(Project::Arch, Some(&some), 60).unwrap(), "Not enough shells for 100 or the rest.");
    assert_eq!(purse_words(Project::Arch, Some(&some), 3).unwrap(), "7 shells more to chip in.");
    // Six left: the rest is the smallest.
    assert_eq!(purse_words(Project::Arch, Some(&pot(1994, &[])), 8).unwrap(), "Not enough shells for 10, 50 or 100.");
}

/// Each of the village's shelves, with nothing and with everything.
#[test]
fn the_village_fits_every_window() {
    let mut settings = crate::shell::games::tests::settings();
    settings.update(|s| (s.buddy.name, s.buddy.days) = ("Bartholomew Snowdrop".into(), 40));
    let mut notes = Notifications::default();
    let mut igloo = Igloo::open(None, "x");
    let mut village = Village::default();
    for rich in [false, true] {
        if rich {
            igloo.update(|s| {
                s.shells = Shells::PURSE;
                rules::test_everything(&mut s.village);
                s.village.built = Project::ALL.to_vec();
                s.village.raised = banada_core::village::Goal::ALL.to_vec();
                s.today.wished = true;
                s.village.last_wish = Some(0);
                for thing in Thing::all() {
                    s.finishes.insert(thing.key(), finishes::Finished { best: 2, shown: 1 });
                }
            });
        }
        for sub in [Sub::Spot, Sub::Sky, Sub::Once, Sub::Projects, Sub::Raise] {
            let mut market = super::super::market::Market::default();
            market.show_village_at(sub);
            crate::shell::sizes::fits(&format!("The village, {sub:?}, rich {rich}"), |ui| {
                let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut village };
                market.show(ui, &mut desk, &Default::default());
            });
        }
    }
}
