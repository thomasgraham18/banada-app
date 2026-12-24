//! The short lines under Home's greeting: what waits on the player first. A
//! small window shows a few; the rest are listed further down.

use banada_core::jam::JamLink;
use banada_ui::{self as kit};
use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, FontId, Rect, Sense};

use super::{Do, Section};
use crate::{
    features::ContentUpdate,
    shell::{Nav, Page},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Dot {
    Mint,
    Amber,
    Violet,
    Coral,
}

pub(super) struct Line {
    pub dot: Dot,
    pub words: String,
    /// What can be done about it, the main thing first.
    pub actions: Vec<(&'static str, Do)>,
}

/// What there is to tell.
#[derive(Default)]
pub(super) struct Facts<'a> {
    /// Friends here, and friends in all.
    pub here: usize,
    pub friends: usize,
    /// The player is back after a long while and hasn't said "Okay".
    pub welcome: Option<&'a str>,
    /// Wrapped's parcel waits.
    pub parcel: bool,
    /// New versions of what the player has, each with its feature's place.
    pub updates: Vec<(usize, ContentUpdate)>,
    /// What features are doing or have waiting, each with its place.
    pub work: Vec<(usize, String)>,
    /// What the daily look found, and whether Disk space is where to go.
    pub pc: Option<(String, bool)>,
    /// Friends' Jams: who, and the way in.
    pub jams: Vec<(String, JamLink)>,
    pub hosting: bool,
    /// What Brick by Brick's crew brought, in words.
    pub haul: Option<String>,
    pub new_games: Option<&'a str>,
    /// Thaw & Order's line.
    pub ruling: Option<&'a str>,
    /// The owner's message, and the owner's name.
    pub message: Option<(&'a str, Option<&'a str>)>,
    /// The buddy to keep by signing in.
    pub sign_in: Option<&'a str>,
    /// Whose firework is going off.
    pub firework: Option<String>,
}

/// The most letters of the owner's message in its line.
const MESSAGE: usize = 60;

fn line(dot: Dot, words: impl Into<String>, actions: Vec<(&'static str, Do)>) -> Line {
    Line {
        dot,
        words: words.into(),
        actions,
    }
}

/// Every line there is to show, the most pressing first; the count of who is
/// inside comes last here.
pub(super) fn lines(facts: Facts) -> Vec<Line> {
    let mut out = Vec::new();
    if facts.parcel {
        out.push(line(
            Dot::Coral,
            "Something came for you",
            vec![("Unwrap", Do::Nav(Nav::Unwrap))],
        ));
    }
    match &facts.updates[..] {
        [] => {}
        [(i, update)] => out.push(match &update.busy {
            Some(busy) => line(
                Dot::Coral,
                format!("{}: {busy}", update.name),
                vec![("See it", Do::Nav(Nav::Go(Page::Feature(*i))))],
            ),
            None => {
                let (words, label) = match update.problem {
                    Some(_) => (format!("{} couldn't be updated", update.name), "Try again"),
                    None => (
                        format!("{} {} is ready", update.name, update.available_version),
                        "Get it",
                    ),
                };
                let see = ("What's new", Do::Below(Section::Updates));
                line(
                    Dot::Coral,
                    words,
                    vec![
                        (
                            label,
                            Do::Nav(Nav::StartUpdate(*i, update.entry_id.clone())),
                        ),
                        see,
                    ],
                )
            }
        }),
        many => out.push(line(
            Dot::Coral,
            format!("{} updates are waiting", many.len()),
            vec![("See them", Do::Below(Section::Updates))],
        )),
    }
    for (i, words) in facts.work {
        out.push(line(
            Dot::Amber,
            words,
            vec![("Open", Do::Nav(Nav::Go(Page::Feature(i))))],
        ));
    }
    if let Some((words, space)) = facts.pc {
        let (label, page) = if space {
            ("See what takes up space", Page::Space)
        } else {
            ("See it", Page::CheckPc)
        };
        out.push(line(
            Dot::Amber,
            words,
            vec![
                (label, Do::Nav(Nav::Go(page))),
                ("Okay", Do::Nav(Nav::PcSeen)),
            ],
        ));
    }
    for (who, link) in facts.jams {
        out.push(line(
            Dot::Violet,
            format!("{who} is hosting a Spotify Jam"),
            vec![("Join", Do::Nav(Nav::JoinJam(link)))],
        ));
    }
    // One thing at a time: the welcome back comes before the rest of the news.
    if let Some(buddy) = facts.welcome {
        out.push(line(
            Dot::Amber,
            format!("Welcome back. {buddy} is glad to see you"),
            vec![("See what happened", Do::Below(Section::Welcome))],
        ));
    } else {
        if let Some(made) = facts.haul {
            let words = format!("Your crew cut {made} shells while you were out");
            out.push(line(
                Dot::Amber,
                words,
                vec![
                    ("Collect", Do::Nav(Nav::CollectHaul)),
                    ("See the village", Do::Nav(Nav::Go(Page::Bricks))),
                ],
            ));
        }
        if let Some(words) = facts.new_games {
            out.push(line(
                Dot::Amber,
                format!("New at the table: {words}"),
                vec![("Open the game room", Do::Nav(Nav::Go(Page::GameNight)))],
            ));
        }
        if let Some(words) = facts.ruling {
            out.push(line(
                Dot::Amber,
                format!("Thaw & Order: {words}"),
                vec![("Every ruling", Do::Nav(Nav::Rulings))],
            ));
        }
    }
    if facts.hosting {
        out.push(line(
            Dot::Violet,
            "Friends can join your Spotify Jam",
            vec![("Stop sharing", Do::Nav(Nav::StopJam))],
        ));
    }
    if let Some((message, owner)) = facts.message {
        let first = message.lines().next().unwrap_or_default();
        let short = match first.char_indices().nth(MESSAGE) {
            Some((cut, _)) => format!("{}…", first[..cut].trim_end()),
            None => first.to_owned(),
        };
        out.push(line(
            Dot::Violet,
            format!("{}: {short}", owner.unwrap_or("The server")),
            vec![("Read", Do::Below(Section::Message))],
        ));
    }
    if let Some(name) = facts.firework {
        out.push(line(
            Dot::Amber,
            format!("A firework from {name}"),
            Vec::new(),
        ));
    }
    if let Some(buddy) = facts.sign_in {
        out.push(line(
            Dot::Violet,
            format!("Keep {buddy} yours"),
            vec![("Sign in", Do::Below(Section::SignIn))],
        ));
    }
    let inside = match (facts.here, facts.friends) {
        (_, 0) => "Nobody else has moved in yet".to_owned(),
        (0, _) => "Nobody else inside right now".to_owned(),
        (here, all) => format!("{here} of {} inside", kit::plural(all, "friend")),
    };
    out.push(line(Dot::Mint, inside, Vec::new()));
    out
}

/// The first `most` of `lines` for the top, in the order they are shown (who is
/// inside leads), and the rest.
pub(super) fn split(mut lines: Vec<Line>, most: usize) -> (Vec<Line>, Vec<Line>) {
    let rest = lines.split_off(most.min(lines.len()));
    if let Some(at) = lines.iter().position(|l| l.dot == Dot::Mint) {
        lines[..=at].rotate_right(1);
    }
    (lines, rest)
}

/// Words that stay readable over the picture, `link` if they can be clicked.
fn words(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    wide: f32,
    link: bool,
) -> egui::Response {
    let galley = ui.painter().layout(text.to_owned(), font, color, wide);
    let sense = if link { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
    let shade = ui.painter().layout(
        text.to_owned(),
        galley.job.sections[0].format.font_id.clone(),
        kit::look().ground,
        wide,
    );
    for off in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(0.0, 2.0)] {
        ui.painter()
            .galley(rect.min + off, shade.clone(), kit::look().ground);
    }
    ui.painter().galley(rect.min, galley, color);
    let role = if link {
        egui::Role::Link
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, text));
    if !link {
        return response;
    }
    if response.hovered() || response.has_focus() {
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, color));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// How many of `lines`, from the first, are shown in `height` without running
/// onto what is under them. The one that leads and one more are always kept.
pub(super) fn fitting(ui: &egui::Ui, wide: f32, size: f32, lines: &[Line], height: f32) -> usize {
    let tall = |words: &str, font: FontId| {
        ui.painter()
            .layout(words.to_owned(), font, Color32::WHITE, wide - size * 1.1)
            .size()
            .y
    };
    let least = 1 + usize::from(lines.first().is_some_and(|l| l.dot == Dot::Mint));
    let mut used = 0.0;
    let fits = lines.iter().take_while(|line| {
        let action = line
            .actions
            .first()
            .map_or(0.0, |(label, _)| 1.0 + tall(label, kit::text_strong(size)));
        used += (tall(&line.words, kit::text(size)) + action).max(size * 1.3);
        let over = used > height;
        used += size * 0.4;
        !over
    });
    fits.count().max(least).min(lines.len())
}

/// The lines from `top` down, within `wide`. Returns what was asked for.
pub(super) fn show(
    ui: &mut egui::Ui,
    top: egui::Pos2,
    wide: f32,
    size: f32,
    lines: Vec<Line>,
) -> Option<Do> {
    let area = Rect::from_min_size(top, vec2(wide, 0.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("home-news").max_rect(area));
    ui.spacing_mut().item_spacing = vec2(size * 0.45, size * 0.4);
    let mut asked = None;
    for line in lines {
        ui.horizontal_top(|ui| {
            let color = match line.dot {
                Dot::Mint => kit::pal::mint(),
                Dot::Amber => kit::pal::amber(),
                Dot::Violet => kit::pal::violet(),
                Dot::Coral => kit::pal::coral_glow(),
            };
            let (dot, _) = ui.allocate_exact_size(vec2(size * 0.6, size * 1.3), Sense::hover());
            ui.painter()
                .circle_filled(pos2(dot.center().x, dot.center().y), size * 0.27, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let room = wide - size * 1.1;
                let mut actions = line.actions.into_iter();
                let main = actions.next();
                let said = words(
                    ui,
                    &line.words,
                    kit::text(size),
                    kit::pal::text(),
                    room,
                    main.is_some(),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = size;
                    if let Some((label, go)) = main {
                        let pressed =
                            words(ui, label, kit::text_strong(size), kit::accent(), room, true)
                                .clicked();
                        if pressed || said.clicked() {
                            asked = Some(go);
                        }
                    }
                    for (label, go) in actions {
                        if words(ui, label, kit::text_strong(size), kit::accent(), room, true)
                            .clicked()
                        {
                            asked = Some(go);
                        }
                    }
                });
            });
        });
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everything() -> Facts<'static> {
        Facts {
            here: 4,
            friends: 5,
            parcel: true,
            hosting: true,
            haul: Some("2.1 million".into()),
            new_games: Some("Hold'em"),
            ruling: Some("Jo owes Sam."),
            message: Some(("Server restarts Friday", Some("Thomas"))),
            firework: Some("Comet".into()),
            sign_in: Some("Pixel"),
            ..Facts::default()
        }
    }

    fn words_of(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|l| l.words.as_str()).collect()
    }

    #[test]
    fn what_waits_on_the_player_comes_first() {
        let (shown, rest) = split(lines(everything()), 3);
        assert_eq!(
            words_of(&shown),
            [
                "Something came for you",
                "Your crew cut 2.1 million shells while you were out",
                "New at the table: Hold'em"
            ]
        );
        // Nothing is lost.
        assert_eq!(shown.len() + rest.len(), lines(everything()).len());
        assert!(words_of(&rest).contains(&"4 of 5 friends inside"));
    }

    fn update(name: &str) -> ContentUpdate {
        ContentUpdate {
            feature_id: "downloads",
            entry_id: name.to_lowercase(),
            name: name.into(),
            installed_version: "1.1".into(),
            available_version: "1.2".into(),
            download_bytes: None,
            summary: String::new(),
            notes: None,
            action: "Update".into(),
            problem: None,
            busy: None,
        }
    }

    #[test]
    fn updates_and_work_are_among_the_first_lines() {
        let one = Facts {
            updates: vec![(2, update("Winter pack"))],
            work: vec![(3, "Downloading 1 pack".into())],
            ..everything()
        };
        let (shown, _) = split(lines(one), 3);
        assert_eq!(
            words_of(&shown),
            [
                "Something came for you",
                "Winter pack 1.2 is ready",
                "Downloading 1 pack"
            ]
        );
        assert!(
            matches!(&shown[1].actions[0].1, Do::Nav(Nav::StartUpdate(2, id)) if id == "winter pack")
        );
        assert!(matches!(
            shown[2].actions[0].1,
            Do::Nav(Nav::Go(Page::Feature(3)))
        ));

        let two = lines(Facts {
            updates: vec![(2, update("Winter pack")), (4, update("Maps"))],
            ..Facts::default()
        });
        assert_eq!(two[0].words, "2 updates are waiting");
        assert!(matches!(two[0].actions[0].1, Do::Below(Section::Updates)));
    }

    #[test]
    fn who_is_inside_leads_when_there_is_room() {
        let facts = Facts {
            here: 1,
            friends: 1,
            haul: Some("40".into()),
            ..Facts::default()
        };
        let (shown, rest) = split(lines(facts), 3);
        assert_eq!(
            words_of(&shown),
            [
                "1 of 1 friend inside",
                "Your crew cut 40 shells while you were out"
            ]
        );
        assert!(rest.is_empty());
        assert_eq!(
            words_of(&lines(Facts::default())),
            ["Nobody else has moved in yet"]
        );
    }

    #[test]
    fn the_welcome_back_holds_the_other_news() {
        let shown = lines(Facts {
            welcome: Some("Pixel"),
            ..everything()
        });
        let all = words_of(&shown);
        assert!(all.iter().any(|w| w.starts_with("Welcome back")));
        assert!(
            !all.iter().any(|w| w.starts_with("Your crew")
                || w.starts_with("New at")
                || w.starts_with("Thaw")),
            "{all:?}"
        );
    }
}
