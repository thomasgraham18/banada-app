//! Every option in Settings, in one list: the sections show their part of it
//! and the search looks through all of it. How each is drawn is `draw`'s.

use banada_core::buddy::Voice;
use crate::services::{
    cuts::{cut, Cut},
    optins::{self, OptIn, Seen},
    igloo_sound, place_sounds, table_music, voices,
    settings::Settings,
    volumes::Kind,
};

use super::super::{buddy, sign_in};
use super::Tab;

#[derive(Clone, Copy)]
pub(super) enum Id {
    Theme,
    Size,
    Graphics,
    Rest,
    Fire,
    Town,
    Start,
    Boot,
    Tray,
    Dnd,
    Table,
    Player,
    Tour,
    Useful,
    Dance,
    Rude,
    AppVolume,
    SoundOf(Kind),
    Mitten,
    RoomSound,
    TableMusic,
    Music,
    RudeSurprise,
    BuddyVoice,
    Visits,
    Desk,
    Account,
    Minecraft,
    Offline,
    Sharing(&'static OptIn),
    Talk,
    Discord,
    Doors,
    Daily,
    Hours,
    NewApp,
    AutoApp,
    NewPacks,
    AutoPacks,
    Code,
    Usage,
    About,
    RustDesk,
}

pub(super) struct Opt {
    pub id: Id,
    pub tab: Tab,
    pub group: &'static str,
    pub title: String,
    /// The line under the title.
    pub words: String,
    /// What the pointer is told on top of that.
    pub tip: String,
    /// What else a player might type when looking for it.
    keys: String,
}

impl Opt {
    /// Does every word of `find` (in small letters) turn up in it?
    pub fn found(&self, find: &str, section: &str) -> bool {
        let all = format!("{} {} {} {} {} {}", self.title, self.words, self.tip, self.keys, section, self.group).to_lowercase();
        find.split_whitespace().all(|w| all.contains(w))
    }
}

/// What the list depends on, beside the settings.
pub(super) struct Facts {
    pub owner: Option<String>,
    /// How the last look for new packs went.
    pub content_line: String,
    pub app_line: String,
    /// When the PC was last checked, "today" or a date.
    pub checked: Option<String>,
}

/// A sharing choice's shorter words here; its full words are the tip.
fn sharing_words(o: &'static OptIn) -> (&'static str, &'static str, &'static str) {
    match o.id {
        "song" => ("The song I'm listening to", "Title and artist, from music players and music sites, not videos. Never saved.", "share spotify music sound"),
        "pc-card" => ("My PC card", "Your processor, graphics card, memory, SSD or hard disk, and a score out of 1000. Nothing else.", "share specs score hardware"),
        "pack-activity" => ("What I install and update", "A short line under your buddy. It goes away after 7 days.", "share mods"),
        "discord-game" => ("Show the game I'm playing", "The name of the Steam or Epic game on this PC. It never goes to Banada's site.", "rich presence steam epic discord"),
        _ => (o.title, o.words, "share"),
    }
}

/// The options there are for this player, in the order of the sections.
pub(super) fn all(s: &Settings, facts: &Facts) -> Vec<Opt> {
    let mut list: Vec<Opt> = Vec::new();
    let name = s.buddy.name.clone();
    let has = buddy::has_buddy(s);
    let friends = sign_in::offered(s);
    let owner = facts.owner.clone().unwrap_or_else(|| "the person who runs the server".to_owned());
    let mut add = |id, tab, group, title: &str, words: &str, tip: &str, keys: &str| {
        list.push(Opt { id, tab, group, title: title.to_owned(), words: words.to_owned(), tip: tip.to_owned(), keys: keys.to_owned() });
    };

    use Id::*;
    add(Theme, Tab::Look, "Colours", "Theme", "", "", "dark light mode color colour colours white");
    add(Size, Tab::Look, "Size", "How big everything is", "Also Ctrl and + or -, or Ctrl and the scroll wheel.", "", "zoom scale text font bigger smaller");
    add(Mitten, Tab::Look, "The mouse", "Mitten mouse", "Points, opens over a chip and closes when you hold one.", "Off: the mouse Windows has. It keeps its own size, also if you made the Windows one bigger.", "cursor pointer arrow hand mitten");
    add(Graphics, Tab::Look, "Movement", "Graphics", "", "", "fps frames slow performance potato lag");
    add(Rest, Tab::Look, "Movement", "Pause animations when I click away", "Everything stands still while another window is in front.", "", "motion");
    add(Fire, Tab::Look, "Movement", "Fire on your chips", "Igloo 21: your chips light up on big bets and winning streaks.", "Turn it off if the table stutters.", "igloo chips flames aura");

    if has {
        add(
            Town,
            Tab::Look,
            "The village",
            "Weather in your village",
            "Type your town and Home shows its weather and time of day. The town goes to the weather service, Open-Meteo, not to Banada. Friends never see it.",
            "What you type goes to Open-Meteo once, to find the town. After that it gets the town's place to about 10 km, and sees your internet address as any website does. Weather data by Open-Meteo.com (CC BY 4.0).",
            "weather town city snow rain day night sunrise location",
        );
    }

    add(Start, Tab::Open, "When Banada opens", "Start on", "", "", "first page startup home");
    if cfg!(windows) {
        add(Boot, Tab::Open, "When Banada opens", "Start with Windows", "Banada waits by the clock after you sign in.", "", "startup boot autostart tray");
    }
    add(Tray, Tab::Open, "When I close it", "Keep running by the clock", "So it can tell you when a pack has a new version. Right-click its icon to quit.", "", "tray background quit exit close");
    let quiet = if has { format!("No Windows pop-ups, and {name} keeps quiet. New versions still show on Home and in Activity.") } else { "No Windows pop-ups. New versions still show on Home and in Activity.".to_owned() };
    add(Dnd, Tab::Open, "What it tells me", "Do Not Disturb", &quiet, "Stops Banada's Windows pop-ups, and your buddy's chatter and waving when a friend comes in.", "notifications quiet mute popup sound");
    // Only friends who are signed in have a table to sit at.
    if friends && has {
        add(Table, Tab::Open, "What it tells me", "Tell me when a friend opens a table", "A pop-up for any game, at most every half hour for each friend. Do Not Disturb stops it too.", "", "notifications game night");
    }
    let voice = if cut(Cut::PlayInVoice) { "" } else { ", unless you press Play in voice" };
    let player = format!("At the bottom of Banada and on the taskbar. What you listen to stays on this PC{voice}.");
    add(
        Player,
        Tab::Open,
        "What it tells me",
        "Show the music player",
        &player,
        "While Spotify or another player is playing or paused on this PC, a small player shows at the bottom of Banada, and \
         Banada's preview on the taskbar gets Previous, Play or Pause and Next. It needs no sign-in.",
        "spotify song media sound",
    );
    if has {
        add(Tour, Tab::Open, "How much Banada", "Show me around", "Mr. Walrus's two-minute tour.", "Mr. Walrus's two-minute tour of Banada.", "tutorial guide help");
        add(Useful, Tab::Open, "How much Banada", "Just the useful stuff", &format!("The simple Banada, without {name} and the games. Nothing is lost."), "", "simple no buddy hide games");
    } else if s.just_useful && !name.is_empty() {
        add(Useful, Tab::Open, "How much Banada", &super::super::simple::words::bring_back(&name), &format!("{name} and the games, as you left them."), "", "simple buddy games back");
    }
    add(AppVolume, Tab::Sound, "All of Banada", "All of Banada", "", "", "sound audio volume loud quiet louder mute silent master whole app");
    for kind in Kind::ALL {
        let (there, tip, keys) = match kind {
            Kind::Music => (table_music::HAVE || igloo_sound::has_song(), "At the tables and on Banada's pages. It stops while anything else plays on this PC.", "background table song"),
            Kind::Voices => (voices::HAVE, "A few made-up words when your buddy, Ellie or Mr. Walrus speaks.", "buddy talk speak hunter"),
            Kind::Cards => (has, "Dealing, turning and shuffling at Mr. Walrus's tables.", "effects casino poker holdem igloo 21"),
            Kind::Chips => (has, "Chips put down, swept up and won.", "effects casino poker holdem igloo 21 shells win"),
            Kind::Fire => (place_sounds::HAVE || place_sounds::HAVE_ROOM, "The village on Home and the igloo: wind, fire, and steps in the snow.", "village ambience campfire footsteps room"),
            Kind::Games => (has, "Plinko, Brick by Brick, and the blocks of your island.", "effects brick by brick island blocks"),
            Kind::Buttons => (true, "The soft tap of Banada's buttons.", "clicks effects keyboard key tap thock"),
            Kind::Popups => (cfg!(windows) || cfg!(feature = "ui-testing") || cfg!(test), "The sound Windows makes when Banada tells you something.", "notifications toast"),
        };
        if there {
            add(SoundOf(kind), Tab::Sound, "All of Banada", kind.name(), "", tip, &format!("sound audio volume loud quiet louder mute {keys}"));
        }
    }
    if table_music::HAVE || igloo_sound::has_song() {
        let tables = if table_music::HAVE { "Quiet music at Igloo 21, Hold'em and Plinko." } else { "Quiet music at Igloo 21." };
        add(TableMusic, Tab::Sound, "More", "Music at the tables", "", tables, "sound audio mute music background casino poker holdem igloo 21");
    }
    if table_music::HAVE {
        add(Music, Tab::Sound, "More", "Music on Banada's pages", "", "The same as the Music key at the top.", "sound audio mute pause music background");
    }
    if place_sounds::HAVE_ROOM {
        add(RoomSound, Tab::Sound, "More", "Room sound in the igloo", "", "The wind and the fire in the game room and at every game played there.", "sound audio mute ambience fire wind igloo 21 plinko room");
    }
    if Voice::ALL.iter().any(|&v| voices::has(v)) {
        add(BuddyVoice, Tab::Sound, "More", "Your buddy's voice", "", "Who speaks for your buddy. Its age and temper change how.", "sound voice accent speak talk buddy");
    }
    if voices::HAVE {
        add(RudeSurprise, Tab::Sound, "More", "Hunter's rude surprise", "", "Very rarely, in real and crude English. Off too while rude lines are off.", "sound easter egg swear crude voice");
    }

    if has {
        add(
            Dance,
            Tab::Buddy,
            "At home",
            "Dances to my music",
            &format!("And may say something about the song. What {name} hears never leaves your PC."),
            &format!("When music or a video plays on this PC, {name} dances to its beat. Banada listens to the sound to find it; nothing is saved or sent."),
            "music dance sound",
        );
        add(Rude, Tab::Buddy, "At home", "Unhinged", &format!("{name} sometimes says rude, crude, out-of-line stuff."), "", "swearing rude");
        add(
            Visits,
            Tab::Buddy,
            "At home",
            "Let buddies visit",
            "Friends' buddies drop by and may leave a few shells. Yours never leaves home, but may wander over.",
            "Friends can send their buddy over to yours, and now and then one wanders over by itself. It leaves a few shells, \
             a sardine or just footprints. Off, nobody visits and yours never wanders.",
            "visit friends",
        );
        add(
            Desk,
            Tab::Buddy,
            "On my desktop",
            &format!("Let {name} out on my desktop"),
            "It strolls along the bottom of your main screen. Click to make it hop, double-click to open Banada, right-click to send it home. It leaves for games, anything full screen and battery.",
            &format!("{name} strolls while Banada is open or in the tray."),
            "overlay desktop pet",
        );
    }

    if friends {
        add(Account, Tab::Friends, "Your account", "Your account", "Signed in with Discord", "", "discord login sign out sign in");
        if let Some(mc) = s.account.as_ref().filter(|a| a.approved).and_then(|a| a.minecraft.as_ref()) {
            let words = if mc.may_join {
                format!("It gets you on the server by itself. {owner} sees it, and the site checks it with Mojang.")
            } else {
                format!("Save it, then ask {owner} to approve you for the Minecraft server. {owner} sees it, and the site checks it with Mojang.")
            };
            add(Minecraft, Tab::Friends, "Your account", "Your Minecraft name", &words, "", "whitelist mojang username");
        }
    }
    let group = "What friends see in Banada";
    let seen = if has { format!("Friends still see {name}, but you look offline.") } else { "Friends still see your buddy, but you look offline.".to_owned() };
    add(Offline, Tab::Friends, group, "Appear offline", &seen, "", "invisible hide status");
    for o in optins::offered().filter(|o| o.seen == Seen::InBanada) {
        let (title, words, keys) = sharing_words(o);
        add(Sharing(o), Tab::Friends, group, title, words, o.words, keys);
    }
    if !cut(Cut::Thaw) {
        add(
            Talk,
            Tab::Friends,
            group,
            "Friends hear about my games",
            "Mr. Walrus jokes in Thaw & Order about who beat who.",
            "Thaw & Order: Mr. Walrus jokes about who beat who, and friends see it. Off, none mention you.",
            "thaw order jokes",
        );
    }
    let group = "On my Discord profile";
    add(
        Discord,
        Tab::Friends,
        group,
        "Show Banada",
        "Which Banada game you're at and how it's going, or your Minecraft pack and for how long.",
        "While Discord is open on this PC, your profile shows where you are in Banada, a line from Mr. Walrus and a Get Banada button.",
        "rich presence status discord",
    );
    for o in optins::offered().filter(|o| o.seen == Seen::OnDiscord) {
        let (title, words, keys) = sharing_words(o);
        add(Sharing(o), Tab::Friends, group, title, words, o.words, keys);
    }

    add(Doors, Tab::Pc, "Tools", "Tools", "", "", "");
    let last = facts.checked.as_ref().map_or_else(String::new, |day| format!("Last checked {day}. "));
    add(
        Daily,
        Tab::Pc,
        "Quiet checks",
        "Banada checks this PC once a day",
        &format!("{last}You only hear about it on Home, when something needs you. It waits for games, and changes nothing."),
        "It waits while a game or a full-screen program is up. It only looks: nothing is changed or deleted.",
        "health check my pc",
    );
    add(
        Hours,
        Tab::Pc,
        "Quiet checks",
        "Count my game hours",
        "Steam, Epic, Minecraft and full-screen games. The hours stay on this PC.",
        "Steam and Epic games, Minecraft, and games Windows knows about while they fill the screen. Counted while Banada is running, also by the clock.",
        "playtime hours played",
    );

    add(NewApp, Tab::Updates, "Banada", "Look for a new Banada", &facts.app_line, "", "update version upgrade");
    add(AutoApp, Tab::Updates, "Banada", "Look by itself", "", "Check for updates automatically.", "automatic updates");
    add(
        NewPacks,
        Tab::Updates,
        "Mods and files",
        "Look for new mods and files",
        &format!("{} Nothing updates until you press the button.", facts.content_line),
        "Banada looks for new versions of the packs you installed or downloaded.",
        "update packs content",
    );
    add(AutoPacks, Tab::Updates, "Mods and files", "Look every 15 minutes while Banada is open", "", "", "automatic updates packs");

    add(Code, Tab::Help, "Who uses Banada", "This PC's code", &format!("If {owner} asks for it, send this. It says nothing about you."), "", "id code copy approve");
    add(
        Usage,
        Tab::Help,
        "Who uses Banada",
        "Send Banada's activity log",
        "What you download, whether installs worked, and what was slow or broke. Off, friends see nothing of you in Banada either.",
        "Banada tells its own site a random code for this PC and its version. Friends on the same server see your buddy and first name.",
        "privacy telemetry log data sent",
    );
    add(About, Tab::Help, "About this Banada", "Version and files", "", "", "version log diagnostics folder portable data");
    add(RustDesk, Tab::Help, "About this Banada", "Request help uses RustDesk", "A separate free program (AGPL-3.0 licence).", "", "remote control licence");
    list
}
