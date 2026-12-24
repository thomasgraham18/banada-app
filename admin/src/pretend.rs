//! The pretend site behind "Open a pretend friend" in Banada Admin.
//!
//! It is the real site server, on a port of its own on this PC. It reads the
//! published site folder (so packs carry their real signatures) and writes
//! everything else (accounts, approvals, logs) into a scratch workspace that
//! is emptied each time. Discord and Banada Bot are stand-ins, also on this
//! PC, so nothing reaches Discord, the bot, the real lists or a friend.

use std::{
    fs,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use banada_core::pretend::{self, Chosen, Pretend};

use crate::{
    access::Access,
    accounts::{self, ChosenRole, Profile, SignInSettings},
    discord::{self, BotLink},
    server::{self, ServerHandle, ServerOptions},
    AdminError,
};

/// The pretend person's Discord id.
const PERSON: &str = "100000000000000001";
/// The PC they "signed in on before", when the owner already let them in.
const OTHER_PC: &str = "00000000000000000000000000000001";

/// Who the owner wants at the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Persona {
    pub name: String,
    /// The Discord role they have; `None`: none of the two that matter.
    pub role: Option<ChosenRole>,
    /// Banada opens already signed in.
    pub signed_in: bool,
    /// The owner has let them in by hand.
    pub let_in: bool,
    /// Only approved people get packs.
    pub access_control: bool,
    /// Growth points the buddy gets once hatched.
    pub points: u32,
    /// A buddy and rank picked for them, in place of hatching one.
    pub chosen: Option<Chosen>,
    /// What that buddy is called.
    pub buddy_name: String,
}

/// The pretend site while it runs. Dropping it stops both servers.
pub struct PretendSite {
    site: ServerHandle,
    stand_in: Arc<tiny_http::Server>,
    usage: PathBuf,
}

impl PretendSite {
    pub fn port(&self) -> u16 {
        self.site.local_addr().port()
    }

    /// What Banada is told (`pretend.json`).
    pub fn told(&self, persona: &Persona) -> Pretend {
        Pretend { port: self.port(), name: persona.name.clone(), signed_in: persona.signed_in, points: persona.points, chosen: persona.chosen, buddy_name: persona.buddy_name.clone() }
    }

    /// The owner lets the pretend friend in while they wait. Works once they
    /// have signed in.
    pub fn let_in(&self) -> Result<(), String> {
        accounts::approve(&self.usage, PERSON).map_err(|_| "They haven't signed in yet.".to_owned())
    }
}

impl Drop for PretendSite {
    fn drop(&mut self) {
        self.stand_in.unblock();
    }
}

/// Start over: empty `work` (a folder only this uses) and serve `real_site`
/// to one pretend person. The roles are the ones the owner chose in
/// `real_workspace`.
pub fn start(real_site: &Path, real_workspace: &Path, work: &Path, persona: &Persona) -> Result<PretendSite, AdminError> {
    let io = |e: std::io::Error| AdminError::Invalid(format!("Couldn't set up the pretend site: {e}"));
    empty(work).map_err(io)?;
    let usage = work.join("usage");
    fs::create_dir_all(&usage).map_err(io)?;

    let (stand_in, base) = stand_in(persona)?;
    let real = SignInSettings::load(real_workspace);
    let settings = SignInSettings {
        client_secret: "pretend".to_owned(),
        required: real.required,
        role: real.role,
        friends_role: real.friends_role,
    };
    settings.save(work).map_err(io)?;
    let bot = BotLink { url: base.clone(), token: "pretend".to_owned(), announce: false, alerts: false, status: false, ..BotLink::default() };
    discord::save(work, &bot).map_err(io)?;
    if persona.access_control {
        Access { on: true, ..Access::default() }.save(&usage).map_err(io)?;
    }
    if persona.let_in {
        let profile = Profile { id: PERSON.to_owned(), username: handle(&persona.name), global_name: Some(persona.name.clone()), avatar: None };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        accounts::sign_in(&usage, OTHER_PC, &profile, None, None, now)
            .map_err(|_| AdminError::Invalid("Couldn't make the pretend account.".into()))?;
        accounts::approve(&usage, PERSON).map_err(io)?;
    }

    let mut options = ServerOptions::new(real_site);
    options.addr = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    options.inbox = Some(usage.clone());
    options.discord_api = format!("{base}/discord");
    options.mojang_api = format!("{base}/mojang");
    let site = server::start(options, Arc::new(|_| {}))?;
    Ok(PretendSite { site, stand_in, usage })
}

/// Remove what the last pretend friend left in `work`, and nothing else: it
/// must be empty, or carry the mark this module leaves.
fn empty(work: &Path) -> std::io::Result<()> {
    const MARK: &str = "pretend-site.txt";
    if work.exists() {
        let ours = pretend::is_plain_dir(work) && (work.join(MARK).is_file() || fs::read_dir(work)?.next().is_none());
        if !ours {
            return Err(std::io::Error::other(format!("{} isn't the pretend site's folder", work.display())));
        }
        fs::remove_dir_all(work)?;
    }
    fs::create_dir_all(work)?;
    fs::write(work.join(MARK), "Banada Admin's pretend site. Emptied each time a pretend friend is opened.\n")
}

/// Does the Banada at `exe` know the pretend switch? One from before would
/// just open as itself.
pub fn knows_the_switch(exe: &Path) -> bool {
    let flag = pretend::FLAG.as_bytes();
    fs::read(exe).is_ok_and(|bytes| bytes.windows(flag.len()).any(|w| w == flag))
}

/// Give the pretend friend a folder as empty as a first start, holding only
/// what Banada is told. Only a folder this made is ever emptied.
pub fn fresh_profile(local_app_data: &Path, told: &Pretend) -> Result<(), String> {
    let folder = pretend::folder(local_app_data);
    if folder.symlink_metadata().is_ok() {
        let ours = pretend::is_plain_dir(&folder)
            && (folder.join(pretend::FILE).is_file() || fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_none()));
        if !ours {
            return Err(format!("{} isn't a pretend friend's folder, so it was left alone.", folder.display()));
        }
        // What was told goes last, so a half-emptied folder is still ours.
        for entry in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
            let path = entry.path();
            if entry.file_name() == pretend::FILE {
                continue;
            }
            let gone = if entry.file_type().is_ok_and(|t| t.is_dir()) { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            gone.map_err(|_| "Close the pretend friend's window first, then try again.".to_owned())?;
        }
    }
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(pretend::FILE), serde_json::to_vec_pretty(told)?)
    };
    write().map_err(|e| format!("Couldn't set up the pretend friend's folder: {e}"))
}

/// A Discord username out of a name.
fn handle(name: &str) -> String {
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).take(30).collect();
    if plain.is_empty() {
        "pretend".to_owned()
    } else {
        plain
    }
}

/// Discord's and the bot's answers about the pretend person. Everything else
/// the server tells the bot is taken and dropped.
fn stand_in(persona: &Persona) -> Result<(Arc<tiny_http::Server>, String), AdminError> {
    let trouble = |e: String| AdminError::Invalid(format!("Couldn't start the stand-in for Discord: {e}"));
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").map_err(|e| trouble(e.to_string()))?);
    let addr = server.server_addr().to_ip().ok_or_else(|| trouble("no address".into()))?;
    let profile = serde_json::json!({ "id": PERSON, "username": handle(&persona.name), "global_name": persona.name });
    let role = persona.role.clone();
    let member = serde_json::json!({ "member": true, "roles": role.iter().map(|r| r.id.clone()).collect::<Vec<_>>() });
    let listening = server.clone();
    thread::Builder::new()
        .name("pretend-discord".into())
        .spawn(move || {
            for request in listening.incoming_requests() {
                let path = request.url().split('?').next().unwrap_or_default().to_owned();
                let answer = match path.as_str() {
                    "/discord/oauth2/token" => serde_json::json!({ "access_token": "pretend" }),
                    "/discord/users/@me" => profile.clone(),
                    "/api/banada/roles" => serde_json::json!(role.iter().map(|r| serde_json::json!({ "id": r.id, "name": r.name })).collect::<Vec<_>>()),
                    path if path.starts_with("/api/banada/member/") => member.clone(),
                    _ => serde_json::json!({}),
                };
                let _ = request.respond(tiny_http::Response::from_string(answer.to_string()));
            }
        })
        .map_err(|e| trouble(e.to_string()))?;
    Ok((server, format!("http://{addr}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::{account::SignedIn, identity::ClientId, net::Server};

    fn sign_in(site: &PretendSite) -> banada_core::account::Me {
        let id = ClientId { install_id: "abcdefabcdefabcdefabcdefabcdefab".into(), version: "0.0.0".into(), usage: true };
        let server = Server::new(&format!("http://127.0.0.1:{}", site.port())).unwrap().identified(&id).unwrap();
        let ask = serde_json::json!({ "code": "pretend", "code_verifier": "pretend", "redirect_uri": banada_core::account::REDIRECT });
        let (status, body) = server.post_answer("/auth/discord", &ask).unwrap();
        assert_eq!(status, 200);
        serde_json::from_slice::<SignedIn>(&body).unwrap().me
    }

    #[test]
    fn the_role_lets_in_the_rest_wait_and_the_real_workspace_is_left_alone() {
        let root = std::env::temp_dir().join(format!("banada-pretend-site-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (real, work) = (root.join("real"), root.join("work"));
        fs::create_dir_all(real.join("site")).unwrap();
        let friends = ChosenRole { id: "111".into(), name: "Friends".into() };
        SignInSettings { client_secret: "the-real-secret".into(), required: true, role: Some(friends.clone()), friends_role: None }
            .save(&real)
            .unwrap();
        let listed = |dir: &Path| fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>();
        let before = listed(&real);

        let persona = Persona { name: "Sam Stranger".into(), role: None, signed_in: false, let_in: false, access_control: true, points: 0, chosen: None, buddy_name: String::new() };
        let site = start(&real.join("site"), &real, &work, &persona).unwrap();
        assert!(!sign_in(&site).approved, "no role: they wait");
        site.let_in().unwrap();
        assert!(sign_in(&site).approved);
        drop(site);

        let friend = Persona { role: Some(friends), ..persona.clone() };
        let site = start(&real.join("site"), &real, &work, &friend).unwrap();
        assert!(sign_in(&site).approved, "the role lets them in");
        drop(site);

        let known = Persona { let_in: true, ..persona };
        let site = start(&real.join("site"), &real, &work, &known).unwrap();
        assert!(sign_in(&site).approved);
        drop(site);

        assert_eq!(listed(&real), before, "nothing written beside the real site");
        assert!(listed(&real.join("site")).is_empty());
        assert!(!fs::read_to_string(work.join("discord-signin.json")).unwrap().contains("the-real-secret"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_start_is_a_first_start() {
        let local = std::env::temp_dir().join(format!("banada-pretend-profile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&local);
        let folder = local.join("BanadaPretend");
        let told = Pretend { port: 51000, name: "Sam".into(), ..Pretend::default() };
        fresh_profile(&local, &told).unwrap();
        fs::create_dir_all(folder.join("logs")).unwrap();
        fs::write(folder.join("settings.json"), "{}").unwrap();
        fresh_profile(&local, &told).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        // Something else's folder of that name stays as it is.
        fs::remove_file(folder.join("pretend.json")).unwrap();
        fs::write(folder.join("mine.txt"), "keep").unwrap();
        assert!(fresh_profile(&local, &told).is_err());
        assert!(folder.join("mine.txt").is_file());
        fs::remove_dir_all(local).unwrap();
    }

    #[test]
    fn only_its_own_folder_is_emptied() {
        let dir = std::env::temp_dir().join(format!("banada-pretend-empty-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("mine.txt"), "keep").unwrap();
        assert!(empty(&dir).is_err());
        assert!(dir.join("mine.txt").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }
}
