//! What is about to happen, spelled out before anything runs: the page
//! shows a `Plan` and only its button starts it.

use banada_core::winutil::{Item, Kind, Lists, Undo};

use super::{
    run::{Step, StepKind, RESTORE_POINT},
    Picks,
};

/// WinUtil's Windows Update buttons. They are part of its window, not of
/// its lists, so their names and descriptions are Banada's.
pub const UPDATE_MODES: [(&str, &str, &str); 3] = [
    (
        "WPFUpdatesdefault",
        "Windows' own settings",
        "Updates work the way Windows does it by itself. Also undoes the two below.",
    ),
    (
        "WPFUpdatessecurity",
        "Security first",
        "Chris's recommended settings: security updates soon, big feature updates much later.",
    ),
    (
        "WPFUpdatesdisable",
        "Turn updates off",
        "Not recommended: without security updates this PC gets less safe every month.",
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub title: String,
    /// The button that starts it.
    pub go: String,
    /// What will be done, in groups: heading and names.
    pub groups: Vec<(String, Vec<String>)>,
    /// Things to know first.
    pub warnings: Vec<String>,
    pub steps: Vec<Step>,
    /// Make a restore point first; `None` where it makes no sense.
    pub restore_point: Option<bool>,
}

impl Plan {
    /// The steps to run, the restore point first.
    pub fn all_steps(&self) -> Vec<Step> {
        let restore = (self.restore_point == Some(true)).then(|| {
            Step::new(
                StepKind::Tweaks,
                vec![RESTORE_POINT.into()],
                "Making a restore point",
            )
        });
        restore
            .into_iter()
            .chain(self.steps.iter().cloned())
            .collect()
    }
}

/// A restore point can be offered (this release still has that tweak).
fn restore_offer(lists: &Lists) -> Option<bool> {
    lists
        .tweaks
        .iter()
        .any(|t| t.key == RESTORE_POINT)
        .then_some(true)
}

fn picked<'a>(picks: &'a Picks, items: &'a [Item]) -> impl Iterator<Item = &'a Item> {
    items
        .iter()
        .filter(|i| i.kind == Kind::Tick && picks.ticked.contains(&i.key))
}

fn keys(items: &[&Item]) -> Vec<String> {
    items.iter().map(|i| i.key.clone()).collect()
}

fn names(items: &[&Item]) -> Vec<String> {
    items.iter().map(|i| i.name.clone()).collect()
}

/// Everything chosen, in the order it runs. `None` if nothing is.
pub fn apply(picks: &Picks, lists: &Lists) -> Option<Plan> {
    let mut groups = Vec::new();
    let mut steps = Vec::new();
    let mut warnings = Vec::new();

    let ticked: Vec<&Item> = picked(picks, &lists.tweaks).collect();
    let tweaks: Vec<&Item> = ticked
        .iter()
        .copied()
        .filter(|t| t.key != RESTORE_POINT)
        .collect();
    if !tweaks.is_empty() {
        let risky = tweaks.iter().filter(|t| t.caution).count();
        if risky > 0 {
            warnings.push(format!(
                "{risky} of the tweaks are marked \"Caution\": they can break things."
            ));
        }
        let lasting: Vec<&str> = tweaks
            .iter()
            .filter(|t| t.undo != Undo::Yes)
            .map(|t| t.name.as_str())
            .collect();
        if !lasting.is_empty() {
            warnings.push(format!(
                "Can't be fully undone here: {}.",
                lasting.join(", ")
            ));
        }
        groups.push(("Tweaks".to_owned(), names(&tweaks)));
        steps.push(Step::new(
            StepKind::Tweaks,
            keys(&tweaks),
            "Applying tweaks",
        ));
    }

    let toggles = |on: bool| -> Vec<&Item> {
        lists
            .tweaks
            .iter()
            .filter(|t| t.kind == Kind::Toggle && picks.toggles.get(&t.key) == Some(&on))
            .collect()
    };
    for (on, heading, kind) in [
        (true, "Turn on", StepKind::TogglesOn),
        (false, "Turn off", StepKind::Undo),
    ] {
        let items = toggles(on);
        if !items.is_empty() {
            groups.push((heading.to_owned(), names(&items)));
            steps.push(Step::new(kind, keys(&items), "Changing preferences"));
        }
    }

    for item in &lists.tweaks {
        let (Kind::Choice(options), Some(choice)) = (&item.kind, picks.choices.get(&item.key))
        else {
            continue;
        };
        if !options.contains(choice) {
            continue;
        }
        let kind = if item.key == "WPFchangedns" {
            StepKind::Dns
        } else {
            StepKind::Choice
        };
        let name = item.name.trim_end_matches("- Set to:").trim();
        groups.push((name.to_owned(), vec![choice.replace('_', " ")]));
        steps.push(
            Step::new(kind, vec![item.key.clone()], &format!("Setting {name}")).with_value(choice),
        );
    }

    let features: Vec<&Item> = picked(picks, &lists.features).collect();
    if !features.is_empty() {
        groups.push(("Windows features".to_owned(), names(&features)));
        steps.push(Step::new(
            StepKind::Features,
            keys(&features),
            "Adding Windows features",
        ));
    }

    // The restore point is for changes to Windows; installing apps alone
    // doesn't need one, unless it was ticked by hand.
    let changes_windows = !steps.is_empty();

    let built_in: Vec<_> = lists
        .built_in
        .iter()
        .filter(|b| picks.ticked.contains(&b.key))
        .collect();
    if !built_in.is_empty() {
        groups.push((
            "Remove from Windows".to_owned(),
            built_in.iter().map(|b| b.name.clone()).collect(),
        ));
        let keys = built_in.iter().map(|b| b.key.clone()).collect();
        steps.push(Step::new(
            StepKind::RemoveBuiltIn,
            keys,
            "Removing built-in apps",
        ));
    }

    let apps: Vec<_> = lists
        .apps
        .iter()
        .filter(|a| a.installable && picks.ticked.contains(&a.key))
        .collect();
    if !apps.is_empty() {
        groups.push((
            "Install or update".to_owned(),
            apps.iter().map(|a| a.name.clone()).collect(),
        ));
        steps.push(Step::new(
            StepKind::Install,
            apps.iter().map(|a| a.key.clone()).collect(),
            "Installing apps",
        ));
    }

    let by_hand = ticked.len() > tweaks.len();
    if steps.is_empty() && !by_hand {
        return None;
    }
    Some(Plan {
        title: "This is what will happen".into(),
        go: "Apply".into(),
        groups,
        warnings,
        steps,
        restore_point: restore_offer(lists)
            .map(|_| changes_windows || !built_in.is_empty() || by_hand),
    })
}

/// Take back the ticked tweaks that can be.
pub fn undo(picks: &Picks, lists: &Lists) -> Option<Plan> {
    let (can, cannot): (Vec<&Item>, Vec<&Item>) = picked(picks, &lists.tweaks)
        .filter(|t| t.key != RESTORE_POINT)
        .partition(|t| t.undo != Undo::No);
    if can.is_empty() {
        return None;
    }
    let mut warnings = vec![
        "This puts back Windows' usual settings, which may not be what you had before the tweak."
            .to_owned(),
    ];
    if !cannot.is_empty() {
        warnings.push(format!(
            "Can't be undone, so left as they are: {}.",
            names(&cannot).join(", ")
        ));
    }
    let partly: Vec<&str> = can
        .iter()
        .filter(|t| t.undo == Undo::Partly)
        .map(|t| t.name.as_str())
        .collect();
    if !partly.is_empty() {
        warnings.push(format!(
            "Only partly undone (what they removed stays gone): {}.",
            partly.join(", ")
        ));
    }
    Some(Plan {
        title: "Undo these tweaks?".into(),
        go: "Undo".into(),
        groups: vec![("Undo".into(), names(&can))],
        warnings,
        steps: vec![Step::new(StepKind::Undo, keys(&can), "Undoing tweaks")],
        restore_point: restore_offer(lists),
    })
}

/// Remove the ticked apps from this PC.
pub fn uninstall(picks: &Picks, lists: &Lists) -> Option<Plan> {
    let apps: Vec<_> = lists
        .apps
        .iter()
        .filter(|a| a.installable && picks.ticked.contains(&a.key))
        .collect();
    if apps.is_empty() {
        return None;
    }
    Some(Plan {
        title: "Uninstall these apps?".into(),
        go: "Uninstall".into(),
        groups: vec![(
            "Uninstall".into(),
            apps.iter().map(|a| a.name.clone()).collect(),
        )],
        warnings: vec!["Their settings may go with them.".into()],
        steps: vec![Step::new(
            StepKind::Uninstall,
            apps.iter().map(|a| a.key.clone()).collect(),
            "Uninstalling apps",
        )],
        restore_point: None,
    })
}

/// One of WinUtil's buttons (a fix, a Windows panel, an update mode).
pub fn button(key: &str, name: &str, description: &str, lists: &Lists) -> Plan {
    // Opening one of Windows' own panels changes nothing.
    let opens_a_panel = lists
        .features
        .iter()
        .any(|f| f.key == key && f.category.contains("Panels"));
    Plan {
        title: format!("{name}?"),
        go: "Run".into(),
        groups: Vec::new(),
        warnings: if description.is_empty() {
            Vec::new()
        } else {
            vec![description.to_owned()]
        },
        steps: vec![Step::new(StepKind::Button, vec![key.to_owned()], name)],
        restore_point: if opens_a_panel {
            None
        } else {
            restore_offer(lists)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::winutil::{App, BuiltIn};

    fn item(key: &str, kind: Kind, undo: Undo) -> Item {
        Item {
            key: key.into(),
            name: format!("{key} name"),
            description: String::new(),
            category: String::new(),
            caution: false,
            kind,
            undo,
            link: String::new(),
            settings: Vec::new(),
        }
    }

    fn lists() -> Lists {
        Lists {
            apps: vec![App {
                key: "App".into(),
                name: "App name".into(),
                description: String::new(),
                category: String::new(),
                link: String::new(),
                foss: false,
                installable: true,
            }],
            tweaks: vec![
                item(RESTORE_POINT, Kind::Tick, Undo::Partly),
                item("T", Kind::Tick, Undo::Yes),
                item("Gone", Kind::Tick, Undo::No),
                item("P1", Kind::Toggle, Undo::Yes),
                item("P2", Kind::Toggle, Undo::Yes),
                item(
                    "WPFchangedns",
                    Kind::Choice(vec!["Default".into(), "Google".into()]),
                    Undo::No,
                ),
            ],
            features: vec![item("F", Kind::Tick, Undo::No)],
            built_in: vec![BuiltIn {
                key: "B".into(),
                name: "B name".into(),
                description: String::new(),
                category: String::new(),
                package: String::new(),
            }],
            ..Default::default()
        }
    }

    fn picks(ticked: &[&str]) -> Picks {
        Picks {
            ticked: ticked.iter().map(|k| k.to_string()).collect(),
            ..Default::default()
        }
    }

    fn kinds(p: &Plan) -> Vec<StepKind> {
        p.all_steps().iter().map(|s| s.kind).collect()
    }

    #[test]
    fn everything_chosen_runs_once_with_the_restore_point_first() {
        let mut p = picks(&["App", "T", "F", "B", RESTORE_POINT]);
        p.toggles.insert("P1".into(), true);
        p.toggles.insert("P2".into(), false);
        p.choices.insert("WPFchangedns".into(), "Google".into());
        let plan = apply(&p, &lists()).unwrap();
        use StepKind::*;
        assert_eq!(
            kinds(&plan),
            [
                Tweaks,
                Tweaks,
                TogglesOn,
                Undo,
                Dns,
                Features,
                RemoveBuiltIn,
                Install
            ]
        );
        let steps = plan.all_steps();
        assert_eq!(steps[0].keys, [RESTORE_POINT]);
        assert_eq!(steps[1].keys, ["T"]);
        assert_eq!(steps[3].keys, ["P2"]);
        assert_eq!(steps[4].value, "Google");
    }

    #[test]
    fn installing_apps_alone_needs_no_restore_point() {
        let plan = apply(&picks(&["App"]), &lists()).unwrap();
        assert_eq!(kinds(&plan), [StepKind::Install]);
        assert_eq!(plan.restore_point, Some(false));
        assert!(apply(&Picks::default(), &lists()).is_none());
    }

    #[test]
    fn undo_leaves_out_what_cant_be_undone_and_says_so() {
        let plan = undo(&picks(&["T", "Gone", "App", RESTORE_POINT]), &lists()).unwrap();
        assert_eq!(plan.steps[0].keys, ["T"]);
        assert!(plan.warnings.iter().any(|w| w.contains("Gone name")));
        assert!(undo(&picks(&["Gone", RESTORE_POINT]), &lists()).is_none());
    }
}
