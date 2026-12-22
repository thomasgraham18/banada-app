//! Command-line front end for the admin tools. All the real work is in the
//! library (`banada_admin`); this only parses arguments and prints results.

use std::{
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

use banada_admin::{check, content_key_path, keygen, sign_site, prune, publish, read_key, release, start_server, ReleaseOptions, Bump, Event, PackStatus, PublishOptions, ServerOptions};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "banada-admin", version, about = "Build and check the mod server's static files")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Turn a mock directory into the site (catalog.json, manifests, blobs).
    Publish {
        /// The mock directory: <game>/game.json and <game>/<pack>/{GAME,DOCUMENTS,...}
        #[arg(long)]
        mock: PathBuf,
        /// The site folder to write (what the web server serves).
        #[arg(long)]
        site: PathBuf,
        /// Where the site is served from; used for manifest URLs.
        #[arg(long, default_value = "https://banadaapp.thomasg.ca")]
        base_url: String,
        /// Which part of the version to increase for packs whose files changed.
        #[arg(long, value_enum, default_value_t = BumpArg::Patch)]
        bump: BumpArg,
        /// The content key to sign with (default: %USERPROFILE%\.banada\content-key,
        /// or BANADA_CONTENT_KEY). Apps from 0.3.0 refuse unsigned content.
        #[arg(long)]
        content_key: Option<PathBuf>,
    },
    /// Check the site's signatures and sign what has none yet (publish signs
    /// what it writes). Files changed on the server are refused.
    Sign {
        #[arg(long)]
        site: PathBuf,
        #[arg(long)]
        content_key: Option<PathBuf>,
        /// Sign every file as it is now, even ones whose signature no longer
        /// matches. Only after checking nobody else changed them.
        #[arg(long)]
        trust_site_as_it_is: bool,
    },
    /// Check that a site is complete and undamaged, as a client would see it.
    Check {
        #[arg(long)]
        site: PathBuf,
    },
    /// Publish Polar Pulse's music pack (night-1.ogg to night-6.ogg in
    /// `--from`) for approved friends, or take it off with --remove.
    Music {
        #[arg(long)]
        site: PathBuf,
        #[arg(long, required_unless_present = "remove")]
        from: Option<PathBuf>,
        #[arg(long)]
        remove: bool,
        #[arg(long)]
        content_key: Option<PathBuf>,
    },
    /// The owner's own Snow Market things, for approved friends: add one with
    /// --picture, or take one off the stall (or put it back) with --off/--on.
    /// With neither, lists them.
    Stall {
        #[arg(long)]
        site: PathBuf,
        /// A PNG with a see-through background, at most 512 by 512 and 512 KB.
        #[arg(long, requires_all = ["name", "price"])]
        picture: Option<PathBuf>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "")]
        about: String,
        /// In shells.
        #[arg(long)]
        price: Option<String>,
        /// Hangs over the igloo instead of standing by it.
        #[arg(long)]
        sky: bool,
        /// Not for sale before this day (2027-03-01).
        #[arg(long)]
        from: Option<String>,
        /// How it moves: sway, bob, spin, breathe, hop, flicker, glow, wiggle
        /// or drift. Without it, it is still.
        #[arg(long, requires = "picture", value_parser = motion_word)]
        motion: Option<banada_core::stall::Motion>,
        /// 1 slow, 2 normal, 3 quick.
        #[arg(long, requires = "motion", value_parser = clap::value_parser!(u8).range(1..=3))]
        pace: Option<u8>,
        #[arg(long, value_name = "ID", conflicts_with_all = ["picture", "on"])]
        off: Option<String>,
        #[arg(long, value_name = "ID", conflicts_with = "picture")]
        on: Option<String>,
        #[arg(long)]
        content_key: Option<PathBuf>,
    },
    /// List blobs no manifest uses; add --yes to delete them.
    Prune {
        #[arg(long)]
        site: PathBuf,
        #[arg(long)]
        yes: bool,
    },
    /// Serve the site folder over HTTP (what the Cloudflare Tunnel points at)
    /// until you press Ctrl+C.
    Serve {
        #[arg(long)]
        site: PathBuf,
        #[arg(long, default_value_t = banada_admin::server::DEFAULT_PORT)]
        port: u16,
        /// Address to listen on. Keep 127.0.0.1 so only this PC (and the tunnel) can connect.
        #[arg(long, default_value = "127.0.0.1")]
        bind: IpAddr,
    },
    /// Show which friends use Banada and what they fetched, from the usage
    /// log the server keeps in `usage\` beside the site folder.
    Usage {
        #[arg(long)]
        site: PathBuf,
    },
    /// Which PCs are the owner's: only they get a private release, and the
    /// "closed for work" switch never shuts them out. Prints how many are
    /// known; fails when there is none.
    OwnerPc {
        #[arg(long)]
        site: PathBuf,
        /// Add this PC, by the id of the Banada installed on it.
        #[arg(long)]
        this_pc: bool,
    },
    /// Give everyone the private release, the same files and signature.
    Promote {
        #[arg(long)]
        site: PathBuf,
        /// The public key built into the app.
        #[arg(long)]
        public_key_file: PathBuf,
    },
    /// Make a signing key: the release key (app updates) or the content key
    /// (pack lists). Keep it outside the repo and back it up: without the
    /// release key installed copies can't be updated, without the content
    /// key they can't get new packs.
    Keygen {
        /// Where to write the private key (refuses to overwrite).
        #[arg(long)]
        out: PathBuf,
    },
    /// Publish a new version of the app into <site>/app/ (signed latest.json).
    Release {
        #[arg(long)]
        site: PathBuf,
        /// e.g. 0.2.0 (no leading v)
        #[arg(long)]
        version: String,
        /// A text file with the release notes players see.
        #[arg(long)]
        notes: PathBuf,
        /// The Inno Setup installer (.exe).
        #[arg(long)]
        installer: PathBuf,
        /// The portable zip.
        #[arg(long)]
        portable: PathBuf,
        /// The private key from `keygen`.
        #[arg(long)]
        key: PathBuf,
        /// The public key the app has built in (client/release_pubkey.txt).
        /// If given, refuses to release with a key that doesn't match it.
        #[arg(long)]
        public_key_file: Option<PathBuf>,
        /// Release even if the version isn't newer than the one in app/.
        #[arg(long)]
        force: bool,
        /// Whose release, as the file names start: banada, or banada-panel for the
        /// standalone server app.
        #[arg(long, default_value = "banada")]
        app: String,
    },
    /// Import a Prism instance export (zip) as a Minecraft pack in
    /// <workspace>/mock/minecraft/<id>. Worlds, Distant Horizons data,
    /// screenshots, logs and crash reports are left out. Importing again
    /// replaces the instance (publish then makes the next version).
    ImportPrism {
        /// The admin workspace (holds mock/ and site/).
        #[arg(long)]
        workspace: PathBuf,
        /// The zip Prism's "Export Instance" made.
        #[arg(long)]
        zip: PathBuf,
        /// The pack id (letters, digits, - and _).
        #[arg(long)]
        id: String,
        /// Display name for a new pack (default: the instance's name in Prism).
        #[arg(long)]
        name: Option<String>,
        /// Only show what would ship; change nothing.
        #[arg(long)]
        preview: bool,
    },
    /// Print the public key of a release key file.
    Pubkey {
        #[arg(long)]
        key: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum BumpArg {
    Patch,
    Minor,
    Major,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `--motion`'s word.
fn motion_word(word: &str) -> Result<banada_core::stall::Motion, String> {
    use banada_core::stall::Motion;
    Motion::of_word(word).ok_or_else(|| format!("use one of: {}", Motion::ALL.map(Motion::word).join(", ")))
}

fn human(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        b if b < 1024 * 1024 * 1024 => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
        b => format!("{:.2} GB", b as f64 / (1024.0 * 1024.0 * 1024.0)),
    }
}

/// The content key: the given file, or the usual place.
fn content_key_for(path: Option<PathBuf>) -> banada_admin::Result<ed25519_dalek::SigningKey> {
    let path = path.or_else(content_key_path).ok_or_else(|| {
        banada_admin::AdminError::Invalid("no content key given and no user folder to look in".into())
    })?;
    if !path.is_file() {
        return Err(banada_admin::AdminError::Invalid(format!(
            "there is no content key at {}: restore it from your backup, or (first time only) \
             make one with `banada-admin keygen --out {}` and put its public key in client/content_pubkey.txt",
            path.display(),
            path.display()
        )));
    }
    read_key(&path)
}

fn run(cli: Cli) -> banada_admin::Result<ExitCode> {
    match cli.command {
        Command::ImportPrism { workspace, zip, id, name, preview } => {
            let p = banada_admin::preview_export(&zip)?;
            p.check()?;
            if let Ok(info) = &p.info {
                println!("{}", info.summary());
            }
            println!("Ships: {} files, {}", p.ships.len(), human(p.total_bytes()));
            for (group, n) in banada_admin::ExportPreview::groups(p.ships.keys()) {
                println!("  {group:<40} {n}");
            }
            println!("Never shipped: {} files", p.never.len());
            for (group, n) in banada_admin::ExportPreview::groups(p.never.iter()) {
                println!("  {group:<40} {n}");
            }
            for (path, why) in &p.ignored {
                println!("Left out: {path} ({why})");
            }
            if preview {
                return Ok(ExitCode::SUCCESS);
            }
            let name = name.or(p.instance_name.clone()).unwrap_or_else(|| id.clone());
            let ws = banada_admin::Workspace::new(workspace);
            let report = banada_admin::import_export(&ws, &zip, &id, &name)?;
            println!(
                "\n{} {}: {} files, {}. Publish to send it to friends.",
                if report.replaced { "Replaced the instance of" } else { "Imported" },
                report.pack_id,
                report.files,
                human(report.bytes)
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Publish { mock, site, base_url, bump, content_key } => {
            // Read the key first: no point publishing what can't be signed.
            let key = content_key_for(content_key)?;
            // Refuse to build on a site someone else changed.
            sign_site(&site, &key, &[])?;
            let opts = PublishOptions {
                notes: None,
                mock,
                site,
                base_url,
                bump: match bump {
                    BumpArg::Patch => Bump::Patch,
                    BumpArg::Minor => Bump::Minor,
                    BumpArg::Major => Bump::Major,
                },
                only: None,
            };
            let report = publish(&opts, &|event| match event {
                Event::Pack { id } => eprintln!("reading {id}"),
                Event::Hashing { file, .. } => eprintln!("  hashing {file}"),
                Event::BlobAdded { file, bytes } => eprintln!("  + blob {file} ({})", human(bytes)),
            })?;
            println!();
            for p in &report.packs {
                let what = match &p.status {
                    PackStatus::New { version } => format!("new       v{version}"),
                    PackStatus::Updated { from, to } => format!("updated   v{from} -> v{to}"),
                    PackStatus::Unchanged { version } => format!("unchanged v{version}"),
                };
                println!("{:<28} {what:<24} {} files, {}", p.id, p.files, human(p.bytes));
            }
            for id in &report.skipped {
                println!("{id:<28} skipped (draft)");
            }
            println!(
                "\n{} new blob(s); catalog.json {}.",
                report.blobs_added,
                if report.catalog_changed { "updated" } else { "unchanged" }
            );
            let signed = sign_site(&opts.site, &key, &report.written)?;
            println!("{signed} signature(s) written.");
            Ok(ExitCode::SUCCESS)
        }
        Command::Music { site, from, remove, content_key } => {
            match from {
                Some(from) if !remove => {
                    let key = content_key_for(content_key)?;
                    let pack = banada_admin::music::publish_music(&site, &from, &key)?;
                    let nights: Vec<String> = pack.tracks.iter().map(|t| t.night.to_string()).collect();
                    println!("Music pack published: Nights {}. Only approved PCs get it, and only while access control is on.", nights.join(", "));
                }
                _ => {
                    banada_admin::music::remove_music(&site)?;
                    println!("Music pack taken off the site.");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Stall { site, picture, name, about, price, sky, from, motion, pace, off, on, content_key } => {
            use banada_admin::stall;
            if let Some(path) = picture {
                let price = price.unwrap_or_default().parse().map_err(|_| banada_admin::AdminError::Invalid("The price has to be a whole number of shells.".into()))?;
                let movement = motion.map(|motion| (motion, pace.unwrap_or(banada_core::stall::NORMAL_PACE)));
                let words = stall::Words { name: name.unwrap_or_default(), about, price, from, movement };
                let (bytes, seen) = stall::read_picture(&path)?;
                for warning in seen.warnings() {
                    println!("Note: {warning}");
                }
                let place = if sky { banada_core::stall::Place::Sky } else { banada_core::stall::Place::Ground };
                let thing = stall::add(&site, &words, place, &bytes, &content_key_for(content_key)?)?;
                println!("On the stall as {}. Only approved PCs get it, and only while access control is on.", thing.id);
            } else if off.is_some() || on.is_some() {
                let is_off = off.is_some();
                let id = off.or(on).unwrap_or_default();
                stall::set_off(&site, &id, is_off, &content_key_for(content_key)?)?;
                println!("{id} is {} the stall.", if is_off { "off" } else { "on" });
            } else {
                for t in stall::published(&site).map(|p| p.things).unwrap_or_default() {
                    println!("{}  {}  {}{}", t.id, t.name, t.price.count(), if t.off { "  (off)" } else { "" });
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Sign { site, content_key, trust_site_as_it_is } => {
            let key = content_key_for(content_key)?;
            let mut all = Vec::new();
            if trust_site_as_it_is {
                all.push(site.join("catalog.json"));
                if let Ok(dir) = std::fs::read_dir(site.join("manifests")) {
                    all.extend(dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")));
                }
            }
            println!("{} signature(s) written.", sign_site(&site, &key, &all)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Check { site } => {
            let report = check(&site)?;
            for w in &report.warnings {
                println!("warning: {w}");
            }
            for p in &report.problems {
                println!("PROBLEM: {p}");
            }
            if report.problems.is_empty() {
                println!("ok: {} pack(s), {} blob(s) verified", report.packs, report.blobs);
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Command::Prune { site, yes } => {
            let orphans = prune(&site, yes)?;
            for path in &orphans {
                println!("{}{}", if yes { "deleted " } else { "unused  " }, path.display());
            }
            match (orphans.len(), yes) {
                (0, _) => println!("nothing to prune"),
                (n, true) => println!("deleted {n} file(s)"),
                (n, false) => println!("{n} unused file(s); run again with --yes to delete them"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Keygen { out } => {
            let public = keygen(&out)?;
            println!("private key written to {}", out.display());
            println!("BACK IT UP somewhere safe and never commit or share it.");
            println!("public key (put it in client/release_pubkey.txt or client/content_pubkey.txt):\n{public}");
            Ok(ExitCode::SUCCESS)
        }
        Command::Pubkey { key } => {
            let key = read_key(&key)?;
            println!("{}", banada_core::update::to_hex(key.verifying_key().as_bytes()));
            Ok(ExitCode::SUCCESS)
        }
        Command::Release { site, version, notes, installer, portable, key, public_key_file, force, app } => {
            use banada_admin::AdminError;
            let notes = std::fs::read_to_string(&notes).map_err(|e| AdminError::io(&notes, e))?;
            let key = read_key(&key)?;
            if let Some(path) = public_key_file {
                let text = std::fs::read_to_string(&path).map_err(|e| AdminError::io(&path, e))?;
                let expected = banada_core::update::parse_public_key(&text)?;
                if expected != key.verifying_key() {
                    return Err(AdminError::Invalid(format!(
                        "this key doesn't match {}; installed copies would reject the release",
                        path.display()
                    )));
                }
            }
            let report = release(&ReleaseOptions {
                app,
                site,
                version,
                notes,
                installer,
                portable,
                key,
                force,
            })?;
            let r = &report.release;
            println!("released {}", r.version);
            for f in [&r.installer, &r.portable] {
                println!("  {} ({}, sha256 {})", f.file, human(f.size), f.sha256);
            }
            println!("signed with public key {}", report.public_key);
            Ok(ExitCode::SUCCESS)
        }
        Command::OwnerPc { site, this_pc } => {
            use banada_admin::{private, AdminError};
            let dir = banada_admin::usage::dir_for_site(&site);
            let mut owner = private::Owner::read(&dir).map_err(AdminError::Invalid)?;
            if this_pc {
                if let Some(id) = private::this_pcs_id() {
                    if owner.pcs.insert(id) {
                        owner.save(&dir).map_err(|e| AdminError::io(&dir, e))?;
                    }
                }
            }
            if owner.pcs.is_empty() {
                return Err(AdminError::Invalid(
                    "no PC is marked as yours: open Banada on this PC once, or add one in Banada Admin".into(),
                ));
            }
            println!("{}", owner.pcs.len());
            Ok(ExitCode::SUCCESS)
        }
        Command::Promote { site, public_key_file } => {
            use banada_admin::AdminError;
            let text = std::fs::read_to_string(&public_key_file).map_err(|e| AdminError::io(&public_key_file, e))?;
            let release = banada_admin::release::promote(&site, &banada_core::update::parse_public_key(&text)?)?;
            println!("everyone now gets {}", release.version);
            Ok(ExitCode::SUCCESS)
        }
        Command::Usage { site } => {
            let dir = banada_admin::usage::dir_for_site(&site);
            print!("{}", banada_admin::usage::report(&banada_admin::usage::summarize(&dir)));
            Ok(ExitCode::SUCCESS)
        }
        Command::Serve { site, port, bind } => {
            let mut opts = ServerOptions::with_inbox(site.clone());
            opts.addr = SocketAddr::new(bind, port);
            let usage = Arc::new(banada_admin::usage::UsageLog::new(banada_admin::usage::dir_for_site(&site)));
            let server = start_server(
                opts,
                usage.wrap(Arc::new(|r| println!("{} {} {} {}", r.method, r.path, r.status, human(r.bytes)))),
            )?;
            let addr = server.local_addr();
            println!("serving {} at http://{addr}", site.display());
            if !bind.is_loopback() {
                println!("warning: listening on {bind}, so other computers can connect directly");
            }
            println!("press Ctrl+C (or close this window) to stop serving\n");
            // Runs until Ctrl+C ends the process, or the server fails.
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if let Some(why) = server.failure() {
                    return Err(banada_admin::AdminError::Invalid(why));
                }
            }
        }
    }
}
