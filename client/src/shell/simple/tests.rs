use banada_core::{
    account::{Keep, Me, Resident},
    buddy::Buddy,
};

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Rect};

use super::*;
use crate::shell::signpost;
use crate::{
    services::account::{know, somebody},
    shell::sign_in::{door, Door},
};

const ID: &str = "0123456789abcdef0123456789abcdef";

fn new_person() -> Settings {
    Settings {
        install_id: ID.into(),
        sign_in_ready: true,
        ..Settings::default()
    }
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
    s.buddy.residents = vec![Resident {
        name: "Old".into(),
        buddy: Buddy::of(ID),
    }];
    assert!(!simple(&s));
    let mut s = new_person();
    s.buddy.gradual = Some(false);
    assert!(!simple(&s));
}

#[test]
fn a_new_pc_is_full_as_soon_as_the_account_brings_the_buddy() {
    let mut s = new_person();
    assert!(simple(&s));
    let keep = Keep {
        name: "Bolt".into(),
        days: 40,
        ..Keep::default()
    };
    know(
        &mut s,
        Me {
            keep: Some(keep),
            ..somebody("sam")
        },
    );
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
    let newer = Keep {
        name: "Biscuit".into(),
        days: 30,
        ..Keep::default()
    };
    know(
        &mut s,
        Me {
            keep: Some(newer),
            ..somebody("sam")
        },
    );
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
    let wipe = banada_core::buddy::Wipe {
        number: 1,
        at: u64::MAX,
        everything: 0,
    };
    assert_eq!(buddy::wipe(&mut s, &wipe), Some(true));
    assert!(!s.just_useful && !simple(&s));
}

#[test]
fn bringing_it_back_asks_for_the_lights() {
    let (mut settings, _) = SettingsStore::open(None);
    settings
        .update(|s| (s.buddy.name, s.just_useful, s.wants_buddy) = ("Biscuit".into(), true, true));
    bring_back(&mut settings);
    let s = settings.get();
    assert!(!s.just_useful && !s.wants_buddy && s.reveal_due);
}

#[test]
fn the_button_waits_for_a_yes_only_where_one_is_needed() {
    let mut s = new_person();
    assert_eq!(gate(&s, None), Gate::SignIn);
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::SignIn);
    assert_eq!(
        gate(&s, Some(&SignState::Ready)),
        Gate::Open,
        "what is installed plays"
    );
    s.account = Some(Me {
        approved: false,
        ..somebody("sam")
    });
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Owner);
    s.account = Some(somebody("sam"));
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Open);
    // Sign-in not set up: the button just installs.
    let s = Settings::default();
    assert_eq!(gate(&s, Some(&SignState::Install)), Gate::Open);
}

#[test]
fn everything_not_about_buddies_is_behind_a_picture() {
    let ids = [
        "mods",
        "minecraft",
        "downloads",
        "send",
        "winutil",
        "requests",
    ];
    let [mods, files, pc, movies] = places(&ids);
    assert_eq!(mods, [Page::Feature(0), Page::Feature(1)]);
    assert_eq!(files, [Page::Feature(2), Page::Feature(3)]);
    assert_eq!(
        pc,
        [Page::CheckPc, Page::Feature(4), Page::Space, Page::Hours]
    );
    assert_eq!(movies, [Page::Feature(5)]);
    assert!(
        places(&ids[..5])[3].is_empty(),
        "no picture for what isn't there"
    );
}

/// Every rectangle something is drawn or pressed in, by name.
type Parts = Vec<(&'static str, Rect)>;

fn check(
    what: &str,
    window: Rect,
    parts: &Parts,
    apart: impl Fn(&str, &str) -> bool,
    out: &mut Vec<String>,
) {
    for (name, r) in parts {
        if !window.expand(0.6).contains_rect(*r) {
            out.push(format!("{what}: {name} {r:?} leaves the window"));
        }
    }
    for (i, (a, ra)) in parts.iter().enumerate() {
        for (b, rb) in &parts[i + 1..] {
            if apart(a, b) && ra.shrink(0.6).intersects(rb.shrink(0.6)) {
                out.push(format!("{what}: {a} {ra:?} over {b} {rb:?}"));
            }
        }
    }
}

fn readable(what: &str, lines: &[&layout::Line], out: &mut Vec<String>) {
    for line in lines {
        if let Some(small) = line
            .job
            .sections
            .iter()
            .find(|s| s.format.font_id.size < layout::LEAST_TEXT - 0.01)
        {
            out.push(format!(
                "{what}: {:?} at {} points",
                line.job.text, small.format.font_id.size
            ));
        }
    }
}

fn pressable(what: &str, parts: &[Rect], out: &mut Vec<String>) {
    for r in parts {
        if r.height() < layout::LEAST_PRESS - 0.01 {
            out.push(format!("{what}: something to press is {} high", r.height()));
        }
    }
}

fn nothing(wrong: &[String]) {
    // One of each kind, so a run says everything that is wrong at once.
    let mut kinds = std::collections::BTreeMap::new();
    for line in wrong {
        let kind: String = line
            .split('[')
            .map(|p| p.rsplit_once(']').map_or(p, |x| x.1))
            .collect();
        let kind: String = kind
            .split_whitespace()
            .filter(|w| !w.contains(|c: char| c.is_ascii_digit()))
            .collect::<Vec<_>>()
            .join(" ");
        let (n, first) = kinds.entry(kind).or_insert((0, line.as_str()));
        (*n, *first) = (*n + 1, *first);
    }
    let kinds: Vec<String> = kinds
        .values()
        .map(|(n, line)| format!("{n} like: {line}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        kinds.join("\n")
    );
}

/// Whose words, names and buttons are the longest there can be.
const OWNER: &str = "Bartholomew-Maximilian";
const NAME: &str = "Wwwwwwwwwwwwww";

fn views() -> Vec<(&'static str, home::View)> {
    let view = |state: Option<SignState>, gate, walrus| home::View {
        state,
        gate,
        server: Some(Some(12)),
        offline: false,
        in_browser: false,
        problem: None,
        owner: OWNER.into(),
        start_after: true,
        walrus,
        movies: true,
        moves: false,
    };
    let working = |left: Option<u64>| {
        Some(SignState::Working {
            share: Some(0.4),
            left: left.map(std::time::Duration::from_secs),
            words: "Downloading Prism Launcher".into(),
        })
    };
    let offer = |carries_on| home::Walrus::Offer {
        said: words::downloading(Some(std::time::Duration::from_secs(25 * 60))),
        carries_on,
    };
    let why = "Prism's installer wants administrator rights. Get it from prismlauncher.org. Nothing is broken.";
    let mut browser = view(Some(SignState::Install), Gate::SignIn, home::Walrus::Greets);
    browser.in_browser = true;
    vec![
        (
            "first",
            view(Some(SignState::Install), Gate::SignIn, home::Walrus::Greets),
        ),
        ("browser", browser),
        (
            "waiting",
            view(Some(SignState::Install), Gate::Owner, home::Walrus::Greets),
        ),
        (
            "failed",
            view(
                Some(SignState::Failed(why.into())),
                Gate::Open,
                home::Walrus::Quiet,
            ),
        ),
        (
            "ready",
            view(Some(SignState::Ready), Gate::Open, home::Walrus::Quiet),
        ),
        (
            "away",
            view(
                Some(SignState::Update),
                Gate::Open,
                home::Walrus::Away(NAME.into()),
            ),
        ),
        (
            "working",
            view(working(Some(1800)), Gate::Open, home::Walrus::Quiet),
        ),
        ("offer", view(working(Some(1500)), Gate::Open, offer(true))),
        (
            "offer, no time",
            view(working(None), Gate::Open, offer(true)),
        ),
        (
            "asked",
            view(
                Some(SignState::Ready),
                Gate::Open,
                home::Walrus::Offer {
                    said: words::PRESSED.into(),
                    carries_on: false,
                },
            ),
        ),
    ]
}

/// Widths 960 to 3440 and heights 660 to 1440, the title bar included.
fn windows() -> Vec<Rect> {
    let steps = |from: u32, to: u32| (from..to).step_by(60).chain([to]).collect::<Vec<_>>();
    let mut sizes: Vec<(u32, u32)> = steps(960, 3440)
        .into_iter()
        .flat_map(|w| steps(660, 1440).into_iter().map(move |h| (w, h)))
        .collect();
    sizes.extend([
        (1100, 1300),
        (1280, 720),
        (1720, 1300),
        (1920, 1080),
        (2560, 1080),
        (3440, 1440),
    ]);
    let title = layout::TITLE;
    sizes
        .into_iter()
        .map(|(w, h)| Rect::from_min_max(pos2(0.0, title), pos2(w as f32, h as f32)))
        .collect()
}

fn fonts() -> egui::Context {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    ctx
}

#[test]
fn the_first_screen_fits_every_window() {
    let ctx = fonts();
    let measure = |job| ctx.fonts_mut(|f| f.layout_job(job)).size();
    let mut wrong = Vec::new();
    for (name, view) in views() {
        for window in windows() {
            let page = layout::home(window, &view, &measure);
            let what = format!("{name} {}x{}", window.width(), window.bottom());
            let mut parts: Parts = vec![
                ("settings", page.settings.rect),
                ("help", page.help.rect),
                ("sign", page.board.rect),
            ];
            let mut lines = vec![
                &page.settings.label,
                &page.help.label,
                &page.friend.link.label,
            ];
            let mut presses = vec![page.settings.rect, page.help.rect, page.friend.link.hit];
            if let Some((at, size)) = page.logo {
                let logo = measure(egui::text::LayoutJob::simple_singleline(
                    "Banada".into(),
                    kit::script(size),
                    egui::Color32::WHITE,
                ));
                parts.push(("logo", Rect::from_center_size(at, logo)));
            }
            if let Some(button) = &page.button {
                parts.push(("button", button.rect));
                lines.push(&button.label);
                presses.push(button.rect);
                if !button.rect.expand(1.0).contains_rect(button.label.rect) {
                    wrong.push(format!("{what}: the button's words stick out"));
                }
            }
            if let Some(under) = &page.under {
                parts.push(("line", under.rect));
                lines.push(under);
            }
            if let Some(cancel) = &page.cancel {
                parts.push(("cancel", cancel.hit));
                lines.push(&cancel.label);
                presses.push(cancel.hit);
            }
            if let Some(working) = &page.working {
                parts.push(("working", working.rect));
                lines.extend([&working.big, &working.small, &working.label]);
                presses.push(working.hit);
            }
            for picture in &page.pictures {
                parts.push(("picture", picture.area));
                lines.push(&picture.name);
                presses.push(picture.area);
                parts.push(("picture's name", picture.name.rect));
            }
            let friend = &page.friend;
            if let Some(words) = friend.words() {
                parts.push(("walrus's words", words));
            }
            if let Some(ice) = friend.ice {
                parts.push(("ice", ice.rect));
            }
            parts.push(("walrus", friend.walrus.rect));
            parts.push(("his link", friend.link.hit));
            lines.extend(
                [&friend.who, &friend.said, &friend.small]
                    .into_iter()
                    .flatten(),
            );
            if let Some(crack) = &friend.crack {
                lines.push(&crack.label);
                presses.push(crack.rect);
                if crack.rect.intersects(friend.link.hit) {
                    wrong.push(format!("{what}: Crack over Not now"));
                }
            }
            // A picture's name is inside it; the ice leans on him; "Not now"
            // is one of his words.
            let apart = |a: &str, b: &str| {
                let pair = |x: &str, y: &str| (a, b) == (x, y) || (a, b) == (y, x);
                !(pair("picture", "picture's name")
                    || pair("ice", "walrus")
                    || pair("walrus's words", "his link") && friend.crack.is_some())
            };
            check(&what, window, &parts, apart, &mut wrong);
            readable(&what, &lines, &mut wrong);
            pressable(&what, &presses, &mut wrong);
        }
    }
    nothing(&wrong);
}

#[test]
fn the_reveal_fits_every_window() {
    let ctx = fonts();
    let measure = |job| ctx.fonts_mut(|f| f.layout_job(job)).size();
    let mut wrong = Vec::new();
    for window in windows() {
        for name in [NAME, "Bo"] {
            let page = layout::reveal(
                window,
                signpost::width(vec2(window.width(), window.bottom())),
                name,
                &words::welcome_back(name),
                &measure,
            );
            let what = format!("reveal {name} {}x{}", window.width(), window.bottom());
            let s = page.stage;
            let parts: Parts = vec![
                ("signpost", page.panel),
                ("card", page.card),
                ("name", page.name),
                ("buddy", page.buddy),
                ("walrus's words", page.who.rect.union(page.said.rect)),
                ("walrus", page.walrus.rect),
                ("come in", page.come_in.rect),
            ];
            // The name's letters have air above and below; he stands over his
            // own words' corner.
            let apart = |a: &str, b: &str| {
                !matches!((a, b), ("walrus's words", "walrus") | ("name", "buddy"))
            };
            check(&what, window, &parts, apart, &mut wrong);
            if page.name.bottom() - page.name.height() * 0.15
                > page.buddy.top() + page.buddy.height() * 0.1
            {
                wrong.push(format!("{what}: the name is on the buddy"));
            }
            readable(
                &what,
                &[&page.who, &page.said, &page.come_in.label],
                &mut wrong,
            );
            pressable(&what, &[page.come_in.rect], &mut wrong);
            assert!(s.size(19.0) >= layout::LEAST_TEXT);
        }
    }
    nothing(&wrong);
}

/// Every page there is. The `match` stops the build when one is added, and
/// the test below then asks where the simple Banada has it.
macro_rules! every_page {
    ($($page:ident $(($n:literal))?),*) => {{
        let _all = |p: Page| match p {
            $(Page::$page { .. } => {})*
        };
        [$(Page::$page $(($n))?),*]
    }};
}

#[test]
fn every_page_not_about_buddies_can_be_reached() {
    use Page::*;
    let pages = every_page!(
        Home,
        Feature(0),
        Activity,
        CheckPc,
        Space,
        Hours,
        Settings,
        Buddy,
        SnowRun,
        PolarPulse,
        Igloo21,
        Holdem,
        Bricks,
        Levels,
        GameNight,
        Fair,
        Pantry,
        SnowMarket
    );
    let ids = [
        "mods",
        "minecraft",
        "downloads",
        "send",
        "winutil",
        "requests",
    ];
    let mut reached: Vec<Page> = places(&ids).concat();
    // The first screen, and the switch behind "Settings".
    reached.extend([Home, Settings, Activity]);
    for page in pages {
        let buddys = matches!(
            page,
            Buddy
                | SnowRun
                | PolarPulse
                | Igloo21
                | Holdem
                | Bricks
                | Levels
                | GameNight
                | Fair
                | Pantry
                | SnowMarket
        );
        let there = match page {
            Feature(_) => (0..ids.len()).all(|i| reached.contains(&Feature(i))),
            _ => reached.contains(&page),
        };
        assert!(
            buddys != there,
            "{page:?}: about buddies {buddys}, in the simple Banada {there}"
        );
    }
}
