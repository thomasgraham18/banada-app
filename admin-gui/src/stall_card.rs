//! "Snow Market things" on the Buddies page: the owner's own things on the
//! friends' stall (`banada_admin::stall`). Draw a picture from words
//! (`pictures_view`) or pick a PNG, give it a name, a line, a price and maybe
//! a movement, see the card a friend gets, and publish. A thing is never
//! deleted, only taken off.

use std::path::Path;

use banada_admin::{access::Access, stall, usage};
use banada_core::{
    manifest::Sha256,
    pc::days_since_1970,
    shells::Shells,
    stall::{Motion, Pack, Picture, Place, Thing, MAX_ABOUT, MAX_NAME, NORMAL_PACE},
};
use banada_ui::{
    self as kit,
    motion::{self, Moving},
    neon,
};
use eframe::egui::{self, vec2, RichText, Sense, TextureHandle, TextureOptions};

use crate::{app::App, config, layout, pictures_view::PicturesUi, theme::*};

/// What the view keeps between frames.
#[derive(Default)]
pub struct StallUi {
    form: Form,
    /// The thing being edited; `None`: adding a new one.
    editing: Option<String>,
    /// "Publish" was pressed: the question is open.
    asking: bool,
    /// "Yes, publish" was pressed up top.
    publish: bool,
    /// When the list was published before the last press, so the form can be
    /// cleared once it has gone through.
    sent: Option<u64>,
    /// "From a file" is open; "From words" comes first.
    from_file: bool,
    pictures: PicturesUi,
}

#[derive(Default)]
struct Form {
    picked: Option<Picked>,
    /// Why the last file picked can't be used.
    refused: Option<String>,
    name: String,
    about: String,
    sky: bool,
    number: String,
    step: usize,
    from: String,
    /// `None`: still.
    motion: Option<Motion>,
    /// 1 to 3; `None`: the normal one.
    pace: Option<u8>,
}

struct Picked {
    file: String,
    bytes: Vec<u8>,
    picture: Picture,
}

impl Form {
    fn of(thing: &Thing) -> Form {
        let (number, step) = thing.price.as_typed();
        let sky = thing.place() == Some(Place::Sky);
        let (motion, pace) = thing.movement().unzip();
        Form { name: thing.name.clone(), about: thing.about.clone(), sky, number, step, from: thing.from.clone().unwrap_or_default(), motion, pace, ..Form::default() }
    }

    fn pick(&mut self, path: &Path) {
        match stall::read_picture(path) {
            Ok((bytes, picture)) => {
                let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                (self.picked, self.refused) = (Some(Picked { file, bytes, picture }), None);
            }
            Err(e) => (self.picked, self.refused) = (None, Some(e.to_string())),
        }
    }

    /// The words as they would be published, or what is still missing.
    fn words(&self) -> Result<stall::Words, &'static str> {
        if self.name.trim().is_empty() {
            return Err("Give it a name.");
        }
        let price = Shells::typed(&self.number, self.step).filter(|p| !p.is_zero() && *p <= Shells::PURSE).ok_or("Type a price: a number, then pick its name.")?;
        let from = self.from.trim();
        if !from.is_empty() && days_since_1970(from).is_none() {
            return Err("Write the date like 2027-03-01, or leave it empty.");
        }
        Ok(stall::Words { name: self.name.clone(), about: self.about.clone(), price, from: (!from.is_empty()).then(|| from.to_owned()), movement: self.movement() })
    }

    fn movement(&self) -> Option<(Motion, u8)> {
        self.motion.map(|motion| (motion, self.pace.unwrap_or(NORMAL_PACE)))
    }
}

/// The picture as a texture, made once for each file.
fn texture(ctx: &egui::Context, hash: &Sha256, picture: impl FnOnce() -> Option<Picture>) -> Option<TextureHandle> {
    let id = egui::Id::unique(("stall-picture", hash.to_hex()));
    if let Some(made) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(made);
    }
    // Trimmed and no larger, like the friend's app draws it.
    let picture = picture()?.trimmed().shrunk(256);
    let size = [picture.width as usize, picture.height as usize];
    let made = ctx.load_texture(hash.to_hex(), egui::ColorImage::from_rgba_unmultiplied(size, &picture.rgba), TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, made.clone()));
    Some(made)
}

/// The picture fitted into a box of `size`, or an empty box. It moves, as it
/// will for friends, while `live`; `clip` is how far it may reach past the box.
/// Windows' animation switch is not asked here: the movement is what is being
/// picked.
fn show_picture(ui: &mut egui::Ui, made: Option<&TextureHandle>, size: egui::Vec2, moving: Moving, live: bool, clip: f32) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let Some(made) = made else {
        kit::paint::neon_rect(ui.painter(), rect.shrink(4.0), 1.0, kit::pal::muted(), 0.0);
        return;
    };
    let drawn = made.size_vec2();
    // A moving one keeps room to drift to either side.
    let wide = if moving.movement.is_some() { size.x / 1.4 } else { size.x };
    let drawn = drawn * (wide / drawn.x).min(size.y / drawn.y);
    let painter = ui.painter().with_clip_rect(rect.expand(clip).intersect(ui.clip_rect()));
    moving.draw(&painter, made.id(), egui::Rect::from_center_size(rect.center(), drawn), live);
}

/// How `thing` moves.
fn moving(thing: &Thing) -> Moving {
    Moving { movement: thing.movement(), sky: thing.place() == Some(Place::Sky), phase: motion::phase(&thing.id) }
}

enum Act {
    Edit(String),
    New,
    SetOff(String, bool),
    Choose,
    Publish,
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let Some(site) = app.ws.as_ref().map(|ws| ws.site()) else { return };
    let pack = stall::published(&site);
    let locked = Access::read(&usage::dir_for_site(&site)).is_ok_and(|a| a.on);
    let busy = app.busy.is_some();
    let state = &mut app.buddies_ui.stall;
    // The last press went through: a fresh form.
    if state.sent.is_some_and(|before| pack.as_ref().is_some_and(|p| p.issued != before)) {
        if state.editing.is_none() {
            state.pictures.clear();
        }
        (state.form, state.editing, state.sent) = (Form::default(), None, None);
    }
    if let Some(path) = ui.ctx().input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
        if state.editing.is_none() {
            state.from_file = true;
            state.form.pick(&path);
        }
    }
    if !locked {
        ui.label(RichText::new("Access control is off, so nobody gets these. Turn it on to share them with approved friends.").color(kit::pal::amber()));
        ui.add_space(8.0);
    }
    let mut act = None;
    let parts = [neon::column(1.0, 0), neon::column(1.1, 0), neon::column(1.1, 1)];
    neon::columns(ui, &parts, |ui, part| match part {
        0 => draw_list(ui, state, &site, pack.as_ref(), busy, &mut act),
        1 => draw_form(ui, state, &site, pack.as_ref(), &mut act),
        _ => preview(ui, state, &site, pack.as_ref()),
    });
    if std::mem::take(&mut state.publish) {
        act = Some(Act::Publish);
    }
    match act {
        Some(Act::New) => (state.form, state.editing, state.asking, state.sent) = (Form::default(), None, false, None),
        Some(Act::Edit(id)) => {
            if let Some(thing) = pack.as_ref().and_then(|p| p.thing(&id)) {
                (state.form, state.editing, state.asking, state.sent) = (Form::of(thing), Some(id), false, None);
            }
        }
        Some(Act::Choose) => {
            let chosen = rfd::FileDialog::new().set_title("A PNG with a see-through background").add_filter("PNG picture", &["png"]).pick_file();
            if let Some(path) = chosen {
                state.form.pick(&path);
            }
        }
        Some(Act::SetOff(id, off)) => {
            // Not the press the form is waiting for.
            state.sent = None;
            app.job(if off { "taking it off the stall" } else { "putting it back" }, move |ctx| {
                let thing = stall::set_off(&ctx.ws.site(), &id, off, &ctx.content_key()?)?;
                Ok(if off { format!("{} is off the stall. Friends who have it keep it.", thing.name) } else { format!("{} is back on the stall.", thing.name) })
            });
        }
        Some(Act::Publish) => {
            let Ok(words) = state.form.words() else { return };
            state.asking = false;
            state.sent = Some(pack.as_ref().map_or(0, |p| p.issued));
            if let Some(id) = state.editing.clone() {
                app.job("publishing the change", move |ctx| {
                    let thing = stall::edit(&ctx.ws.site(), &id, &words, &ctx.content_key()?)?;
                    Ok(format!("{} is changed. Friends see it within the hour.", thing.name))
                });
            } else if let Some(bytes) = state.form.picked.as_ref().map(|p| p.bytes.clone()) {
                let place = if state.form.sky { Place::Sky } else { Place::Ground };
                app.job("publishing to the stall", move |ctx| {
                    let thing = stall::add(&ctx.ws.site(), &words, place, &bytes, &ctx.content_key()?)?;
                    Ok(format!("{} is on the stall. Friends see it within the hour.", thing.name))
                });
            }
        }
        None => {}
    }
}

fn draw_list(ui: &mut egui::Ui, state: &StallUi, site: &Path, pack: Option<&Pack>, busy: bool, act: &mut Option<Act>) {
    let things: &[Thing] = pack.map_or(&[], |p| &p.things);
    layout::card(ui, "On the stall", |_| (), |ui| {
        if things.is_empty() {
            let none = if pack.is_none() && site.join("stall.json").exists() { "The list on your site can't be read." } else { "Nothing yet." };
            ui.label(RichText::new(none).color(kit::pal::muted()));
        }
        for thing in things.iter().filter(|t| !t.off) {
            thing_row(ui, state, site, thing, busy, act);
        }
        let off: Vec<&Thing> = things.iter().filter(|t| t.off).collect();
        if !off.is_empty() {
            neon::fold(ui, "taken-off", "Taken off", &off.len().to_string(), false, |ui| {
                for thing in off {
                    thing_row(ui, state, site, thing, busy, act);
                }
            });
        }
    });
}

fn thing_row(ui: &mut egui::Ui, state: &StallUi, site: &Path, thing: &Thing, busy: bool, act: &mut Option<Act>) {
    ui.push_id(&thing.id, |ui| {
        // Moves only under the pointer: a whole list would be restless.
        let row = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 56.0));
        let hovered = ui.rect_contains_pointer(row);
        kit::split_row(
            ui,
            |ui| {
                let made = texture(ui.ctx(), &thing.sha256, || stall::picture(site, thing));
                show_picture(ui, made.as_ref(), vec2(52.0, 52.0), moving(thing), hovered, 8.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let name = if state.editing.as_ref() == Some(&thing.id) { ACCENT } else { kit::pal::text() };
                    ui.label(RichText::new(&thing.name).font(bold(14.0)).color(name));
                    let from = thing.from.as_ref().map_or_else(String::new, |d| format!(" · from {d}"));
                    ui.label(RichText::new(format!("{}{from}", thing.price.count())).color(kit::pal::text_body()));
                });
            },
            |ui| {
                // Right to left.
                if kit::small_button(ui, if thing.off { "Put back" } else { "Take off" }, !busy) {
                    *act = Some(Act::SetOff(thing.id.clone(), !thing.off));
                }
                if kit::small_button(ui, "Edit", !busy) {
                    *act = Some(Act::Edit(thing.id.clone()));
                }
            },
        );
        neon::rule(ui);
    });
}

/// What the form still lacks before it can be published.
fn missing(state: &StallUi, pack: Option<&Pack>) -> Option<&'static str> {
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    state.form.words().err().or_else(|| (edited.is_none() && state.form.picked.is_none()).then_some("It needs a picture."))
}

/// The page's one coral button, up beside its title. It asks once more.
pub fn publish_button(app: &mut App, ui: &mut egui::Ui) {
    let Some(site) = app.ws.as_ref().map(|ws| ws.site()) else { return };
    let pack = stall::published(&site);
    let busy = app.busy.is_some();
    let state = &mut app.buddies_ui.stall;
    let edits = state.editing.is_some();
    let lacks = missing(state, pack.as_ref());
    if lacks.is_some() {
        state.asking = false;
    }
    let ready = lacks.is_none() && !busy;
    if state.asking {
        // Right to left: the coral one stays where the first press was.
        if primary_button(ui, "Yes, publish", ready) {
            state.publish = true;
        }
        if kit::small_button(ui, "Cancel", true) {
            state.asking = false;
        }
    } else if primary_button(ui, if edits { "Publish the change…" } else { "Publish…" }, ready) {
        state.asking = true;
    }
}

/// The thing as a friend gets it.
fn preview(ui: &mut egui::Ui, state: &StallUi, site: &Path, pack: Option<&Pack>) {
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    let f = &state.form;
    neon::panel(ui, kit::pal::cyan(), |ui| {
        neon::heading(ui, "What friends see", |_| ());
        let made = match edited {
            Some(thing) => texture(ui.ctx(), &thing.sha256, || stall::picture(site, thing)),
            None => f.picked.as_ref().and_then(|p| texture(ui.ctx(), &Sha256::of_bytes(&p.bytes), || Some(p.picture.clone()))),
        };
        let wide = ui.available_width().min(380.0);
        ui.vertical_centered(|ui| {
            let motion = Moving {
                movement: f.movement(),
                sky: edited.map_or(f.sky, |t| t.place() == Some(Place::Sky)),
                phase: edited.map_or(0.0, |t| motion::phase(&t.id)),
            };
            show_picture(ui, made.as_ref(), vec2(wide, wide * 0.4), motion, true, 11.0);
            let name = if f.name.trim().is_empty() { "Its name" } else { f.name.trim() };
            ui.label(RichText::new(name).font(bold(16.0)).color(kit::pal::warm_white()));
            ui.label(RichText::new(f.about.trim()).font(regular(12.5)).color(kit::pal::text()));
            let price = Shells::typed(&f.number, f.step).filter(|p| !p.is_zero());
            let words = price.map_or_else(|| "Buy".to_owned(), |p| format!("Buy · {} {}", p.short(), if p == 1u32 { "shell" } else { "shells" }));
            kit::secondary_button(ui, &words, true);
        });
        ui.add_space(8.0);
        if let Some(missing) = missing(state, pack) {
            neon::note(ui, missing);
        } else if state.asking {
            ui.label(RichText::new("Friends see this within the hour.").color(kit::pal::amber()));
        } else {
            neon::note(ui, "Publish it with the button up top.");
        }
    });
}

/// Still or one of the movements, and how fast.
fn movement(ui: &mut egui::Ui, f: &mut Form) {
    ui.label(RichText::new("How it moves").color(kit::pal::text_body()));
    ui.horizontal_wrapped(|ui| {
        let choices = std::iter::once(None).chain(Motion::ALL.map(Some));
        for choice in choices {
            let label = choice.map_or("Still", Motion::label);
            if kit::segmented(ui, [label], usize::from(f.motion != choice), [ACCENT], true).is_some() {
                f.motion = choice;
            }
        }
    });
    if f.motion.is_some() {
        ui.push_id("pace", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Pace").color(kit::pal::text_body()));
                let chosen = usize::from(f.pace.unwrap_or(NORMAL_PACE).saturating_sub(1));
                if let Some(i) = kit::segmented(ui, ["Slow", "Normal", "Quick"], chosen, [ACCENT; 3], true) {
                    f.pace = Some(i as u8 + 1);
                }
            });
        });
    }
}

/// Whether it stands or hangs.
fn place(ui: &mut egui::Ui, sky: &mut bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("It").color(kit::pal::text_body()));
        if let Some(i) = kit::segmented(ui, ["Stands on the ground", "Hangs in the sky"], usize::from(*sky), [ACCENT, ACCENT], true) {
            *sky = i == 1;
        }
    });
}

fn draw_form(ui: &mut egui::Ui, state: &mut StallUi, site: &Path, pack: Option<&Pack>, act: &mut Option<Act>) {
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    let title = if edited.is_some() { "Change a thing" } else { "Add a thing" };
    let (another, ()) = layout::card(ui, title, |ui| edited.is_some() && kit::small_button(ui, "Add a new one instead", true), |ui| {
        let f = &mut state.form;
        // With a key, where it goes is asked before drawing: it changes what is drawn.
        let mut place_asked = false;
        if edited.is_none() {
            if let Some(i) = kit::tabs(ui, &["From words", "From a file"], usize::from(state.from_file)) {
                state.from_file = i == 1;
            }
            if state.from_file {
                ui.horizontal_wrapped(|ui| {
                    if outline_button(ui, "Pick a picture…", true) {
                        *act = Some(Act::Choose);
                    }
                    let line = f.picked.as_ref().map_or("or drop one here: PNG, see-through background, at most 512 by 512 and 512 KB.", |p| &p.file);
                    ui.label(RichText::new(line).color(kit::pal::muted()));
                });
            } else if let Some(dir) = config::dir() {
                if state.pictures.has_key() {
                    place(ui, &mut f.sky);
                    place_asked = true;
                }
                let chosen = f.picked.as_ref().map(|p| Sha256::of_bytes(&p.bytes));
                if let Some((bytes, picture)) = state.pictures.show(ui, &dir, f.sky, chosen) {
                    (f.picked, f.refused) = (Some(Picked { file: "A drawn picture".to_owned(), bytes, picture }), None);
                }
            } else {
                ui.label(RichText::new("Windows didn't say where to keep the key.").color(kit::pal::error()));
            }
            if let Some(why) = &f.refused {
                ui.label(RichText::new(why).color(kit::pal::error()));
            }
            for warning in f.picked.iter().flat_map(|p| p.picture.warnings()) {
                ui.label(RichText::new(warning).color(kit::pal::amber()));
            }
        }
        let field = |ui: &mut egui::Ui, name: &str, text: &mut String, limit: usize, hint: &str| {
            let label = ui.label(RichText::new(name).color(kit::pal::text_body()));
            let edit = egui::TextEdit::singleline(text).char_limit(limit).hint_text(hint).desired_width(f32::INFINITY);
            ui.add(edit).labelled_by(label.id);
        };
        field(ui, "Name", &mut f.name, MAX_NAME, "Paper moon");
        field(ui, "A line about it", &mut f.about, MAX_ABOUT, "A second moon, for nights when one is not enough.");
        if edited.is_none() && !place_asked {
            place(ui, &mut f.sky);
        }
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(RichText::new("Price").color(kit::pal::text_body()));
            ui.add(egui::TextEdit::singleline(&mut f.number).hint_text("5").desired_width(90.0)).labelled_by(label.id);
            let names: Vec<&str> = Shells::step_names().collect();
            egui::ComboBox::from_id_salt("stall-price").selected_text(names.get(f.step).copied().unwrap_or("shells")).show_ui(ui, |ui| {
                for (step, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut f.step, step, *name);
                }
            });
        });
        field(ui, "For sale from (optional)", &mut f.from, 10, "2027-03-01");

        movement(ui, f);

    });
    if another {
        *act = Some(Act::New);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn editing_starts_from_how_it_moves() {
        let mut thing = Thing { id: "moon".into(), name: "Moon".into(), about: String::new(), price: 5u32.into(), from: None, off: false, kind: "sky".into(), motion: Some("drift".into()), pace: Some(1), w: 8, h: 8, size: 9, sha256: Sha256::of_bytes(b"x") };
        assert_eq!(Form::of(&thing).words().unwrap().movement, Some((Motion::Drift, 1)));
        (thing.motion, thing.pace) = (None, None);
        assert_eq!(Form::of(&thing).words().unwrap().movement, None);
    }

    #[test]
    fn the_form_says_what_is_missing_and_reads_the_price() {
        let mut f = Form::default();
        assert_eq!(f.words().err(), Some("Give it a name."));
        f.name = "Moon".into();
        assert!(f.words().is_err());
        (f.number, f.step) = ("5".into(), 4);
        let words = f.words().unwrap();
        assert_eq!((words.price, words.from), (Shells::pow10(12).times(5), None));
        f.from = "March".into();
        assert!(f.words().is_err());
        f.from = "2027-03-01".into();
        assert_eq!(f.words().unwrap().from.as_deref(), Some("2027-03-01"));
        assert_eq!(f.words().unwrap().movement, None);
        f.motion = Some(Motion::Bob);
        assert_eq!(f.words().unwrap().movement, Some((Motion::Bob, NORMAL_PACE)));
        (f.number, f.step) = ("0".into(), 0);
        assert!(f.words().is_err());
        f.pick(&PathBuf::from("/no/such/file.png"));
        assert!(f.picked.is_none() && f.refused.is_some());
    }
}
