use banada_core::{
    account::{Keep, Me, Resident},
    buddy::Buddy,
};

use super::*;
use crate::{
    services::account::{know, somebody},
    shell::sign_in::{door, Door},
};

const ID: &str = "0123456789abcdef0123456789abcdef";

fn new_person() -> Settings {
    Settings { install_id: ID.into(), sign_in_ready: true, ..Settings::default() }
}

fn with_buddy() -> Settings {
    let mut s = new_person();
    s.account = Some(somebody("sam"));
    (s.buddy.name, s.buddy.days) = ("Biscuit".into(), 12);
    s.buddy_of = "sam".into();
    s
}

#[test]
fn somebody_new_gets_the_simple_one() {
    let mut s = new_person();
    assert!(simple(&s));
    // Sign-in not set up on the site: the same.
    s.sign_in_ready = false;
    assert!(simple(&s));
    // "Not now" at the old door doesn't change that, nor does signing in.
    s.door_later = true;
    assert!(simple(&s));
    s.account = Some(somebody("sam"));
    assert!(simple(&s));
}

#[test]
fn who_has_or_had_a_buddy_sees_nothing_change() {
    assert!(!simple(&with_buddy()), "their shell is today's");
    // Asked for one, not hatched yet.
    let mut s = new_person();
    s.wants_buddy = true;
    assert!(!simple(&s));
    // A reset: the hatch as always, never the invitation.
    let mut s = new_person();
    s.buddy.residents = vec![Resident { name: "Old".into(), buddy: Buddy::of(ID) }];
    assert!(!simple(&s));
    let mut s = new_person();
    s.buddy.gradual = Some(false);
    assert!(!simple(&s));
}

#[test]
fn a_new_pc_is_full_as_soon_as_the_account_brings_the_buddy() {
    let mut s = new_person();
    assert!(simple(&s));
    let keep = Keep { name: "Bolt".into(), days: 40, ..Keep::default() };
    know(&mut s, Me { keep: Some(keep), ..somebody("sam") });
    assert!(!simple(&s) && buddy::has_buddy(&s));
}

#[test]
fn crack_the_ice_opens_the_door_only_when_not_signed_in() {
    let mut s = new_person();
    (s.door_later, s.sign_in_needed, s.wants_buddy) = (true, true, true);
    assert_eq!(door(&s, false), Door::SignIn);
    s.account = Some(somebody("sam"));
    assert_eq!(door(&s, false), Door::Hatch);
}

#[test]
fn just_the_useful_stuff_hides_the_buddy_and_sends_nothing_about_it() {
    let mut s = with_buddy();
    let kept = s.buddy.clone();
    s.just_useful = true;
    assert!(simple(&s) && !buddy::has_buddy(&s));
    // Nothing is posted at all, and a post made anyway would carry nothing.
    assert!(!buddy::may_ask(&s));
    let post = buddy::post(&s, None);
    assert_eq!((post.card, post.keep, post.purse), (None, None, None));
    assert_eq!(s.buddy, kept);
    // The account's copy coming in (signing in again) only adds.
    let newer = Keep { name: "Biscuit".into(), days: 30, ..Keep::default() };
    know(&mut s, Me { keep: Some(newer), ..somebody("sam") });
    assert!(s.just_useful && !buddy::has_buddy(&s));
    assert_eq!((s.buddy.name.as_str(), s.buddy.days), ("Biscuit", 30));
    // And it comes back as it was, without new ice.
    s.just_useful = false;
    assert!(!simple(&s) && buddy::has_buddy(&s));
    assert_eq!(door(&s, false), Door::Open);
}

#[test]
fn a_reset_while_put_away_hatches_as_always() {
    let mut s = with_buddy();
    s.just_useful = true;
    let wipe = banada_core::buddy::Wipe { number: 1, at: u64::MAX, everything: 0 };
    assert_eq!(buddy::wipe(&mut s, &wipe), Some(true));
    assert!(!s.just_useful && !simple(&s));
}

#[test]
fn bringing_it_back_asks_for_the_lights() {
    let (mut settings, _) = SettingsStore::open(None);
    settings.update(|s| (s.buddy.name, s.just_useful, s.wants_buddy) = ("Biscuit".into(), true, true));
    bring_back(&mut settings);
    let s = settings.get();
    assert!(!s.just_useful && !s.wants_buddy && s.reveal_due);
}

#[test]
fn the_button_waits_for_a_yes_only_where_one_is_needed() {
    let mut s = new_person();
    assert_eq!(gate(&s, None), Gate::SignIn);
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::SignIn);
    assert_eq!(gate(&s, Some(&SignState::Ready)), Gate::Open, "what is installed plays");
    s.account = Some(Me { approved: false, ..somebody("sam") });
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Owner);
    s.account = Some(somebody("sam"));
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Open);
    // Sign-in not set up: the button just installs.
    let s = Settings::default();
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Open);
}

#[test]
fn everything_not_about_buddies_is_behind_a_picture() {
    let ids = ["mods", "minecraft", "downloads", "send", "winutil", "requests"];
    let [mods, files, pc, movies] = places(&ids);
    assert_eq!(mods, [Page::Feature(0), Page::Feature(1)]);
    assert_eq!(files, [Page::Feature(2), Page::Feature(3)]);
    assert_eq!(pc, [Page::CheckPc, Page::Feature(4), Page::Space]);
    assert_eq!(movies, [Page::Feature(5)]);
    assert!(places(&ids[..5])[3].is_empty(), "no picture for what isn't there");
}
