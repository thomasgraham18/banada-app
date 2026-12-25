//! The village's pots in words: what is in one, first names, and what can be
//! chipped in. Never who gave what.

use banada_core::village::{Pot, Project};

use super::*;

/// How many first names are said before "and 3 more".
const NAMED: usize = 3;
/// The amounts to chip in; the last is whatever is left.
pub(super) const AMOUNTS: [&str; 4] = ["10", "50", "100", "Rest"];

/// "1,240 / 2,000", or only what it takes while the site can't say what is in
/// it.
pub(super) fn words(project: Project, pot: Option<&Pot>) -> String {
    let goal = Shells::from(project.pot()).words();
    match pot {
        Some(pot) => format!("{} / {goal}", Shells::from(pot.put.min(project.pot())).words()),
        None => format!("Pot of {goal}"),
    }
}

/// Who chipped in, by first name. Nothing while nobody has.
pub(super) fn who(pot: Option<&Pot>) -> String {
    let names = pot.map_or(&[][..], |p| p.names.as_slice());
    match names.len() {
        0 => String::new(),
        n if n > NAMED => format!("Chipped in: {} and {} more", names[..NAMED].join(", "), n - NAMED),
        _ => format!("Chipped in: {}", names.join(", ")),
    }
}

pub(super) fn share(project: Project, pot: Option<&Pot>) -> f32 {
    pot.map_or(0.0, |p| p.put.min(project.pot()) as f32 / project.pot() as f32)
}

/// How many shells the amount `n` of `AMOUNTS` is.
pub(super) fn amount(project: Project, pot: Option<&Pot>, n: usize) -> u32 {
    match n {
        0 => 10,
        1 => 50,
        2 => 100,
        _ => project.pot().saturating_sub(pot.map_or(0, |p| p.put)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pot_says_its_shells_and_first_names() {
        let pot = |put, names: &[&str]| Pot { put, names: names.iter().map(|n| (*n).to_owned()).collect() };
        let some = pot(1240, &["Sam", "Jo"]);
        assert_eq!(words(Project::Arch, Some(&some)), "1,240 / 2,000");
        assert_eq!(words(Project::Arch, None), "Pot of 2,000");
        assert_eq!(who(Some(&some)), "Chipped in: Sam, Jo");
        assert_eq!(who(Some(&pot(9, &["Sam", "Jo", "Kim", "Lee", "Max"]))), "Chipped in: Sam, Jo, Kim and 2 more");
        assert_eq!((who(Some(&pot(0, &[]))), who(None)), (String::new(), String::new()));
        assert_eq!([0, 1, 2, 3].map(|n| amount(Project::Arch, Some(&some), n)), [10, 50, 100, 760]);
        // The site may say more than the pot takes.
        assert_eq!(share(Project::Arch, Some(&pot(9999, &[]))), 1.0);
        assert_eq!(amount(Project::Arch, Some(&pot(9999, &[])), 3), 0);
    }
}
