use std::{fs, path::PathBuf};

use banada_core::{
    playtest::{HelpAsk, Place, HELPS_A_DAY, HELPS_WAITING, HELP_LASTS_SECS},
    remote_help,
};

use super::*;

const NOW: u64 = 1_800_000_000;

struct Scratch(PathBuf, Store, String);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("banada-help-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let store = Store::new(&dir);
    store.open().unwrap();
    let code = store.view(NOW).unwrap().code.unwrap().as_str().to_owned();
    Scratch(dir, store, code)
}

impl Scratch {
    fn guest(&self, n: usize) -> Guest {
        let pc = format!("{n:032x}");
        let (token, _) = self.1.join(&self.2, "Dex", &pc, NOW).unwrap();
        self.1.guest(&pc, &token).unwrap()
    }

    fn say(&self, guest: &Guest, ask: HelpAsk, now: u64) -> Result<Said, No> {
        self.1.help(guest, ask, now)
    }

    fn ids(&self, now: u64) -> Vec<String> {
        self.1.help_rows(now).into_iter().map(|r| r.id).collect()
    }
}

fn ask(session: &str) -> HelpAsk {
    HelpAsk::Ask { session: session.into(), remote_id: "123456789".into(), password: "aaaaaaaaaaaaaaaaaaaa".into(), mouse: false, place: Place::Holdem }
}

fn alive(session: &str) -> HelpAsk {
    HelpAsk::Alive { session: session.into() }
}

fn end(session: &str) -> HelpAsk {
    HelpAsk::End { session: session.into() }
}

#[test]
fn one_open_request_each_five_a_day_and_ten_in_all() {
    let site = open("limits");
    let dex = site.guest(1);
    for n in 0..HELPS_A_DAY {
        let session = remote_help::new_session();
        assert_eq!(site.say(&dex, ask(&session), NOW), Ok(Said::Asked("Dex".into())), "{n}");
        // Sent again after a lost answer: still one.
        assert_eq!(site.say(&dex, ask(&session), NOW), Ok(Said::Ok));
        assert_eq!(site.say(&dex, ask(&remote_help::new_session()), NOW), Err(No::TooMany), "one at a time");
        assert_eq!(site.say(&dex, end(&session), NOW), Ok(Said::Ok));
    }
    assert_eq!(site.say(&dex, ask(&remote_help::new_session()), NOW), Err(No::TooMany), "five a day");
    assert_eq!(site.say(&dex, ask(&remote_help::new_session()), NOW + DAY), Ok(Said::Asked("Dex".into())));
    let others: Vec<Guest> = (2..=HELPS_WAITING + 1).map(|n| site.guest(n)).collect();
    let (last, first) = others.split_last().unwrap();
    for guest in first {
        assert!(matches!(site.say(guest, ask(&remote_help::new_session()), NOW + DAY), Ok(Said::Asked(_))));
    }
    assert_eq!(site.ids(NOW + DAY).len(), HELPS_WAITING);
    assert_eq!(site.say(last, ask(&remote_help::new_session()), NOW + DAY), Err(No::TooMany), "ten in all");
}

#[test]
fn nothing_of_the_session_is_written_down_and_the_password_is_given_once() {
    let site = open("secret");
    let dex = site.guest(1);
    let session = remote_help::new_session();
    site.say(&dex, ask(&session), NOW).unwrap();
    for entry in fs::read_dir(&site.0).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
            assert!(!text.contains("aaaaaaaaaaaaaaaaaaaa") && !text.contains("123456789") && !text.contains(&session), "{path:?}");
        }
    }
    let row = site.1.help_rows(NOW + 5).remove(0);
    assert_eq!((row.name.as_str(), row.place, row.waited, row.mouse, row.connected), ("Dex", Place::Holdem, 5, false, false));
    let to = site.1.help_to_connect(&row.id, NOW).unwrap();
    assert_eq!((to.remote_id.as_str(), to.password.as_str(), to.mouse), ("123456789", "aaaaaaaaaaaaaaaaaaaa", false));
    site.1.help_connected(&row.id, &to.session, NOW);
    assert!(site.1.help_to_connect(&row.id, NOW).is_none(), "forgotten once used");
    assert!(site.1.help_rows(NOW)[0].connected);
    // Stop: their Banada hears it, and they can ask again.
    assert!(site.1.help_end(&row.id, NOW));
    assert!(!site.1.help_end(&row.id, NOW));
    assert!(site.ids(NOW).is_empty());
    assert_eq!(site.say(&dex, alive(&session), NOW), Ok(Said::Over));
    assert!(matches!(site.say(&dex, ask(&remote_help::new_session()), NOW), Ok(Said::Asked(_))));
    assert_eq!(site.say(&dex, alive(&session), NOW), Ok(Said::Unknown));
}

#[test]
fn closing_removing_silence_and_an_hour_end_it() {
    let site = open("ends");
    let dex = site.guest(1);
    let start = |now| {
        let session = remote_help::new_session();
        assert!(matches!(site.say(&dex, ask(&session), now), Ok(Said::Asked(_))));
        session
    };

    let session = start(NOW);
    site.1.close().unwrap();
    assert!(site.ids(NOW).is_empty());
    assert_eq!(site.say(&dex, alive(&session), NOW), Err(No::Closed));
    assert_eq!(site.say(&dex, ask(&remote_help::new_session()), NOW), Err(No::Closed));
    site.1.open().unwrap();
    assert_eq!(site.say(&dex, alive(&session), NOW), Ok(Said::Over), "opening again brings nothing back");

    // Silent: gone.
    let session = start(NOW);
    let quiet = NOW + remote_help::EXPIRES_AFTER_SECS;
    assert_eq!(site.ids(quiet - 1).len(), 1);
    assert!(site.ids(quiet).is_empty());
    assert_eq!(site.say(&dex, alive(&session), quiet), Ok(Said::Unknown));

    // An hour, however often it says it is there.
    let session = start(NOW + DAY);
    let mut now = NOW + DAY;
    while now + 100 < NOW + DAY + HELP_LASTS_SECS {
        now += 100;
        assert_eq!(site.say(&dex, alive(&session), now), Ok(Said::Ok));
    }
    assert_eq!(site.say(&dex, alive(&session), NOW + DAY + HELP_LASTS_SECS), Ok(Said::Unknown));

    let session = start(NOW + 2 * DAY);
    let id = site.ids(NOW + 2 * DAY).remove(0);
    assert!(site.1.remove(&id, NOW + 2 * DAY).unwrap());
    assert!(site.ids(NOW + 2 * DAY).is_empty());
    assert_eq!(site.say(&dex, alive(&session), NOW + 2 * DAY), Err(No::Refused));
}

#[test]
fn only_plain_fields_get_through() {
    let site = open("fields");
    let dex = site.guest(1);
    let session = remote_help::new_session();
    for (id, password) in [("12345678@evil", "aaaaaaaaaaaaaaaaaaaa"), ("123456789", "a\" --x"), ("", "")] {
        let bad = HelpAsk::Ask { session: session.clone(), remote_id: id.into(), password: password.into(), mouse: true, place: Place::Room };
        assert_eq!(site.say(&dex, bad, NOW), Err(No::Bad));
    }
    // Nothing about the PC is taken, not even quietly.
    let with_pc = format!(r#"{{"do":"alive","session":"{session}","pc":{{}}}}"#);
    assert!(serde_json::from_str::<HelpAsk>(&with_pc).is_err());
    assert!(!format!("{:?}", ask(&session)).contains("aaaa"));
}
