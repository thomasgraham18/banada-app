//! Military ranks for show: the branch is the animal's, the rank the level's.
//! The app, the site and Admin share these words. Nothing is decided from them.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::buddy::{Species, Standing};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Branch {
    Army,
    Marines,
    Navy,
    AirForce,
}

/// The levels at which a new rank starts.
pub const STARTS: [u32; 19] = [1, 2, 4, 6, 8, 11, 14, 17, 20, 23, 25, 28, 31, 34, 37, 40, 43, 46, 50];

/// The title of a branch is kept from this prestige on.
pub const TITLE_FROM: u32 = 5;

/// A rank in full, and as said before a name.
type Name = (&'static str, &'static str);

const fn same(name: &'static str) -> Name {
    (name, name)
}

/// The officers of the Army, the Marines and the Air Force.
const OFFICERS: [Name; 10] = [
    same("Second Lieutenant"),
    same("First Lieutenant"),
    same("Captain"),
    same("Major"),
    same("Lieutenant Colonel"),
    same("Colonel"),
    same("Brigadier General"),
    same("Major General"),
    same("Lieutenant General"),
    same("General"),
];

const ARMY: [Name; 9] = [
    same("Private"),
    same("Private"),
    same("Private First Class"),
    same("Specialist"),
    same("Sergeant"),
    same("Staff Sergeant"),
    same("Sergeant First Class"),
    same("First Sergeant"),
    same("Sergeant Major"),
];

const MARINES: [Name; 9] = [
    same("Private"),
    same("Private First Class"),
    same("Lance Corporal"),
    same("Corporal"),
    same("Sergeant"),
    same("Staff Sergeant"),
    same("Gunnery Sergeant"),
    same("Master Sergeant"),
    same("Master Gunnery Sergeant"),
];

const AIR_FORCE: [Name; 9] = [
    same("Airman Basic"),
    same("Airman"),
    same("Airman First Class"),
    same("Senior Airman"),
    same("Staff Sergeant"),
    same("Technical Sergeant"),
    same("Master Sergeant"),
    same("Senior Master Sergeant"),
    same("Chief Master Sergeant"),
];

const NAVY: [Name; 19] = [
    same("Seaman Recruit"),
    same("Seaman Apprentice"),
    same("Seaman"),
    ("Petty Officer Third Class", "Petty Officer"),
    ("Petty Officer Second Class", "Petty Officer"),
    ("Petty Officer First Class", "Petty Officer"),
    ("Chief Petty Officer", "Chief"),
    ("Senior Chief Petty Officer", "Senior Chief"),
    ("Master Chief Petty Officer", "Master Chief"),
    same("Ensign"),
    ("Lieutenant (junior grade)", "Lieutenant"),
    same("Lieutenant"),
    same("Lieutenant Commander"),
    same("Commander"),
    same("Captain"),
    ("Rear Admiral (lower half)", "Rear Admiral"),
    same("Rear Admiral"),
    same("Vice Admiral"),
    same("Admiral"),
];

/// A pretend friend's animal in a branch of the owner's picking.
static STAND_IN: OnceLock<(Species, Branch)> = OnceLock::new();

/// For a pretend friend's run only: `species` serves in `branch`.
pub fn pretend_branch(species: Species, branch: Branch) {
    let _ = STAND_IN.set((species, branch));
}

impl Branch {
    pub const ALL: [Branch; 4] = [Branch::Army, Branch::Marines, Branch::Navy, Branch::AirForce];

    pub fn of(species: Species) -> Branch {
        if let Some((_, branch)) = STAND_IN.get().filter(|(s, _)| *s == species) {
            return *branch;
        }
        use Species::*;
        match species {
            Fox | Bear | Hare | Reindeer | Lynx | Trex | Yeti | Sabertooth | Mammoth | Fenrir | Cerberus | Minotaur | Sloth => Branch::Army,
            Seal | Otter | Crab | Penguin => Branch::Marines,
            Narwhal | Kraken | Megalodon | Nessie => Branch::Navy,
            Puffin | Owl | Dragon | Phoenix | Griffin | Mothman | Gremlin => Branch::AirForce,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Branch::Army => "Army",
            Branch::Marines => "Marines",
            Branch::Navy => "Navy",
            Branch::AirForce => "Air Force",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Branch::Army => "Ranger",
            Branch::Marines => "Scout Sniper",
            Branch::Navy => "Frogman",
            Branch::AirForce => "Pararescue",
        }
    }

    fn name(self, step: usize) -> Name {
        let enlisted = match self {
            Branch::Army => &ARMY,
            Branch::Marines => &MARINES,
            Branch::AirForce => &AIR_FORCE,
            Branch::Navy => return NAVY[step],
        };
        enlisted.get(step).copied().unwrap_or_else(|| OFFICERS[step - enlisted.len()])
    }

    /// The rank at `level`, in full.
    pub fn rank(self, level: u32) -> &'static str {
        self.name(step(level)).0
    }

    /// The rank at `level` as said before a name.
    pub fn spoken(self, level: u32) -> &'static str {
        self.name(step(level)).1
    }

    /// The next rank with another name, and the level it starts at.
    pub fn next(self, level: u32) -> Option<(&'static str, u32)> {
        let now = self.rank(level);
        STARTS.iter().filter(|from| **from > level).map(|&from| (self.rank(from), from)).find(|(name, _)| *name != now)
    }
}

fn step(level: u32) -> usize {
    STARTS.iter().rposition(|from| *from <= level).unwrap_or(0)
}

/// The level a standing is ranked at. After the last prestige the level no
/// longer moves, so that is the top rank.
pub fn level_of(standing: &Standing) -> u32 {
    if standing.prestige >= Standing::PRESTIGES { Standing::TOP } else { standing.level }
}

/// The envelope a Master opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Envelope {
    Maple,
    Eagle,
}

impl Envelope {
    /// The unit inside it, for a buddy of `branch`.
    pub fn unit(self, branch: Branch) -> &'static str {
        match (self, branch) {
            (Envelope::Maple, _) => "JTF2",
            (Envelope::Eagle, Branch::Army) => "Delta Force",
            (Envelope::Eagle, Branch::Marines) => "Force Recon",
            (Envelope::Eagle, Branch::Navy) => "Navy SEALs",
            (Envelope::Eagle, Branch::AirForce) => "160th SOAR",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(branch: Branch) -> Vec<&'static str> {
        STARTS.map(|level| branch.rank(level)).to_vec()
    }

    #[test]
    fn every_level_has_its_rank() {
        let officers = "Second Lieutenant, First Lieutenant, Captain, Major, Lieutenant Colonel, Colonel, Brigadier General, Major General, Lieutenant General, General";
        let lists = [
            (Branch::Army, format!("Private, Private, Private First Class, Specialist, Sergeant, Staff Sergeant, Sergeant First Class, First Sergeant, Sergeant Major, {officers}")),
            (Branch::Marines, format!("Private, Private First Class, Lance Corporal, Corporal, Sergeant, Staff Sergeant, Gunnery Sergeant, Master Sergeant, Master Gunnery Sergeant, {officers}")),
            (Branch::Navy, "Seaman Recruit, Seaman Apprentice, Seaman, Petty Officer Third Class, Petty Officer Second Class, Petty Officer First Class, Chief Petty Officer, Senior Chief Petty Officer, Master Chief Petty Officer, Ensign, Lieutenant (junior grade), Lieutenant, Lieutenant Commander, Commander, Captain, Rear Admiral (lower half), Rear Admiral, Vice Admiral, Admiral".to_owned()),
            (Branch::AirForce, format!("Airman Basic, Airman, Airman First Class, Senior Airman, Staff Sergeant, Technical Sergeant, Master Sergeant, Senior Master Sergeant, Chief Master Sergeant, {officers}")),
        ];
        for (branch, list) in lists {
            assert_eq!(all(branch).join(", "), list, "{branch:?}");
            let mut step = 0;
            for level in 1..=Standing::TOP {
                if STARTS.get(step + 1) == Some(&level) {
                    step += 1;
                }
                assert_eq!(branch.rank(level), all(branch)[step], "{branch:?} {level}");
                assert!(!branch.spoken(level).contains(['(', ')']) && !branch.spoken(level).contains("Class Petty"));
                if let Some((name, from)) = branch.next(level) {
                    assert!(from > level && name != branch.rank(level) && branch.rank(from) == name);
                }
            }
            assert_eq!(branch.next(Standing::TOP), None);
        }
        assert_eq!(Branch::Army.next(1), Some(("Private First Class", 4)));
        let said = [6, 8, 11, 14, 17, 20, 25, 40].map(|l| Branch::Navy.spoken(l));
        assert_eq!(said, ["Petty Officer", "Petty Officer", "Petty Officer", "Chief", "Senior Chief", "Master Chief", "Lieutenant", "Rear Admiral"]);
    }

    #[test]
    fn every_animal_has_its_branch() {
        use Species::*;
        let of = |branch| Species::ALL.iter().copied().filter(|s| Branch::of(*s) == branch).collect::<Vec<_>>();
        assert_eq!(of(Branch::Marines), [Seal, Penguin, Otter, Crab]);
        assert_eq!(of(Branch::Navy), [Narwhal, Kraken, Megalodon, Nessie]);
        assert_eq!(of(Branch::AirForce), [Puffin, Owl, Dragon, Phoenix, Griffin, Mothman, Gremlin]);
        assert_eq!(of(Branch::Army).len(), 13);
    }

    #[test]
    fn a_master_keeps_the_top_rank() {
        let at = |level, prestige| level_of(&Standing { level, prestige, ..Standing::default() });
        assert_eq!([at(7, 3), at(1, 10)], [7, 50]);
        assert_eq!([Envelope::Maple, Envelope::Eagle].map(|e| e.unit(Branch::AirForce)), ["JTF2", "160th SOAR"]);
    }
}
