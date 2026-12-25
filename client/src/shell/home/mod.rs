//! Home. With a buddy it is the village (`page`): the player's igloo and
//! friends, the news at the top left, the Play sign at the top right; what
//! is larger is further down (`below`).
//! Without one it is `plain`.

mod below;
mod haul;
mod news;
mod plain;
mod page;
mod sign;

use banada_core::song::Song;
use eframe::egui;

use super::{buddy::{self, BuddyUi}, Nav};
use crate::{
    features::{Cx, Feature, Playable},
    games::save::IglooSave,
    services::{account::Account, content::ContentChecks, friends::Friends, village::Burst},
};

/// A part of Home under the village.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    /// Whatever comes first.
    More,
    Welcome,
    Play,
    SignIn,
    Message,
    Updates,
}

/// What something on the village's screen asks for.
enum Do {
    Nav(Nav),
    Below(Section),
}

/// Everything Home is shown from.
struct Home<'a, 'c> {
    features: &'a [Box<dyn Feature>],
    cx: &'a mut Cx<'c>,
    content: &'a ContentChecks,
    buddy: &'a mut BuddyUi,
    igloo: &'a IglooSave,
    stall: &'a crate::services::stall::Shelf,
    friends: &'a Friends,
    /// What plays here, for the player's own card in the village.
    song: Option<Song>,
    /// This PC is sharing a Jam.
    hosting: bool,
    account: &'a mut Account,
    /// Banada Wrapped is waiting, with this many cards. Its button is then the
    /// screen's one coral thing.
    parcel: Option<usize>,
    /// Somebody is playing music: the village's bandstand.
    playing: bool,
    /// A firework going off over the village.
    burst: Option<Burst>,
    /// What Brick by Brick's crew brought in while the player was away.
    haul: Option<crate::games::bricks::Haul>,
    /// Games newly opened in the game room.
    new_games: Option<String>,
    /// The line about the hands of the day, and what to press.
    hands: Option<(String, &'static str)>,
    /// Each pack that can start from here, with its feature's place.
    playables: Vec<(usize, Playable)>,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    beside: f32,
    features: &[Box<dyn Feature>],
    cx: &mut Cx,
    content: &ContentChecks,
    buddy: &mut BuddyUi,
    igloo: &IglooSave,
    stall: &crate::services::stall::Shelf,
    friends: &Friends,
    song: Option<Song>,
    hosting: bool,
    account: &mut Account,
    parcel: Option<usize>,
    playing: bool,
    burst: Option<Burst>,
    haul: Option<crate::games::bricks::Haul>,
    new_games: Option<String>,
    hands: Option<(String, &'static str)>,
) -> Option<Nav> {
    #[allow(unused_mut)]
    let mut playables: Vec<(usize, Playable)> = features
        .iter()
        .enumerate()
        .flat_map(|(i, f)| f.playables().into_iter().map(move |p| (i, p)))
        .collect();
    #[cfg(debug_assertions)]
    let parcel = parcel.filter(|_| !preview_word("no-parcel"));
    #[cfg(debug_assertions)]
    playables.extend(preview_play(features));
    let has_buddy = buddy::has_buddy(cx.settings.get());
    let mut home = Home { features, cx, content, buddy, igloo, stall, friends, song, hosting, account, parcel, playing, burst, haul, new_games, hands, playables };
    if has_buddy {
        page::show(ui, beside, &mut home)
    } else {
        plain::show(ui, &mut home)
    }
}

/// Debug builds: is this word in `BANADA_BUDDY_PREVIEW`?
#[cfg(debug_assertions)]
fn preview_word(word: &str) -> bool {
    std::env::var("BANADA_BUDDY_PREVIEW").is_ok_and(|v| v.split_whitespace().any(|w| w == word))
}

/// Debug builds: `play` in `BANADA_BUDDY_PREVIEW` shows a made-up pack that is
/// ready to play (and `no-parcel` puts Wrapped's parcel away).
#[cfg(debug_assertions)]
fn preview_play(features: &[Box<dyn Feature>]) -> Option<(usize, Playable)> {
    if !preview_word("play") {
        return None;
    }
    let i = features.iter().position(|f| f.id() == "minecraft")?;
    let pack = Playable {
        entry_id: "preview".into(),
        name: "Banada SMP".into(),
        detail: "Minecraft 1.21.1 · Fabric · joins play.example.net".into(),
        update: false,
        ready: true,
        status: None,
    };
    Some((i, pack))
}

/// "Good evening" or the like, by the hour of the day.
fn greeting(hour: u16) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        services::{notify::Notifications, settings::SettingsStore, stall::Shelf, tasks::Tasks},
        shell::sizes,
    };

    fn fits(count: usize, haul: Option<u64>) {
        let haul = haul.map(|made| crate::games::bricks::Haul { total: made.into(), rows: vec![("Snowman", made.into())] });
        page_fits(count, haul, IglooSave::default(), false);
    }

    /// Everything bought, out as far as it goes; a few things put away.
    fn full_yard() -> IglooSave {
        use banada_ui::Item;
        let mut igloo = IglooSave { owned: Item::ALL.to_vec(), out: Item::ALL.to_vec(), ..Default::default() };
        crate::games::village::test_everything(&mut igloo.village);
        igloo.out.retain(|i| !matches!(i, Item::Sled | Item::Mailbox));
        igloo
    }

    fn page_fits(count: usize, haul: Option<crate::games::bricks::Haul>, igloo: IglooSave, arranging: bool) {
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (mut settings, _) = SettingsStore::open(None);
        settings.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
        });
        let ctx = egui::Context::default();
        let features = crate::features::all(&mut Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] });
        let (content, stall) = (ContentChecks::default(), Shelf::default());
        let (mut buddy, mut account, mut friends) = (BuddyUi::default(), Account::default(), Friends::default());
        friends.make_up(count);
        sizes::fits(&format!("Home with {count} friends, arranging: {arranging}"), |ui| {
            if arranging {
                buddy.arranging.get_or_insert_with(Default::default);
            }
            let ctx = ui.ctx().clone();
            if let Some(haul) = &haul {
                haul::put_away(&ctx, haul);
            }
            let mut cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
            show(ui, 240.0, &features, &mut cx, &content, &mut buddy, &igloo, &stall, &friends, None, false, &mut account, None, false, None, haul.clone(), None, None);
        });
    }

    /// Its words on Home, at the six sizes: on the page, and on no sign, face
    /// or other bubble, with long words and short.
    #[test]
    fn what_the_buddy_says_covers_nothing() {
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let (mut settings, _) = SettingsStore::open(None);
        settings.update(|s| {
            s.install_id = "0123456789abcdef0123456789abcdef".into();
            s.buddy.name = "Biscuit".into();
        });
        let ctx = egui::Context::default();
        banada_ui::setup(&ctx);
        let features = crate::features::all(&mut Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] });
        let (content, stall, igloo) = (ContentChecks::default(), Shelf::default(), IglooSave::default());
        let long = "A pack came in. I didn't open it. Much. Bring it inside? I can carry it in for you now.";
        for (wide, high) in [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0)] {
            for (count, words) in [(0, "Hi."), (0, long), (5, long), (16, long)] {
                let size = egui::vec2(wide - crate::shell::signpost::width(egui::vec2(wide, high)), high - banada_ui::TITLE_BAR_HEIGHT);
                let (mut buddy, mut account, mut friends) = (BuddyUi::default(), Account::default(), Friends::default());
                buddy.test_words = Some(words.to_owned());
                friends.make_up(count);
                for _ in 0..4 {
                    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| {
                        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                            let ctx = ui.ctx().clone();
                            let mut cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
                            show(ui, 0.0, &features, &mut cx, &content, &mut buddy, &igloo, &stall, &friends, None, false, &mut account, None, false, None, None, None, None);
                        });
                    });
                    out.textures_delta.clear();
                }
                let at = format!("{wide}x{high}, {count} friends, {words:?}");
                let id = egui::Id::unique("speech tag shown");
                let shown = ctx.data(|d| d.get_temp::<Option<(egui::Rect, Vec<egui::Rect>)>>(id)).flatten();
                ctx.data_mut(|d| d.insert_temp(id, None::<(egui::Rect, Vec<egui::Rect>)>));
                let (tag, off) = shown.unwrap_or_else(|| panic!("{at}: nothing said"));
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(tag), "{at}: {tag:?} off the page");
                assert!(off.len() > 4, "{at}: only {off:?} to keep clear of");
                for o in off {
                    assert!(!o.intersect(tag).is_positive(), "{at}: {tag:?} on {o:?}");
                }
            }
        }
    }

    #[test]
    fn the_village_fits_with_nobody() {
        fits(0, None);
    }

    #[test]
    fn the_village_fits_with_friends_and_news() {
        fits(5, Some(2_100_000u32.into()));
    }

    #[test]
    fn the_village_fits_with_many_friends() {
        fits(16, None);
    }

    #[test]
    fn a_full_yard_fits() {
        page_fits(5, None, full_yard(), false);
    }

    #[test]
    fn arranging_fits() {
        page_fits(5, None, full_yard(), true);
    }

    #[test]
    fn arranging_fits_with_many_friends() {
        page_fits(16, None, full_yard(), true);
    }

    #[test]
    fn a_full_yard_fits_with_many_friends() {
        page_fits(16, None, full_yard(), false);
    }

    #[test]
    fn the_greeting_follows_the_clock() {
        assert_eq!(super::greeting(4), "Good evening");
        assert_eq!(super::greeting(5), "Good morning");
        assert_eq!(super::greeting(12), "Good afternoon");
        assert_eq!(super::greeting(18), "Good evening");
    }
}
