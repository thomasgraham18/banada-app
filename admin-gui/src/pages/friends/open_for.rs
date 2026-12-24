//! "Open for: Only me / Friends / Anyone" is not a setting of its own. It reads
//! the two switches the site server has (`private`: closed for work, and
//! `access`: only approved PCs) and "friends have to sign in", and says which
//! of the three they add up to. When they add up to none of them it says what
//! is really set.
//!
//! What the server does with them: closed shuts out everyone but the owner's
//! PCs, and nobody while none is known. Access control decides who gets packs.
//! "Must sign in" never touches packs, only what friends share (buddies, help,
//! files, the tables).

use banada_admin::{access::Access, private::Owner};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    OnlyMe,
    Friends,
    Anyone,
    /// The closed switch is on with no PC of the owner's known: nobody is shut
    /// out. `friends_only` is what packs still are.
    ClosedForNobody { friends_only: bool },
    /// Packs for anyone, but playing online needs a sign-in he has let in.
    PacksForAnyone,
    /// `approved.json` can't be read: the server then lets nobody get packs.
    AccessUnknown,
    /// `owner.json` can't be read: whether Banada is closed can't be told.
    OwnerUnknown,
}

/// `None`: the file can't be read.
pub fn door(owner: Option<&Owner>, access: Option<&Access>, must_sign_in: bool) -> Door {
    let Some(owner) = owner else { return Door::OwnerUnknown };
    if owner.closed && !owner.pcs.is_empty() {
        return Door::OnlyMe;
    }
    let Some(access) = access else { return Door::AccessUnknown };
    match () {
        () if owner.closed => Door::ClosedForNobody { friends_only: access.on },
        () if access.on => Door::Friends,
        () if must_sign_in => Door::PacksForAnyone,
        () => Door::Anyone,
    }
}

impl Door {
    /// The card's title and what it means.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Door::OnlyMe => ("Closed for now", "Only your own PCs can use Banada. Nothing is lost."),
            Door::Friends => ("Friends only", "Only people you let in get packs and play online."),
            Door::Anyone => ("Anyone", "Anyone who knows the address can get every pack."),
            Door::ClosedForNobody { friends_only: true } => (
                "Friends only",
                "The closed switch is on, but no PC is yours, so it shuts nobody out. Only people you let in get packs.",
            ),
            Door::ClosedForNobody { friends_only: false } => (
                "Anyone",
                "The closed switch is on, but no PC is yours, so it shuts nobody out. Anyone with the address can get every pack.",
            ),
            Door::PacksForAnyone => (
                "Packs for anyone",
                "Anyone who knows the address can get every pack. Playing online still needs a Discord sign-in you let in.",
            ),
            Door::AccessUnknown => ("Can\u{2019}t tell", "approved.json can\u{2019}t be read, so nobody gets packs until it is fixed."),
            Door::OwnerUnknown => ("Can\u{2019}t tell", "owner.json can\u{2019}t be read, so whether Banada is closed isn\u{2019}t known."),
        }
    }
}

/// One thing a choice does, with the function the old buttons called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Access control on or off.
    Access(bool),
    /// The closed switch on ("Close to friends").
    Close,
    /// And off ("Open to friends").
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    OnlyMe,
    Friends,
    Anyone,
}

/// What choosing `to` changes, in order, and nothing else. Access comes first
/// so that opening never leaves a moment where the wrong people get in.
pub fn steps(to: Choice, closed: bool, access_on: bool) -> Vec<Step> {
    if to == Choice::OnlyMe {
        return if closed { Vec::new() } else { vec![Step::Close] };
    }
    let friends = to == Choice::Friends;
    let mut steps = Vec::new();
    if access_on != friends {
        steps.push(Step::Access(friends));
    }
    if closed {
        steps.push(Step::Open);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner(closed: bool, pcs: usize) -> Owner {
        Owner { closed, pcs: (0..pcs).map(|n| n.to_string().repeat(32)).collect(), ..Owner::default() }
    }

    fn access(on: bool) -> Access {
        Access { on, ..Access::default() }
    }

    #[test]
    fn the_switches_add_up_to_one_of_the_three_or_say_what_is_set() {
        let of = |closed, pcs, on, must| door(Some(&owner(closed, pcs)), Some(&access(on)), must);
        for must in [false, true] {
            assert_eq!(of(true, 1, true, must), Door::OnlyMe);
            assert_eq!(of(true, 1, false, must), Door::OnlyMe);
            assert_eq!(of(false, 0, true, must), Door::Friends);
            assert_eq!(of(true, 0, true, must), Door::ClosedForNobody { friends_only: true });
            assert_eq!(of(true, 0, false, must), Door::ClosedForNobody { friends_only: false });
        }
        assert_eq!(of(false, 1, false, false), Door::Anyone);
        assert_eq!(of(false, 1, false, true), Door::PacksForAnyone);
        assert_eq!(door(None, Some(&access(true)), false), Door::OwnerUnknown);
        assert_eq!(door(Some(&owner(false, 1)), None, false), Door::AccessUnknown);
        // Closed shuts everyone out whatever approved.json says.
        assert_eq!(door(Some(&owner(true, 1)), None, false), Door::OnlyMe);
    }

    #[test]
    fn a_choice_changes_only_what_it_needs() {
        assert_eq!(steps(Choice::OnlyMe, false, true), [Step::Close]);
        assert_eq!(steps(Choice::OnlyMe, false, false), [Step::Close]);
        assert_eq!(steps(Choice::OnlyMe, true, false), []);
        assert_eq!(steps(Choice::Friends, false, true), []);
        assert_eq!(steps(Choice::Friends, true, true), [Step::Open]);
        assert_eq!(steps(Choice::Friends, true, false), [Step::Access(true), Step::Open]);
        assert_eq!(steps(Choice::Anyone, false, true), [Step::Access(false)]);
        assert_eq!(steps(Choice::Anyone, true, false), [Step::Open]);
        assert_eq!(steps(Choice::Anyone, true, true), [Step::Access(false), Step::Open]);
    }
}
