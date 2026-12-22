//! The friends' whitelist against a real Minecraft server. Ignored: it needs a
//! **throwaway** server folder (server.jar, eula.txt, white-list=true) in
//! `BANADA_SCRATCH_SERVER`, and writes to it. `BANADA_SCRATCH_JAVA`: the java to use.

use std::{
    fs,
    path::Path,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use mccp_core::{
    mcfriends::{self, Friend, HandEvent, Wanted},
    mcplayers::{read_names, WHITELIST},
    mcprocess::{LaunchPlan, ServerProcess, Source, State},
};

/// Ends the server even when an assert fails.
struct Running(ServerProcess);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.shut_down(Duration::from_secs(60));
    }
}

fn start(folder: &Path) -> Running {
    let plan = LaunchPlan {
        program: std::env::var_os("BANADA_SCRATCH_JAVA").map_or("java".into(), Into::into),
        args: ["-Xmx1500M", "-jar", "server.jar", "nogui"].map(String::from).to_vec(),
        cwd: folder.to_path_buf(),
        memory_applied: true,
    };
    let p = ServerProcess::start(plan, Arc::new(|line| println!("{}", line.text))).unwrap();
    let p = Running(p);
    let began = Instant::now();
    while p.0.state() != State::Running {
        assert!(p.0.state().is_alive() && began.elapsed() < Duration::from_secs(300), "the server didn't start");
        sleep(Duration::from_millis(500));
    }
    p
}

/// Send a command and give back what the server said, and the hand events in it.
fn say(p: &ServerProcess, command: &str) -> (String, Vec<HandEvent>) {
    let from = p.with_console(|c| c.last_seq());
    p.send(command).unwrap();
    sleep(Duration::from_secs(3));
    let lines = p.with_console(|c| c.since(from));
    let out = lines.iter().filter(|l| l.source == Source::Out);
    (out.clone().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), out.filter_map(|l| mcfriends::parse_event(&l.text)).collect())
}

#[test]
#[ignore]
fn against_a_real_server() {
    let folder = std::path::PathBuf::from(std::env::var_os("BANADA_SCRATCH_SERVER").expect("BANADA_SCRATCH_SERVER"));
    for file in [WHITELIST, mcfriends::ADDED, mcfriends::WANTED] {
        let _ = fs::remove_file(folder.join(file));
    }
    // Two made-up accounts: the server takes UUIDs as they are written.
    let friend = |key: &str, n: u8, name: &str| Friend {
        key: key.into(),
        who: key.into(),
        uuid: format!("{n:032x}"),
        name: name.into(),
    };
    let want = |friends: Vec<Friend>| {
        fs::write(folder.join(mcfriends::WANTED), serde_json::to_vec(&Wanted::new(friends)).unwrap()).unwrap();
    };
    fs::write(folder.join(WHITELIST), r#"[{"uuid":"00000000-0000-0000-0000-0000000000ff","name":"ByHand"}]"#).unwrap();

    // So the server can look the typed name up without asking Mojang.
    fs::write(
        folder.join("usercache.json"),
        r#"[{"name":"FriendOne","uuid":"00000000-0000-0000-0000-000000000001","expiresOn":"2099-01-01 00:00:00 +0000"}]"#,
    )
    .unwrap();

    // Added while stopped, then the server starts and keeps both.
    want(vec![friend("a", 1, "FriendOne")]);
    mcfriends::apply(&folder, &[], true).unwrap();
    let p = start(&folder);
    let (said, _) = say(&p.0, "whitelist list");
    assert!(said.contains("FriendOne") && said.contains("ByHand"), "{said}");

    // Added while running, with a reload.
    want(vec![friend("a", 1, "FriendOne"), friend("b", 2, "FriendTwo")]);
    mcfriends::apply(&folder, &[], true).unwrap();
    say(&p.0, "whitelist reload");
    let (said, _) = say(&p.0, "whitelist list");
    assert!(said.contains("FriendTwo"), "{said}");

    // The panel's "who is online" reads this server's answers.
    let from = p.0.with_console(|c| c.last_seq());
    let (said, _) = say(&p.0, "list");
    let listed = p.0.with_console(|c| c.since(from)).iter().any(|l| mccp_core::mcplayers::parse_event(&l.text).is_some());
    assert!(listed, "{said}");

    // A typed removal is seen, and they stay out.
    let (said, events) = say(&p.0, "whitelist remove FriendOne");
    assert_eq!(events, [HandEvent::Removed("FriendOne".into())], "{said}");
    mcfriends::apply(&folder, &events, true).unwrap();
    assert!(!read_names(&folder, WHITELIST).contains(&"FriendOne".to_string()));

    // No longer wanted: off after a reload; the hand-made entry stays.
    want(vec![]);
    mcfriends::apply(&folder, &[], true).unwrap();
    say(&p.0, "whitelist reload");
    let (said, _) = say(&p.0, "whitelist list");
    assert!(!said.contains("FriendTwo") && said.contains("ByHand"), "{said}");
    drop(p);
    assert_eq!(read_names(&folder, WHITELIST), ["ByHand"]);
}
