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
    motion::{self, Moving},
    panes::{self, Art, Btn, Card, Cta, Field, Page, Row, Size, AM, CY, ER, MUT},
    sticker::Sticker,
};
use eframe::egui::{self, vec2, Sense, TextureHandle, TextureOptions, UiBuilder};

use crate::{app::App, config, pictures_view::PicturesUi};

/// What the view keeps between frames.
#[derive(Default)]
pub struct StallUi {
    form: Form,
    /// The thing being edited; `None`: adding a new one.
    editing: Option<String>,
    /// "Publish" was pressed: the question is open.
    asking: bool,
    /// "Taken off" is unfolded.
    show_off: bool,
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
        ui.painter().rect_stroke(rect.shrink(4.0), 8.0, egui::Stroke::new(1.0, panes::EDGE), egui::StrokeKind::Inside);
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
    let access = Access::read(&usage::dir_for_site(&site)).map(|a| a.on);
    let busy = app.busy.is_some();
    let p = Page::of(ui);
    let k = p.k;
    crate::pages::packs::status(app, ui, k);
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
    if !matches!(access, Ok(true)) {
        let words = match access {
            Ok(_) => "Access control is off, so nobody gets these. Turn it on to share them with approved friends.",
            Err(_) => "The list of who gets in can\u{2019}t be read, so it isn\u{2019}t known who gets these.",
        };
        panes::say(ui, k, 15.0, AM, words);
        panes::gap(ui, k, 12.0);
    }
    let mut act = None;
    let columns = if p.small { 1 } else { 3 };
    let mut column = |ui: &mut egui::Ui, i: usize| match i {
        0 => draw_list(ui, p, state, &site, pack.as_ref(), busy, &mut act),
        1 => draw_form(ui, p, state, pack.as_ref(), &mut act),
        _ => preview(ui, p, state, &site, pack.as_ref(), busy, &mut act),
    };
    if columns == 1 {
        for i in 0..3 {
            column(ui, i);
        }
    } else {
        panes::split(ui, k, columns, 26.0, column);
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

fn draw_list(ui: &mut egui::Ui, p: Page, state: &mut StallUi, site: &Path, pack: Option<&Pack>, busy: bool, act: &mut Option<Act>) {
    let k = p.k;
    let things: &[Thing] = pack.map_or(&[], |p| &p.things);
    let unreadable = pack.is_none() && site.join("stall.json").exists();
    let on = things.iter().filter(|t| !t.off).count();
    let side = if on > 0 { banada_ui::plural(on, "thing") } else { String::new() };
    panes::sec(ui, k, "On the stall", &side, |ui| {
        if things.is_empty() {
            if unreadable {
                panes::say(ui, k, 15.0, ER, "The list on your site can\u{2019}t be read.");
            } else {
                panes::empty(ui, k, Sticker::SnowFort, "Nothing yet", "Your own things for the Snow Market stand here.");
            }
        }
        for thing in things.iter().filter(|t| !t.off) {
            thing_row(ui, p, state, site, thing, busy, act);
        }
        let off: Vec<&Thing> = things.iter().filter(|t| t.off).collect();
        if !off.is_empty() {
            let count = off.len().to_string();
            let fold = Row::new("Taken off").value(&count, MUT).on(state.show_off).plain();
            if fold.show(ui, k).clicked() {
                state.show_off = !state.show_off;
            }
            if state.show_off {
                for thing in off {
                    thing_row(ui, p, state, site, thing, busy, act);
                }
            }
        }
    });
}

fn thing_row(ui: &mut egui::Ui, p: Page, state: &StallUi, site: &Path, thing: &Thing, busy: bool, act: &mut Option<Act>) {
    let k = p.k;
    ui.push_id(&thing.id, |ui| {
        // Moves only under the pointer: a whole list would be restless.
        let row = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), k.l(64.0)));
        let hovered = ui.rect_contains_pointer(row);
        let from = thing.from.as_ref().map_or_else(String::new, |d| format!(" \u{b7} from {d}"));
        let sub = format!("{}{from}", thing.price.count());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = k.l(10.0);
            let made = texture(ui.ctx(), &thing.sha256, || stall::picture(site, thing));
            show_picture(ui, made.as_ref(), k.v(52.0, 52.0), moving(thing), hovered, k.l(8.0));
            ui.vertical(|ui| {
                Row::new(&thing.name).sub(&sub).plain().on(state.editing.as_ref() == Some(&thing.id)).show_with(ui, k, |ui| {
                    let how = if busy { Btn::Off } else { Btn::Quiet };
                    if panes::button(ui, k, how, Size::Usual, "Edit", &format!("Edit {}", thing.name)).clicked() && !busy {
                        *act = Some(Act::Edit(thing.id.clone()));
                    }
                    let words = if thing.off { "Put back" } else { "Take off" };
                    if panes::button(ui, k, how, Size::Usual, words, &format!("{words} {}", thing.name)).clicked() && !busy {
                        *act = Some(Act::SetOff(thing.id.clone(), !thing.off));
                    }
                });
            });
        });
    });
}

/// What the form still lacks before it can be published.
fn missing(state: &StallUi, pack: Option<&Pack>) -> Option<&'static str> {
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    state.form.words().err().or_else(|| (edited.is_none() && state.form.picked.is_none()).then_some("It needs a picture."))
}

/// The thing as a friend gets it, and the page's one coral button. It asks
/// once more.
fn preview(ui: &mut egui::Ui, p: Page, state: &mut StallUi, site: &Path, pack: Option<&Pack>, busy: bool, act: &mut Option<Act>) {
    let k = p.k;
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    let lacks = missing(state, pack);
    if lacks.is_some() {
        state.asking = false;
    }
    let f = &state.form;
    let made = match edited {
        Some(thing) => texture(ui.ctx(), &thing.sha256, || stall::picture(site, thing)),
        None => f.picked.as_ref().and_then(|p| texture(ui.ctx(), &Sha256::of_bytes(&p.bytes), || Some(p.picture.clone()))),
    };
    let motion = Moving {
        movement: f.movement(),
        sky: edited.map_or(f.sky, |t| t.place() == Some(Place::Sky)),
        phase: edited.map_or(0.0, |t| motion::phase(&t.id)),
    };
    let picture = |ui: &mut egui::Ui, rect: egui::Rect| {
        let wide = rect.width().min(k.l(380.0));
        let size = vec2(wide, (wide * 0.5).min(rect.height()));
        let at = egui::Rect::from_center_size(rect.center(), size);
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        show_picture(&mut child, made.as_ref(), size, motion, true, k.l(11.0));
    };
    let name = if f.name.trim().is_empty() { "Its name" } else { f.name.trim() };
    let price = Shells::typed(&f.number, f.step).filter(|p| !p.is_zero());
    let buy = price.map_or_else(|| "Buy".to_owned(), |p| format!("Buy \u{b7} {} {}", p.short(), if p == 1u32 { "shell" } else { "shells" }));
    let about = f.about.trim();
    let asking = state.asking;
    let edits = state.editing.is_some();
    let mut pressed = None;
    Card::new("What friends see", CY).title_size(30.0).centred().art(Art::Paint(&picture)).art_high(220.0).show(ui, p, |ui| {
        panes::says(ui, k, name, about);
        panes::gap(ui, k, 10.0);
        ui.vertical_centered(|ui| {
            // Only how it looks: nothing is bought here.
            panes::btn(ui, k, Btn::Quiet, &buy);
        });
        panes::gap(ui, k, 14.0);
        if let Some(missing) = lacks {
            panes::says(ui, k, "", missing);
            panes::gap(ui, k, 10.0);
        } else if asking {
            panes::say(ui, k, 14.0, AM, "Friends see this within the hour.");
            panes::gap(ui, k, 10.0);
        }
        let ready = lacks.is_none() && !busy;
        if asking {
            if panes::cta(ui, k, Cta::Full, "Yes, publish", ready).clicked() {
                pressed = Some(true);
            }
            panes::gap(ui, k, 8.0);
            if panes::btn_tall(ui, k, Btn::Quiet, "Cancel").clicked() {
                pressed = Some(false);
            }
        } else {
            let words = if edits { "Publish the change\u{2026}" } else { "Publish\u{2026}" };
            if panes::cta(ui, k, Cta::Full, words, ready).clicked() {
                state.asking = true;
            }
        }
    });
    match pressed {
        Some(true) => *act = Some(Act::Publish),
        Some(false) => state.asking = false,
        None => {}
    }
}

/// Still or one of the movements, and how fast.
fn movement(ui: &mut egui::Ui, p: Page, f: &mut Form) {
    let k = p.k;
    panes::lab(ui, k, "How it moves");
    let choices: Vec<Option<Motion>> = std::iter::once(None).chain(Motion::ALL.map(Some)).collect();
    let names: Vec<&str> = choices.iter().map(|c| c.map_or("Still", Motion::label)).collect();
    let chosen = choices.iter().position(|c| *c == f.motion).unwrap_or(0);
    if let Some(i) = panes::pick_named(ui, k, "How it moves", &names, chosen) {
        f.motion = choices[i];
    }
    if f.motion.is_some() {
        panes::lab(ui, k, "Pace");
        let chosen = usize::from(f.pace.unwrap_or(NORMAL_PACE).saturating_sub(1));
        if let Some(i) = panes::seg(ui, k, &["Slow", "Normal", "Quick"], chosen) {
            f.pace = Some(i as u8 + 1);
        }
    }
}

/// Whether it stands or hangs.
fn place(ui: &mut egui::Ui, p: Page, sky: &mut bool) {
    panes::lab(ui, p.k, "It");
    if let Some(i) = panes::seg(ui, p.k, &["Stands on the ground", "Hangs in the sky"], usize::from(*sky)) {
        *sky = i == 1;
    }
}

fn draw_form(ui: &mut egui::Ui, p: Page, state: &mut StallUi, pack: Option<&Pack>, act: &mut Option<Act>) {
    let k = p.k;
    let edited = state.editing.as_ref().and_then(|id| pack.and_then(|p| p.thing(id)));
    let title = if edited.is_some() { "Change a thing" } else { "Add a thing" };
    let mut another = false;
    panes::sec_with(
        ui,
        k,
        title,
        |ui| another = edited.is_some() && panes::lk(ui, k, "Add a new one instead").clicked(),
        |ui| {
            let f = &mut state.form;
            // With a key, where it goes is asked before drawing: it changes what is drawn.
            let mut place_asked = false;
            if edited.is_none() {
                if let Some(i) = panes::seg(ui, k, &["From words", "From a file"], usize::from(state.from_file)) {
                    state.from_file = i == 1;
                }
                if state.from_file {
                    panes::bt(ui, k, |ui| {
                        if panes::btn(ui, k, Btn::Line(CY), "Pick a picture\u{2026}").clicked() {
                            *act = Some(Act::Choose);
                        }
                    });
                    let line = f.picked.as_ref().map_or("or drop one here: PNG, see-through background, at most 512 by 512 and 512 KB.", |p| &p.file);
                    panes::fade(ui, k, line);
                } else if let Some(dir) = config::dir() {
                    if state.pictures.has_key() {
                        place(ui, p, &mut f.sky);
                        place_asked = true;
                    }
                    let chosen = f.picked.as_ref().map(|p| Sha256::of_bytes(&p.bytes));
                    if let Some((bytes, picture)) = state.pictures.show(ui, k, &dir, f.sky, chosen) {
                        (f.picked, f.refused) = (Some(Picked { file: "A drawn picture".to_owned(), bytes, picture }), None);
                    }
                } else {
                    panes::say(ui, k, 14.0, ER, "Windows didn\u{2019}t say where to keep the key.");
                }
                if let Some(why) = &f.refused {
                    panes::say(ui, k, 14.0, ER, why);
                }
                for warning in f.picked.iter().flat_map(|p| p.picture.warnings()) {
                    panes::say(ui, k, 14.0, AM, warning);
                }
            }
            panes::input(ui, k, &mut f.name, Field { label: "Name", hint: "Paper moon", limit: MAX_NAME, ..Field::default() });
            panes::input(ui, k, &mut f.about, Field { label: "A line about it", hint: "A second moon, for nights when one is not enough.", limit: MAX_ABOUT, ..Field::default() });
            if edited.is_none() && !place_asked {
                place(ui, p, &mut f.sky);
            }
            panes::field(ui, k, "Price", &mut f.number, "5");
            panes::gap(ui, k, 8.0);
            let names: Vec<&str> = Shells::step_names().collect();
            if let Some(step) = panes::pick_named(ui, k, "Price in", &names, f.step) {
                f.step = step;
            }
            panes::input(ui, k, &mut f.from, Field { label: "For sale from (optional)", hint: "2027-03-01", limit: 10, ..Field::default() });
            movement(ui, p, f);
        },
    );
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
