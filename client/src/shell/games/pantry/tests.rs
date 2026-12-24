use super::*;
use crate::services::village::Village;

fn fits(what: &str, moves: bool, says: Option<&str>, set: impl Fn(&mut IglooSave)) {
    let mut settings = crate::shell::games::tests::settings();
    settings.update(|s| (s.buddy.name, s.buddy.days) = ("Bartholomew Snowdrop".into(), 40));
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| set(s));
    let (mut notes, mut village) = (Notifications::default(), Village::default());
    let mut page = Pantry { says: says.map(str::to_owned), ..Default::default() };
    crate::shell::sizes::fits(what, |ui| {
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves, village: &mut village };
        page.show(ui, &mut desk);
    });
}

#[test]
fn the_pantry_fits_every_window() {
    fits("an ordinary day", true, None, |s| (s.shells, s.sardines, s.salmon, s.jellies, s.jar, s.fed) = (Shells::from(1285u32), 4, 3, 3, 23, 2));
    fits("nothing to feed, nothing to pay with", true, None, |s| s.shells = 0u32.into());
    fits("all learned, a bonus, the favourite found", false, Some("Bartholomew Snowdrop looks at you, then at the shelf, then at you."), |s| {
        (s.shells, s.sardines, s.salmon, s.jellies, s.jar, s.fed) = (Shells::PURSE, 999, 999, 999, 240, 5);
        (s.bonus, s.favourite_known) = (true, true);
    });
}
