use super::*;
use std::path::PathBuf;

struct Server(PathBuf);

impl Server {
    fn new(name: &str) -> Server {
        let dir = std::env::temp_dir().join(format!("banada-mcfriends-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Server(dir)
    }
    fn want(&self, friends: &[Friend]) {
        write_json(&self.0, WANTED, &Wanted::new(friends.to_vec())).unwrap();
    }
    fn whitelist(&self, names: &[&str]) {
        let list: Vec<Value> = names.iter().map(|n| json!({ "uuid": dashed(&plain(&uuid(n)).unwrap()), "name": n })).collect();
        write_json(&self.0, WHITELIST, &list).unwrap();
    }
    fn names(&self) -> Vec<String> {
        crate::mcplayers::read_names(&self.0, WHITELIST)
    }
    fn pass(&self, events: &[HandEvent]) -> Changes {
        apply(&self.0, events, true).unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A made-up UUID that goes with a name.
fn uuid(name: &str) -> String {
    let n = name.bytes().fold(7u128, |n, b| n.wrapping_mul(131).wrapping_add(b.to_ascii_lowercase() as u128));
    format!("{n:032x}")
}

fn friend(key: &str, name: &str) -> Friend {
    Friend { key: key.into(), who: key.into(), uuid: uuid(name), name: name.into() }
}

fn added(name: &str) -> HandEvent {
    HandEvent::Added(name.into())
}

fn removed(name: &str) -> HandEvent {
    HandEvent::Removed(name.into())
}

#[test]
fn adds_and_removes_only_its_own() {
    let s = Server::new("own");
    s.whitelist(&["Owner", "Hand"]);
    // "Hand" was on the list before they linked: it stays the owner's.
    s.want(&[friend("a", "Steve"), friend("b", "Hand")]);
    assert_eq!(s.pass(&[]).added, ["Steve"]);
    assert_eq!(s.names(), ["Hand", "Owner", "Steve"]);
    assert_eq!(s.pass(&[]), Changes::default());
    // Everybody blocked.
    s.want(&[]);
    assert_eq!(s.pass(&[]).removed, ["Steve"]);
    assert_eq!(s.names(), ["Hand", "Owner"]);
}

#[test]
fn a_new_minecraft_account_replaces_the_old_one() {
    let s = Server::new("switch");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    s.want(&[friend("a", "Alex")]);
    assert_eq!(s.pass(&[]), Changes { added: vec!["Alex".into()], removed: vec!["Steve".into()] });
    assert_eq!(s.names(), ["Alex"]);
}

#[test]
fn what_the_owner_removes_stays_out() {
    let s = Server::new("kept");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    s.whitelist(&[]);
    s.pass(&[removed("steve")]);
    assert!(s.names().is_empty());
    // Not by linking another account, or by unlinking and linking again.
    s.want(&[friend("a", "Alex")]);
    s.pass(&[]);
    s.want(&[]);
    s.pass(&[]);
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    assert!(s.names().is_empty());
    let_in(&s.0, "a").unwrap();
    assert_eq!(s.pass(&[]).added, ["Steve"]);
}

#[test]
fn a_hand_edit_of_the_file_is_respected_too() {
    let s = Server::new("edit");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    s.whitelist(&[]);
    s.pass(&[]);
    assert!(s.names().is_empty());
    // And adding them back by hand makes it the owner's.
    s.whitelist(&["Steve"]);
    s.pass(&[]);
    s.want(&[]);
    s.pass(&[]);
    assert_eq!(s.names(), ["Steve"]);
}

#[test]
fn adding_one_of_ours_by_hand_makes_it_the_owners() {
    let s = Server::new("claim");
    s.want(&[friend("a", "Steve"), friend("b", "Alex")]);
    s.pass(&[]);
    s.pass(&[added("Steve")]);
    assert!(make_owners(&s.0, "alex").unwrap());
    s.want(&[]);
    s.pass(&[]);
    assert_eq!(s.names(), ["Alex", "Steve"]);
}

#[test]
fn keep_out_takes_them_off_at_once() {
    let s = Server::new("keepout");
    s.whitelist(&["Owner"]);
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    assert!(!keep_out(&s.0, "Owner").unwrap());
    assert!(keep_out(&s.0, "steve").unwrap());
    s.pass(&[]);
    assert_eq!(s.names(), ["Owner"]);
}

#[test]
fn a_lost_whitelist_is_filled_again() {
    let s = Server::new("lost");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    fs::remove_file(s.0.join(WHITELIST)).unwrap();
    assert_eq!(s.pass(&[]).added, ["Steve"]);
}

#[test]
fn no_file_means_nobody_is_touched() {
    let s = Server::new("off");
    s.whitelist(&["Owner"]);
    s.pass(&[]);
    assert!(!s.0.join(ADDED).exists());
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    fs::remove_file(s.0.join(WANTED)).unwrap();
    assert_eq!(s.pass(&[]), Changes::default());
    assert_eq!(s.names(), ["Owner", "Steve"]);
}

#[test]
fn offline_mode_adds_nobody_but_still_removes() {
    let s = Server::new("offline");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    s.want(&[friend("b", "Alex")]);
    let changes = apply(&s.0, &[], false).unwrap();
    assert_eq!(changes, Changes { added: vec![], removed: vec!["Steve".into()] });
    assert!(s.names().is_empty());
}

#[test]
fn damaged_and_newer_files_change_nothing() {
    let s = Server::new("damaged");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    for (file, text) in [(WANTED, "nonsense"), (WANTED, r#"{"schema":2,"friends":[]}"#), (ADDED, "{"), (WHITELIST, "[")] {
        let good = fs::read(s.0.join(file)).unwrap();
        fs::write(s.0.join(file), text).unwrap();
        assert!(apply(&s.0, &[], true).is_err(), "{file} {text}");
        assert_eq!(fs::read_to_string(s.0.join(file)).unwrap(), text);
        fs::write(s.0.join(file), good).unwrap();
    }
    assert_eq!(s.names(), ["Steve"]);
}

#[test]
fn nothing_is_added_if_the_note_cannot_be_written() {
    let s = Server::new("norecord");
    s.whitelist(&["Owner"]);
    s.want(&[friend("a", "Steve")]);
    // A folder where the temporary file would go makes the write fail.
    fs::create_dir(s.0.join(format!("{ADDED}.banada-tmp"))).unwrap();
    assert!(apply(&s.0, &[], true).is_err());
    assert_eq!(s.names(), ["Owner"]);
}

#[test]
fn other_fields_and_bad_entries() {
    let s = Server::new("fields");
    fs::write(s.0.join(WHITELIST), r#"[{"uuid":"x","name":"Old","note":"keep me"}]"#).unwrap();
    let bad_name = Friend { name: "no spaces".into(), ..friend("a", "a") };
    let bad_uuid = Friend { uuid: "123".into(), ..friend("b", "Bee") };
    s.want(&[bad_name, bad_uuid, friend("c", "Cee")]);
    assert_eq!(s.pass(&[]).added, ["Cee"]);
    assert!(fs::read_to_string(s.0.join(WHITELIST)).unwrap().contains("keep me"));
}

#[test]
fn reads_only_the_servers_own_words() {
    let line = |msg: &str| parse_event(&format!("[12:00:00] [Server thread/INFO]: {msg}"));
    assert_eq!(line("Added Steve to the whitelist"), Some(added("Steve")));
    assert_eq!(line("Removed Steve from the whitelist"), Some(removed("Steve")));
    assert_eq!(line("System chat: Removed Steve from the whitelist"), Some(removed("Steve")));
    assert_eq!(line("[Alex: Added Steve to the whitelist]"), Some(added("Steve")));
    assert_eq!(parse_event("[12:00:00] [Server thread/INFO] [minecraft/X]: Added Steve to the whitelist"), Some(added("Steve")));
    for chat in [
        "<Bob> Added Eve to the whitelist",
        "<Bob> x]: Added Eve to the whitelist",
        "[Not Secure] <Bob> Added Eve to the whitelist",
        "[Not Secure] <Bob>: Added Eve to the whitelist]",
        "* Bob Added Eve to the whitelist",
    ] {
        assert_eq!(line(chat), None, "{chat}");
    }
}

#[test]
fn removing_a_friend_the_owner_added_by_hand_sticks() {
    let s = Server::new("handremove");
    s.whitelist(&["Steve", "Alex"]);
    s.want(&[friend("a", "Steve"), friend("b", "Alex")]);
    s.pass(&[]);
    // One by command, one by editing the file while the server was off.
    s.whitelist(&["Alex"]);
    s.pass(&[removed("Steve")]);
    s.whitelist(&[]);
    s.pass(&[]);
    s.pass(&[]);
    assert!(s.names().is_empty());
}

#[test]
fn a_failed_removal_is_still_ours_to_remove() {
    let s = Server::new("failedremove");
    s.want(&[friend("a", "Steve")]);
    s.pass(&[]);
    let blocker = s.0.join(format!("{WHITELIST}.banada-tmp"));
    fs::create_dir(&blocker).unwrap();
    assert!(keep_out(&s.0, "Steve").is_err());
    fs::remove_dir(&blocker).unwrap();
    s.want(&[]);
    s.pass(&[]);
    assert!(s.names().is_empty());
}
