//! Settings: `server.properties`. On the card, what friends see in Minecraft's
//! own list; beside it the settings in plain words. The same form as Banada
//! Panel's, so nothing is lost and saving works the same way.

use banada_ui::panes::{self, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, K};
use banada_ui::sticker::Sticker;
use eframe::egui::{self, Color32};
use mccp_core::motd::{self, Piece, Style};

use super::{button, pops::Pop, Cx};
use crate::{
    settings::{Field, Kind, MOTD, MOTD_DEFAULT, SECTIONS},
    Do,
};

#[derive(Default)]
pub(super) struct Look {
    /// The piece of the name the style buttons change: (line, piece).
    piece: (usize, usize),
}

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    crate::settings::refresh(cx.page);
    let k = p.k;
    let has_file = cx.page.info().is_some_and(|i| i.properties.is_some());
    if !has_file {
        panes::warn(ui, k, panes::AM, "There\u{2019}s no server.properties yet: the server writes one the first time it starts. Saving here makes one now.", |_| ());
        panes::gap(ui, k, 14.0);
    }
    let tracks = Tracks::new(&[Fr(1.1), Fr(1.0), Fr(1.0)]).wide(&[Fr(1.0), Fr(1.0), Fr(1.0)]).small(&[Fr(1.0), Fr(1.0)]).tight(&[Fr(1.0)]);
    let first = if p.small { Cell::full() } else { Cell::scroll().glow() };
    let cells = [first, Cell::scroll(), Cell::scroll()];
    panes::grid(ui, p, "server-settings", &tracks, &cells, |ui, i| match i {
        0 => card(ui, p, cx),
        1 => {
            group(ui, k, cx, 0, "The game");
            group(ui, k, cx, 2, "Who can join");
        }
        _ => {
            group(ui, k, cx, 1, "The world");
            group(ui, k, cx, 3, "How heavy it is");
            rest(ui, k, cx);
        }
    });
}

fn card(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let form = &mut cx.page.settings;
    let mut code = form.values.get(MOTD).cloned().unwrap_or_else(|| MOTD_DEFAULT.to_owned());
    form.motd.sync(&code);
    let dirty = form.dirty();
    let alive = cx.page.alive();
    Card::new("In the list", panes::CY).title_size(50.0).art_high(0.0).show(ui, p, |ui| {
        panes::note(ui, k, "This is what friends see in Minecraft.");
        preview(ui, k, cx);
        let mut edited = false;
        lines(ui, k, cx, &mut edited);
        style(ui, k, cx, &mut edited);
        if edited {
            cx.page.settings.motd.write(&mut code);
            cx.page.settings.values.insert(MOTD.to_owned(), code.clone());
        }
        // The raw code, with the line break shown as \n so it fits one field.
        let mut raw = code.replace('\n', "\\n");
        if panes::field(ui, k, "As code", &mut raw, "").changed() {
            cx.page.settings.values.insert(MOTD.to_owned(), raw.replace("\\n", "\n"));
        }
        panes::gap(ui, k, 14.0);
        if panes::cta(ui, k, Cta::Full, "Save settings", dirty).clicked() {
            cx.todo = Some(Do::SaveSettings(cx.page.settings.changes()));
        }
        let note = if alive {
            "The server is running: changes apply the next time it starts."
        } else {
            "Changes apply the next time it starts. The old file is kept as server.properties.banada-old."
        };
        panes::fade(ui, k, note);
        panes::bt(ui, k, |ui| {
            if button(ui, k, dirty, Btn::Quiet, "Undo changes") {
                cx.page.settings.undo();
            }
        });
    });
}

fn mc_color(code: Option<char>) -> Color32 {
    crate::motd::mc_color(code)
}

/// The two lines as Minecraft's list shows them.
fn preview(ui: &mut egui::Ui, k: K, cx: &Cx) {
    let lines: Vec<Vec<(&str, Color32)>> = cx
        .page
        .settings
        .motd
        .motd
        .lines
        .iter()
        .take(2)
        .map(|line| line.iter().map(|p| (p.text.as_str(), mc_color(p.style.color))).collect())
        .collect();
    let lines: Vec<&[(&str, Color32)]> = lines.iter().map(Vec::as_slice).collect();
    let most = cx.page.settings.values.get("max-players").map_or("20", String::as_str);
    let online = if cx.page.alive() { cx.page.players.online.names.len() } else { 0 };
    panes::motd(ui, k, Sticker::SnowFort, &lines, &format!("{online}/{most}"));
}

/// A box for each piece of each line.
fn lines(ui: &mut egui::Ui, k: K, cx: &mut Cx, edited: &mut bool) {
    let picked = &mut cx.page.page.settings.piece;
    for (n, line) in cx.page.settings.motd.motd.lines.iter_mut().enumerate().take(2) {
        let label = if n == 0 { "First line" } else { "Second line" };
        let count = line.len();
        for (i, piece) in line.iter_mut().enumerate() {
            let label = if count == 1 { label.to_owned() } else { format!("{label}, piece {}", i + 1) };
            let hint = if n == 0 { "Like Banada MC" } else { "Like Whitelist only" };
            let r = ui.push_id((n, i), |ui| panes::field(ui, k, &label, &mut piece.text, hint)).inner;
            if r.has_focus() {
                *picked = (n, i);
            }
            *edited |= r.changed();
        }
    }
}

/// Colour and lettering of the picked piece.
fn style(ui: &mut egui::Ui, k: K, cx: &mut Cx, edited: &mut bool) {
    let lines = &mut cx.page.settings.motd.motd.lines;
    let picked = &mut cx.page.page.settings.piece;
    if lines.get(picked.0).and_then(|l| l.get(picked.1)).is_none() {
        *picked = (0, 0);
    }
    let (n, i) = *picked;
    let Some(line) = lines.get_mut(n) else { return };
    let count = line.len();
    let Some(piece) = line.get_mut(i) else { return };
    let which = if n == 0 { "first" } else { "second" };
    panes::fade(ui, k, &format!("Style for the {which} line, piece {}", i + 1));
    let mut colors: Vec<(Color32, &str)> = vec![(mc_color(None), "Default (gray)")];
    colors.extend(motd::COLORS.iter().map(|(c, name, _)| (mc_color(Some(*c)), *name)));
    let chosen = match piece.style.color {
        None => Some(0),
        Some(code) => motd::COLORS.iter().position(|c| c.0 == code).map(|i| i + 1),
    };
    if let Some(at) = panes::swatches(ui, k, &colors, chosen) {
        piece.style.color = at.checked_sub(1).map(|i| motd::COLORS[i].0);
        *edited = true;
    }
    panes::bt(ui, k, |ui| {
        let s = &mut piece.style;
        for (word, on) in [
            ("Bold", &mut s.bold),
            ("Italic", &mut s.italic),
            ("Underline", &mut s.underline),
            ("Strike", &mut s.strike),
            ("Scramble", &mut s.scrambled),
        ] {
            if panes::toggle(ui, k, *on, word) {
                *on = !*on;
                *edited = true;
            }
        }
    });
    let mut add = false;
    let mut remove = false;
    panes::bt(ui, k, |ui| {
        add = panes::lk(ui, k, "Add a piece").clicked();
        remove = count > 1 && panes::lk_in(ui, k, panes::MUT, "Remove this piece").clicked();
    });
    if add {
        // Start from the last piece's colour: the usual next step is a word
        // in bold or another colour on the same line.
        let style = line.last().map(|p| Style { color: p.style.color, ..Style::default() }).unwrap_or_default();
        line.push(Piece { text: String::new(), style });
        *picked = (n, line.len() - 1);
        *edited = true;
    } else if remove {
        line.remove(i);
        *picked = (n, 0);
        *edited = true;
    }
}

/// One group of the shared form, under the drawing's name for it.
fn group(ui: &mut egui::Ui, k: K, cx: &mut Cx, at: usize, title: &str) {
    let Some((_, fields)) = SECTIONS.get(at) else { return };
    panes::sec(ui, k, title, "", |ui| {
        for f in fields.iter() {
            ui.push_id(f.key, |ui| field(ui, k, cx, f));
        }
    });
}

/// The words the page says for a setting, where they differ from the panel's.
fn words(f: &Field) -> (&'static str, &'static str) {
    match f.key {
        "max-players" => ("Most players at once", ""),
        "gamemode" => ("Game mode for new players", ""),
        "force-gamemode" => ("Put everyone in that game mode", "Each time they join"),
        "pvp" => ("Players can hurt each other", ""),
        "hardcore" => ("Hardcore", "One life: players who die can only watch"),
        "white-list" => ("Whitelist", "Only players on it can join"),
        "enforce-whitelist" => ("Kick people taken off it", "Right away, even while they play"),
        "online-mode" => ("Check accounts with Mojang", "Leave it on unless you know why not"),
        "allow-nether" => ("The Nether", ""),
        "generate-structures" => ("Villages and temples", "In new land only"),
        "spawn-protection" => ("Only operators can build this close to spawn", ""),
        "view-distance" => ("How far players see", ""),
        "simulation-distance" => ("How far things move and grow", ""),
        "allow-flight" => ("Flying is allowed", "Jetpacks need it"),
        "enable-command-block" => ("Command blocks", ""),
        _ => (f.label, f.help),
    }
}

/// The sliders' usual ends and unit.
fn ends(key: &str) -> (f64, f64, &'static str) {
    match key {
        "max-players" => (2.0, 60.0, ""),
        "spawn-protection" => (0.0, 64.0, " blocks"),
        _ => (3.0, 32.0, " chunks"),
    }
}

fn field(ui: &mut egui::Ui, k: K, cx: &mut Cx, f: &Field) {
    let form = &mut cx.page.settings;
    let current = form.values.get(f.key).cloned().unwrap_or_else(|| f.default.to_owned());
    let (label, help) = words(f);
    let mut new = None;
    match f.kind {
        // The world and the port are changed in a box of their own.
        Kind::Text => {}
        Kind::Number if f.key == "server-port" => {}
        Kind::Number => {
            let (low, high, unit) = ends(f.key);
            let mut value: f64 = current.trim().parse().unwrap_or_else(|_| f.default.parse().unwrap_or(low));
            // A value beyond the usual ends stays as it is until it is moved.
            let range = low.min(value)..=high.max(value);
            // Typed, it takes what the old box took: any whole number.
            if panes::slide_typed(ui, k, label, &mut value, range, 0.0..=f64::from(u32::MAX), 1.0, unit).changed() {
                new = Some(format!("{value:.0}"));
            }
        }
        Kind::Switch => {
            let mut on = current.trim().eq_ignore_ascii_case("true");
            if panes::sw(ui, k, &mut on, label, help).changed() {
                new = Some(on.to_string());
            }
        }
        Kind::Choice(options) => {
            let mut names: Vec<String> = options.iter().map(|o| capitalise(o)).collect();
            let chosen = options.iter().position(|o| *o == current).unwrap_or_else(|| {
                // What the file says, even when it isn't a choice.
                names.push(current.clone());
                options.len()
            });
            if let Some(i) = panes::pick(ui, k, label, &names, chosen) {
                new = options.get(i).map(|o| (*o).to_owned());
            }
        }
    }
    if let Some(new) = new {
        cx.page.settings.values.insert(f.key.to_owned(), new);
    }
    if f.key == "level-name" {
        world_row(ui, k, cx);
    }
}

fn world_row(ui: &mut egui::Ui, k: K, cx: &mut Cx) {
    let form = &cx.page.settings;
    let name = form.values.get("level-name").cloned().unwrap_or_else(|| "world".to_owned());
    let seed = form.values.get("level-seed").cloned().unwrap_or_default();
    let line = if seed.trim().is_empty() { "World folder".to_owned() } else { format!("Seed {seed}") };
    Row::new(&name).sub(&line).show_with(ui, k, |ui| {
        if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Change\u{2026}", "Change the world").clicked() {
            cx.page.page.pop = Some(Pop::World);
        }
    });
}

/// The port, and every setting this page has no words for.
fn rest(ui: &mut egui::Ui, k: K, cx: &mut Cx) {
    panes::sec(ui, k, "The rest", "", |ui| {
        let port = cx.page.settings.values.get("server-port").cloned().unwrap_or_else(|| "25565".to_owned());
        Row::new(&format!("Port {port}")).sub("Friends connect here; the router or tunnel must forward it").show_with(ui, k, |ui| {
            if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, "Change\u{2026}", "Change the port").clicked() {
                cx.page.page.pop = Some(Pop::Port);
            }
        });
        let others = cx.page.settings.order.iter().filter(|key| !crate::settings::known(key)).count();
        if others > 0 {
            panes::bt(ui, k, |ui| {
                let label = banada_ui::plural(others, "more setting");
                if panes::btn(ui, k, Btn::Quiet, &label).clicked() {
                    cx.page.page.pop = Some(Pop::MoreSettings);
                }
            });
        }
    });
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
