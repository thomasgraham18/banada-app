//! What a trusted helper does from Discord, on the site server's side: the
//! bot hears who is waiting to be let in, and a restart it was asked for is
//! handed to whoever runs the Minecraft server (`mccp_core::mchelper`), whose
//! answer goes back to the bot. Letting somebody in is the bot's own work.
//!
//! One thread of its own, never a request's.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use mccp_core::mchelper::{self, Progress, Why};

use crate::{
    accounts::{Accounts, SignInSettings},
    discord::{self, BotLink, Newcomer, WaitingList},
    mc_friends::{self, McSettings},
};

/// How often the accounts, the bot and the answer file are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// The waiting list is sent again after this long, changed or not (the bot
/// goes by one for 15 minutes).
const AGAIN: Duration = Duration::from_secs(4 * 60);
/// A bot from before these routes is left alone for this long.
const OLD_BOT: Duration = Duration::from_secs(5 * 60);
/// The most people sent, the newest first.
const MOST: usize = 50;
/// An answer that hasn't come to an end by then never will.
const GIVE_UP: Duration = Duration::from_secs(60 * 60);

/// Signed in, and neither let in, turned away nor blocked. `None`: the
/// accounts can't be read.
fn waiting(usage: &Path) -> Option<WaitingList> {
    let all = Accounts::read(usage).ok()?;
    let mut people: Vec<_> = all.accounts.into_iter().filter(|(_, a)| !a.approved && !a.denied && !a.blocked).collect();
    people.sort_by(|a, b| b.1.created.cmp(&a.1.created).then_with(|| a.0.cmp(&b.0)));
    let role = SignInSettings::load(usage.parent().unwrap_or(usage)).role;
    let people = people
        .into_iter()
        .take(MOST)
        .map(|(id, a)| Newcomer { discord_id: id, name: a.name().to_owned(), username: a.username.clone() })
        .collect();
    Some(WaitingList { role, people })
}

/// The last ask the bot had.
struct Current {
    id: String,
    /// Where it went. `None`: nowhere, so this server answers it.
    folder: Option<PathBuf>,
    since: Instant,
    /// The last state the bot was told.
    told: Option<Progress>,
}

impl Current {
    fn over(&self) -> bool {
        matches!(self.told, Some(Progress::Up | Progress::Refused))
    }
}

struct Host {
    usage: PathBuf,
    next: Option<Instant>,
    old_until: Option<Instant>,
    /// The list the bot has, and when it got it.
    sent: Option<(BotLink, WaitingList, Instant)>,
    current: Option<Current>,
}

impl Host {
    fn new(usage: &Path) -> Host {
        Host { usage: usage.to_owned(), next: None, old_until: None, sent: None, current: None }
    }

    /// One look, if it is time for one. `unix` is the clock's time.
    fn step(&mut self, now: Instant, unix: u64) {
        if self.next.is_some_and(|t| now < t) {
            return;
        }
        self.next = Some(now + LOOK_EVERY);
        if self.old_until.is_some_and(|t| now < t) {
            return;
        }
        let workspace = self.usage.parent().unwrap_or(&self.usage).to_owned();
        let link = discord::load(&workspace);
        if !link.is_set_up() {
            return;
        }
        let Some(list) = waiting(&self.usage) else { return };
        if let Err(why) = self.look(&link, &workspace, list, now, unix) {
            // Anything else is tried again at the next look.
            if discord::is_old_bot(&why) {
                self.old_until = Some(now + OLD_BOT);
                self.sent = None;
            }
        }
    }

    fn look(&mut self, link: &BotLink, workspace: &Path, list: WaitingList, now: Instant, unix: u64) -> Result<(), String> {
        let known = self.sent.as_ref().is_some_and(|(to, was, at)| to == link && *was == list && now.duration_since(*at) < AGAIN);
        if !known {
            match link.waiting(&list) {
                Ok(()) => self.sent = Some((link.clone(), list, now)),
                Err(why) if discord::is_old_bot(&why) => return Err(why),
                // A list it wouldn't take mustn't hold up a restart.
                Err(_) => {}
            }
        }
        if let Some(ask) = link.asks()? {
            if mchelper::fresh(ask.at, unix) && self.current.as_ref().is_none_or(|c| c.id != ask.id) {
                let folder = mc_friends::ask_restart(workspace, &ask.id, ask.at);
                self.current = Some(Current { id: ask.id, folder, since: now, told: None });
            }
        }
        self.forward(link, workspace, now)
    }

    /// Tell the bot what became of the ask, when that changes.
    fn forward(&mut self, link: &BotLink, workspace: &Path, now: Instant) -> Result<(), String> {
        let Some(current) = self.current.as_mut().filter(|c| !c.over() && now.duration_since(c.since) < GIVE_UP) else { return Ok(()) };
        let answer = match &current.folder {
            None => Some((Progress::Refused, Some(Why::NoServer))),
            Some(folder) => {
                let settings = McSettings::load(workspace);
                mchelper::read_answer(folder)
                    .filter(|a| settings.on && settings.server.as_ref() == Some(folder) && a.id == current.id)
                    .map(|a| (a.state, a.why.filter(|_| a.state == Progress::Refused)))
            }
        };
        if let Some((state, why)) = answer.filter(|(state, _)| current.told != Some(*state)) {
            link.answer_ask(&current.id, state, why)?;
            current.told = Some(state);
        }
        Ok(())
    }
}

/// Until the server stops. `usage` is the inbox folder.
pub(crate) fn run(usage: &Path, stopping: &AtomicBool) {
    let mut host = Host::new(usage);
    while !stopping.load(Ordering::SeqCst) {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        host.step(Instant::now(), unix);
        thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accounts::{self, ChosenRole, Profile},
        usage,
    };
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    const ID: &str = "00112233445566778899aabbccddeeff";

    /// What the stand-in bot was asked, and what it says.
    #[derive(Default)]
    struct Bot {
        calls: Vec<(String, serde_json::Value)>,
        /// The ask it hands out.
        ask: Option<(String, u64)>,
        old: bool,
    }

    fn stand_in() -> (BotLink, Arc<Mutex<Bot>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let bot = Arc::new(Mutex::new(Bot::default()));
        let seen = bot.clone();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (mut got, mut buf) = (Vec::new(), [0; 4096]);
                let (head, body) = loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()));
                    if n == 0 || body.len() >= length.unwrap_or(0) {
                        break (head.to_owned(), body.to_owned());
                    }
                };
                let route = head.split(" HTTP/").next().unwrap_or("").to_owned();
                let mut bot = seen.lock().unwrap();
                let (status, answer) = if bot.old {
                    ("404 Not Found", String::new())
                } else if route == "GET /api/banada/asks" {
                    let restart = bot.ask.as_ref().map(|(id, at)| serde_json::json!({ "id": id, "at": at }));
                    ("200 OK", serde_json::json!({ "restart": restart }).to_string())
                } else {
                    ("200 OK", r#"{"ok":true}"#.to_owned())
                };
                bot.calls.push((route, serde_json::from_str(&body).unwrap_or_default()));
                drop(bot);
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
            }
        });
        (BotLink { url, token: "t".into(), ..BotLink::default() }, bot)
    }

    fn calls(bot: &Arc<Mutex<Bot>>) -> Vec<(String, serde_json::Value)> {
        std::mem::take(&mut bot.lock().unwrap().calls)
    }

    /// The calls other than the usual look for an ask.
    fn told(bot: &Arc<Mutex<Bot>>) -> Vec<(String, serde_json::Value)> {
        calls(bot).into_iter().filter(|c| c.0 != "GET /api/banada/asks").collect()
    }

    fn workspace(name: &str) -> (PathBuf, PathBuf) {
        let ws = std::env::temp_dir().join(format!("banada-host-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ws);
        fs::create_dir_all(ws.join("site")).unwrap();
        let dir = usage::dir_for_site(&ws.join("site"));
        fs::create_dir_all(&dir).unwrap();
        (ws, dir)
    }

    fn join(dir: &Path, n: usize, id: &str, at: u64) {
        let profile = Profile { id: id.into(), username: format!("friend{n}"), ..Default::default() };
        accounts::sign_in(dir, &n.to_string().repeat(32), &profile, None, None, at).unwrap();
    }

    #[test]
    fn the_bot_hears_who_waits_when_it_changes_and_now_and_then() {
        let (ws, dir) = workspace("waiting");
        let (link, bot) = stand_in();
        let mut host = Host::new(&dir);
        let start = Instant::now();
        let mut at = 0;
        let mut later = |host: &mut Host, secs: u64| {
            at += secs;
            host.step(start + Duration::from_secs(at), 1000);
        };
        // Not set up: nothing is sent.
        later(&mut host, 0);
        discord::save(&ws, &link).unwrap();
        SignInSettings { role: Some(ChosenRole { id: "5".into(), name: "Friends".into() }), ..Default::default() }.save(&ws).unwrap();
        for (n, id) in ["1000001", "1000002", "1000003", "1000004", "1000005"].into_iter().enumerate() {
            join(&dir, n, id, 10 + n as u64);
        }
        accounts::approve(&dir, "1000001").unwrap();
        accounts::set_blocked(&dir, "1000002", true).unwrap();
        accounts::unapprove(&dir, "1000003").unwrap();
        later(&mut host, 5);
        let sent = told(&bot);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "PUT /api/banada/waiting");
        assert_eq!(
            sent[0].1,
            serde_json::json!({ "role": { "id": "5", "name": "Friends" }, "people": [
                { "discordId": "1000005", "name": "friend4", "username": "friend4" },
                { "discordId": "1000004", "name": "friend3", "username": "friend3" },
            ] })
        );
        later(&mut host, 5);
        assert_eq!(told(&bot), vec![], "the same list");
        accounts::approve(&dir, "1000005").unwrap();
        later(&mut host, 5);
        assert_eq!(told(&bot).len(), 1, "changed");
        later(&mut host, AGAIN.as_secs());
        assert_eq!(told(&bot).len(), 1, "again after a while");
        // Damaged accounts: not a word.
        fs::write(dir.join("accounts.json"), "{").unwrap();
        later(&mut host, AGAIN.as_secs());
        assert_eq!(calls(&bot), vec![]);
        fs::remove_file(dir.join("accounts.json")).unwrap();

        // An older bot is left alone for five minutes.
        bot.lock().unwrap().old = true;
        later(&mut host, 5);
        assert_eq!(calls(&bot).len(), 1);
        later(&mut host, 5);
        later(&mut host, 200);
        assert_eq!(calls(&bot), vec![]);
        bot.lock().unwrap().old = false;
        later(&mut host, OLD_BOT.as_secs());
        assert_eq!(told(&bot).len(), 1);
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn an_ask_goes_to_the_server_folder_and_its_answers_come_back() {
        let (ws, dir) = workspace("asks");
        let (link, bot) = stand_in();
        discord::save(&ws, &link).unwrap();
        let server = ws.join("mc");
        fs::create_dir_all(&server).unwrap();
        fs::write(server.join("server.properties"), "").unwrap();
        let mut host = Host::new(&dir);
        let start = Instant::now();
        let mut at = 0;
        let mut later = |host: &mut Host| {
            at += 5;
            host.step(start + Duration::from_secs(at), 1000);
            told(&bot).into_iter().filter(|c| c.0 != "PUT /api/banada/waiting").collect::<Vec<_>>()
        };
        let route = |id: &str| format!("PUT /api/banada/asks/{id}");

        // Switched off: the server answers itself, once.
        bot.lock().unwrap().ask = Some((ID.into(), 1000));
        assert_eq!(later(&mut host), vec![(route(ID), serde_json::json!({ "state": "refused", "why": "no_server" }))]);
        assert_eq!(later(&mut host), vec![]);
        assert!(!server.join(mchelper::ASK).exists());

        McSettings { on: true, server: Some(server.clone()) }.save(&ws).unwrap();
        let next = "f".repeat(16);
        bot.lock().unwrap().ask = Some((next.clone(), 1000));
        assert_eq!(later(&mut host), vec![]);
        assert_eq!(mchelper::read_ask(&server).map(|a| (a.id, a.at)), Some((next.clone(), 1000)));
        // The panel takes it; it isn't written a second time.
        assert!(mchelper::take_ask(&server, 1000).is_some());
        assert_eq!(later(&mut host), vec![]);
        assert!(!server.join(mchelper::ASK).exists());
        // Another ask's answer is nothing to us.
        mchelper::write_answer(&server, ID, Progress::Up, None).unwrap();
        assert_eq!(later(&mut host), vec![]);
        mchelper::write_answer(&server, &next, Progress::Restarting, None).unwrap();
        bot.lock().unwrap().ask = None;
        assert_eq!(later(&mut host), vec![(route(&next), serde_json::json!({ "state": "restarting" }))]);
        assert_eq!(later(&mut host), vec![]);
        mchelper::write_answer(&server, &next, Progress::Up, None).unwrap();
        assert_eq!(later(&mut host), vec![(route(&next), serde_json::json!({ "state": "up" }))]);
        assert_eq!(later(&mut host), vec![]);

        // Something that isn't an id, or an old ask, goes nowhere.
        bot.lock().unwrap().ask = Some(("../../stop".into(), 1000));
        assert_eq!(later(&mut host), vec![]);
        bot.lock().unwrap().ask = Some(("e".repeat(16), 100));
        assert_eq!(later(&mut host), vec![]);
        assert!(!server.join(mchelper::ASK).exists());

        // Switching off takes the files away.
        mc_friends::change_settings(&ws, &McSettings { on: false, server: Some(server.clone()) }).unwrap();
        assert!(!server.join(mchelper::ANSWER).exists());
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn the_loop_ends_when_the_server_stops() {
        let (ws, dir) = workspace("stop");
        let stopping = Arc::new(AtomicBool::new(false));
        let flag = stopping.clone();
        let thread = thread::spawn(move || run(&dir, &flag));
        stopping.store(true, Ordering::SeqCst);
        thread.join().unwrap();
        let _ = fs::remove_dir_all(ws);
    }
}
