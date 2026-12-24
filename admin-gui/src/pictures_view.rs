//! "From words" under "Add a thing": the owner says what to draw, OpenAI draws
//! it with the owner's own key (`banada_admin::pictures`), and a picture that
//! is clicked becomes the form's picture. Nothing is published from here.
//!
//! Every call costs money, so there is one at a time, only on a press, and it
//! is never repeated by itself.

use std::{
    path::Path,
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use banada_admin::pictures::{self, Ask, DrawError, Drawn, Key, Made, Model};
use banada_core::manifest::Sha256;
use banada_ui::{
    panes::{self, Btn, Field, AM, BACK, CY, EDGE, ER, MUT, TX, K},
    plural,
};
use eframe::egui::{self, vec2, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions};

/// How many drawn pictures are kept, in memory only.
const KEPT: usize = 12;

/// Counts the changes made to the key elsewhere (Setup > Keys).
static KEY_CHANGES: AtomicU32 = AtomicU32::new(0);

/// The key was saved or forgotten elsewhere: read it again.
pub(crate) fn key_changed() {
    KEY_CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// What the view keeps between frames.
pub struct PicturesUi {
    /// The `KEY_CHANGES` at which the key and the count were read.
    loaded: Option<u32>,
    key: Option<Key>,
    /// The key being pasted, until it is saved.
    pasted: String,
    /// The box it was pasted into, whose undo history holds it too.
    pasted_in: Option<egui::Id>,
    /// "Style" is unfolded.
    styling: bool,
    replacing: bool,
    /// "Forget the key" was pressed: the question is open.
    forgetting: bool,
    key_trouble: Option<String>,
    words: String,
    count: u8,
    model: Model,
    style: String,
    /// The call that is out.
    job: Option<mpsc::Receiver<Result<Drawn, DrawError>>>,
    trouble: Option<DrawError>,
    left_out: usize,
    /// The newest first.
    results: Vec<Tile>,
    month: u32,
}

impl Default for PicturesUi {
    fn default() -> Self {
        PicturesUi {
            loaded: None,
            key: None,
            pasted: String::new(),
            pasted_in: None,
            styling: false,
            replacing: false,
            forgetting: false,
            key_trouble: None,
            words: String::new(),
            count: 2,
            model: Model::Quick,
            style: pictures::STYLE.to_owned(),
            job: None,
            trouble: None,
            left_out: 0,
            results: Vec::new(),
            month: 0,
        }
    }
}

struct Tile {
    made: Made,
    hash: Sha256,
    texture: Option<TextureHandle>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Open a page in the browser. Only the fixed addresses of `pictures`.
fn open(url: &'static str) {
    let with = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = std::process::Command::new(with).arg(url).spawn();
}

fn link(ui: &mut egui::Ui, k: K, label: &str, url: &'static str) {
    if panes::lk(ui, k, label).clicked() {
        open(url);
    }
}

#[cfg(not(feature = "ui-testing"))]
fn call(key: &Key, ask: &Ask) -> Result<Drawn, DrawError> {
    pictures::draw(key, ask)
}

/// A UI-testing build never talks to OpenAI: it draws from the stand-in on this
/// PC (`scripts/fake_pictures.py`), or from nowhere.
#[cfg(feature = "ui-testing")]
fn call(key: &Key, ask: &Ask) -> Result<Drawn, DrawError> {
    let base = std::env::var("BANADA_ADMIN_PICTURES_URL").unwrap_or_else(|_| "http://127.0.0.1:9".to_owned());
    pictures::draw_from_stand_in(&base, key, ask)
}

impl PicturesUi {
    /// The form was published: what was drawn for it goes.
    pub fn clear(&mut self) {
        self.results.clear();
        (self.trouble, self.left_out) = (None, 0);
    }

    fn load(&mut self, dir: &Path) {
        let changes = KEY_CHANGES.load(Ordering::Relaxed);
        if self.loaded != Some(changes) {
            self.loaded = Some(changes);
            self.key = pictures::load_key(dir);
            self.month = pictures::drawn_this_month(dir, now());
        }
    }

    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    /// Take in what the call brought, if it is back.
    fn receive(&mut self, dir: &Path) {
        let Some(job) = &self.job else { return };
        let got = match job.try_recv() {
            Ok(got) => got,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(DrawError::Broke),
        };
        self.job = None;
        self.month = pictures::drawn_this_month(dir, now());
        match got {
            Ok(drawn) => self.keep(drawn),
            Err(e) => self.trouble = Some(e),
        }
    }

    fn keep(&mut self, drawn: Drawn) {
        self.left_out = drawn.left_out;
        let new = drawn.pictures.into_iter().map(|made| Tile { hash: Sha256::of_bytes(&made.bytes), made, texture: None });
        self.results.splice(0..0, new);
        self.results.truncate(KEPT);
    }

    /// Send what was asked, once, on a thread of its own.
    fn start(&mut self, ctx: &egui::Context, dir: &Path, ask: Ask) {
        let Some(key) = self.key.clone() else { return };
        if self.job.is_some() {
            return;
        }
        let (send, job) = mpsc::channel();
        (self.job, self.trouble, self.left_out) = (Some(job), None, 0);
        let (ctx, dir) = (ctx.clone(), dir.to_owned());
        std::thread::spawn(move || {
            let got = call(&key, &ask);
            // Counted here, so it counts whichever page is open by then.
            if let Ok(drawn) = &got {
                pictures::count_drawn(&dir, now(), drawn.pictures.len() + drawn.left_out);
            }
            let _ = send.send(got);
            ctx.request_repaint();
        });
    }

    fn drop_pasted(&mut self, ctx: &egui::Context) {
        self.pasted.clear();
        // The text field's undo history holds what was typed.
        if let Some(id) = self.pasted_in.take() {
            ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
        }
    }

    /// The card that asks for the key.
    fn ask_for_key(&mut self, ui: &mut egui::Ui, k: K, dir: &Path) {
        panes::gap(ui, k, 12.0);
        panes::note(ui, k, "Banada Admin can draw a picture from your words. It costs a few cents a picture, paid to OpenAI from your own account.");
        for (step, label, url) in [
            ("1. Make an account and add some credit:", "platform.openai.com", pictures::BILLING_PAGE),
            ("2. Make an API key:", "platform.openai.com/api-keys", pictures::KEYS_PAGE),
        ] {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 15.0, TX, step);
            link(ui, k, label, url);
        }
        let field = panes::password(ui, k, "3. Paste the key here:", &mut self.pasted, "sk-\u{2026}");
        self.pasted_in = Some(field.id);
        panes::bt(ui, k, |ui| {
            let ready = !self.pasted.trim().is_empty();
            if panes::btn(ui, k, if ready { Btn::Line(CY) } else { Btn::Off }, "Save the key").clicked() && ready {
                let saved = Key::new(&self.pasted).map_err(str::to_owned).and_then(|key| {
                    pictures::save_key(dir, &key).map_err(|e| format!("The key couldn't be saved: {e}"))?;
                    Ok(key)
                });
                match saved {
                    Ok(key) => {
                        self.drop_pasted(ui.ctx());
                        (self.key, self.replacing, self.key_trouble, self.trouble, self.month) = (Some(key), false, None, None, 0);
                    }
                    Err(why) => self.key_trouble = Some(why),
                }
            }
            if self.replacing && panes::btn(ui, k, Btn::Quiet, "Cancel").clicked() {
                self.drop_pasted(ui.ctx());
                (self.replacing, self.key_trouble) = (false, None);
            }
        });
        if let Some(why) = &self.key_trouble {
            panes::say(ui, k, 14.0, ER, why);
        }
    }

    /// Draws the view. The picture that was clicked, if any: its bytes, ready
    /// to publish. `chosen`: the form's picture now.
    pub fn show(&mut self, ui: &mut egui::Ui, k: K, dir: &Path, sky: bool, chosen: Option<Sha256>) -> Option<(Vec<u8>, banada_core::stall::Picture)> {
        self.load(dir);
        self.receive(dir);
        if self.key.is_none() || self.replacing {
            self.ask_for_key(ui, k, dir);
            // What was drawn stays in sight.
            return self.tiles(ui, k, chosen);
        }
        let drawing = self.job.is_some();
        panes::input(ui, k, &mut self.words, Field { label: "What to draw", hint: "a paper lantern shaped like a fish", limit: *pictures::WORDS.end(), ..Field::default() });
        panes::lab(ui, k, "How many");
        if let Some(i) = panes::seg(ui, k, &["1", "2", "3", "4"], usize::from(self.count - 1)) {
            if !drawing {
                self.count = i as u8 + 1;
            }
        }
        panes::gap(ui, k, 8.0);
        if let Some(i) = panes::seg(ui, k, &["Quick", "Finer"], usize::from(self.model == Model::Finer)) {
            if !drawing {
                self.model = if i == 1 { Model::Finer } else { Model::Quick };
            }
        }
        panes::gap(ui, k, 10.0);
        if panes::lk(ui, k, if self.styling { "Hide the style" } else { "Style" }).clicked() {
            self.styling = !self.styling;
        }
        if self.styling {
            panes::input(ui, k, &mut self.style, Field { hint: "Style", rows: 4, limit: pictures::MAX_STYLE, ..Field::default() });
            panes::bt(ui, k, |ui| {
                let changed = self.style != pictures::STYLE;
                if panes::btn(ui, k, if changed { Btn::Quiet } else { Btn::Off }, "Back to standard").clicked() && changed {
                    self.style = pictures::STYLE.to_owned();
                }
            });
        }
        let ask = Ask { words: self.words.clone(), style: self.style.clone(), sky, count: self.count, model: self.model };
        if drawing {
            panes::gap(ui, k, 10.0);
            panes::loading(ui, k, "Drawing\u{2026} this can take a minute.");
        } else {
            let ready = ask.check();
            let button = if self.results.is_empty() { "Draw" } else { "Draw again" };
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, if ready.is_ok() { Btn::Line(CY) } else { Btn::Off }, button).clicked() && ready.is_ok() {
                    self.start(ui.ctx(), dir, ask);
                }
            });
            if let Err(why) = ready {
                panes::say(ui, k, 14.0, MUT, why);
            }
        }
        if let Some(trouble) = &self.trouble {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 14.0, ER, &trouble.to_string());
            if let Some((label, url)) = trouble.link() {
                link(ui, k, label, url);
            }
        }
        if self.left_out > 0 {
            let left = plural(self.left_out, "picture");
            panes::say(ui, k, 14.0, AM, &format!("{left} couldn't be used (damaged, or with no see-through background) and was left out."));
        }
        let picked = self.tiles(ui, k, chosen);
        let drawn = plural(self.month as usize, "picture");
        panes::fade(ui, k, &format!("{drawn} drawn with this key on this PC this month."));
        panes::bt(ui, k, |ui| {
            link(ui, k, "What it cost (OpenAI)", pictures::USAGE_PAGE);
            let how = if drawing { Btn::Off } else { Btn::Quiet };
            if panes::btn(ui, k, how, "Replace the key").clicked() && !drawing {
                (self.replacing, self.forgetting) = (true, false);
            }
            if panes::btn(ui, k, how, "Forget the key").clicked() && !drawing {
                self.forgetting = true;
            }
        });
        if self.forgetting {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 14.0, AM, "Forget the key? To draw again you'd paste one in again.");
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, if drawing { Btn::Off } else { Btn::Line(ER) }, "Yes, forget it").clicked() && !drawing {
                    self.forgetting = false;
                    match pictures::forget_key(dir) {
                        Ok(()) => (self.key, self.month, self.key_trouble) = (None, 0, None),
                        Err(e) => self.key_trouble = Some(format!("The key couldn't be removed: {e}")),
                    }
                }
                if panes::btn(ui, k, Btn::Quiet, "Keep it").clicked() {
                    self.forgetting = false;
                }
            });
        }
        if let (Some(why), true) = (&self.key_trouble, self.key.is_some()) {
            panes::say(ui, k, 14.0, ER, why);
        }
        panes::gap(ui, k, 4.0);
        picked
    }

    /// Each picture on a dark and on a light patch, so its see-through edge
    /// shows.
    fn tiles(&mut self, ui: &mut egui::Ui, k: K, chosen: Option<Sha256>) -> Option<(Vec<u8>, banada_core::stall::Picture)> {
        if self.results.is_empty() {
            return None;
        }
        let mut picked = None;
        panes::fade(ui, k, "Click one to use it.");
        ui.horizontal_wrapped(|ui| {
            for (i, tile) in self.results.iter_mut().enumerate() {
                let picture = &tile.made.picture;
                let texture = tile.texture.get_or_insert_with(|| {
                    let small = picture.clone().shrunk(256);
                    let size = [small.width as usize, small.height as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &small.rgba);
                    ui.ctx().load_texture(format!("drawn-{}", tile.hash.to_hex()), image, TextureOptions::LINEAR)
                });
                let patch = 68.0;
                let (rect, response) = ui.allocate_exact_size(vec2(patch * 2.0 + 8.0, patch + 8.0), Sense::click());
                let chosen = chosen == Some(tile.hash);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, format!("Drawn picture {}", i + 1)));
                let painter = ui.painter();
                let size = texture.size_vec2();
                let size = size * ((patch - 6.0) / size.x.max(size.y));
                let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                for (at, ground) in [BACK, TX].into_iter().enumerate() {
                    let side = egui::Rect::from_min_size(rect.min + vec2(4.0 + at as f32 * patch, 4.0), vec2(patch, patch));
                    painter.rect_filled(side, 0, ground);
                    painter.image(texture.id(), egui::Rect::from_center_size(side.center(), size), whole, egui::Color32::WHITE);
                }
                let line = if chosen {
                    Stroke::new(2.0, CY)
                } else if response.hovered() {
                    Stroke::new(1.0, CY)
                } else {
                    Stroke::new(1.0, EDGE)
                };
                painter.rect_stroke(rect, 0, line, StrokeKind::Inside);
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    picked = Some((tile.made.bytes.clone(), tile.made.picture.clone()));
                }
            }
        });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(shade: u8) -> Made {
        let picture = banada_core::stall::Picture { width: 1, height: 1, rgba: vec![shade; 4] };
        Made { bytes: vec![shade], picture }
    }

    #[test]
    fn the_newest_twelve_are_kept_until_the_form_is_published() {
        let mut ui = PicturesUi::default();
        for shade in 0..7 {
            ui.keep(Drawn { pictures: vec![made(shade * 2), made(shade * 2 + 1)], left_out: 0 });
        }
        assert_eq!(ui.results.len(), KEPT);
        assert_eq!((ui.results[0].made.bytes[0], ui.results[1].made.bytes[0], ui.results[11].made.bytes[0]), (12, 13, 3));
        ui.clear();
        assert!(ui.results.is_empty());
    }

    #[test]
    fn one_call_at_a_time_and_none_without_a_key() {
        let mut ui = PicturesUi::default();
        let (ctx, dir) = (egui::Context::default(), std::env::temp_dir());
        let ask = Ask { words: "a moon".into(), style: String::new(), sky: false, count: 1, model: Model::Quick };
        ui.start(&ctx, &dir, ask.clone());
        assert!(ui.job.is_none(), "no key");
        let (_send, job) = mpsc::channel();
        (ui.key, ui.job) = (Some(Key::new("made-up").unwrap()), Some(job));
        ui.trouble = Some(DrawError::Offline);
        ui.start(&ctx, &dir, ask);
        assert_eq!(ui.trouble, Some(DrawError::Offline), "the one that is out is left alone");
    }
}
