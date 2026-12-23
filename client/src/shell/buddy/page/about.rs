//! The About tab: the moods it has, its face by the Windows clock, and the one
//! reroll.

use banada_core::buddy::Species;
use banada_ui::{self as kit, buddy as art, space, sprite::Pose, text};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke};

use super::{super::*, Me};

const GAP: f32 = 16.0;

pub(super) fn show(buddy: &mut BuddyUi, ui: &mut egui::Ui, me: &Me, settings: &mut SettingsStore, taken: Option<&[Species]>) {
    buddy.moods(ui, &me.dressed);
    ui.add_space(space::XXL);
    let found = format!(
        "{0}'s face is by the Windows clock. An amber dot on it means an update is waiting.\n\
         Can't see it? Click the ^ arrow by the clock, then drag {0} out.",
        me.save.name
    );
    kit::dashed_note(ui, "Icon by the clock", &found);
    buddy.reroll(ui, &me.dressed, settings, taken);
}

impl BuddyUi {
    /// The one reroll: another free animal, and the player keeps either one.
    /// Gone for good once chosen.
    fn reroll(&mut self, ui: &mut egui::Ui, d: &Dressed, settings: &mut SettingsStore, taken: Option<&[Species]>) {
        let save = &settings.get().buddy;
        // Somebody who picked from three shapes has had their say.
        if save.chosen {
            return;
        }
        let name = save.name.clone();
        match save.reroll {
            Some(Reroll { done: true, .. }) => {}
            Some(Reroll { offer, .. }) => {
                ui.add_space(space::XL);
                kit::section_label(ui, "Which one is yours?");
                ui.add_space(space::XS);
                let words = format!("Keep either one as {name}. The other goes back for somebody else, and this can't be done again.");
                ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
                ui.add_space(space::S);
                let new = Dressed { buddy: Buddy { species: offer, ..d.buddy }, ..*d };
                let mut choice = None;
                ui.horizontal_wrapped(|ui| {
                    for (who, is_new) in [(d, false), (&new, true)] {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 130.0), Sense::hover());
                            let size = 110.0 * (0.4 + 0.6 * who.relative_size().min(1.0));
                            art::paint_buddy(ui.painter(), who, rect.center_bottom() - vec2(0.0, 6.0), size, Pose::default());
                            let animal = who.buddy.species.label();
                            let line = if is_new { format!("New: {animal}") } else { format!("Now: {animal}") };
                            ui.label(RichText::new(line).color(kit::pal::muted()));
                            if kit::secondary_button(ui, &format!("Keep the {}", animal.to_lowercase()), true) {
                                choice = Some(is_new);
                            }
                        });
                        ui.add_space(space::L);
                    }
                });
                if let Some(is_new) = choice {
                    settings.update(|s| {
                        let save = &mut s.buddy;
                        save.reroll = Some(Reroll { offer, done: true });
                        if is_new {
                            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                            save.made = Made { at: now.max(save.made.at + 1), buddy: Some(new.buddy), ..save.made };
                        }
                    });
                    ui.ctx().request_repaint();
                }
            }
            None => {
                // Only with the site's word on what is free, and only when it
                // will hear of it (usage on).
                let Some(taken) = taken.filter(|_| !settings.get().skip_usage_id) else { return };
                let offer = Species::reroll(&seed(settings.get()), d.buddy.species, taken);
                ui.add_space(space::M);
                let Some(offer) = offer else {
                    ui.label(RichText::new("No other animal is free to try right now.").color(kit::pal::muted()));
                    return;
                };
                if !self.rerolling {
                    if kit::small_button(ui, "Not your animal? Try another", true) {
                        self.rerolling = true;
                    }
                    return;
                }
                let words = format!(
                    "You get this once, ever. You'll see one other animal next to {name} and keep whichever you like."
                );
                ui.label(RichText::new(words).font(text(15.0)).color(kit::pal::text()));
                ui.add_space(space::XS);
                ui.horizontal(|ui| {
                    if kit::secondary_button(ui, "Show me", true) {
                        settings.update(|s| s.buddy.reroll = Some(Reroll { offer, done: false }));
                        self.rerolling = false;
                        ui.ctx().request_repaint();
                    }
                    if kit::small_button(ui, "Not now", true) {
                        self.rerolling = false;
                    }
                });
            }
        }
    }

    /// The moods board, with this buddy. The one it is in now is lit.
    fn moods(&self, ui: &mut egui::Ui, d: &Dressed) {
        kit::section_label(ui, "One buddy, six moods");
        ui.add_space(space::S);
        let all = [Mood::UpToDate, Mood::Update(1), Mood::Installing(Some(0.43)), Mood::ServerAsleep, Mood::FriendIn, Mood::Broke];
        // Its words need the grown-up look: a hatchling's props would cover it.
        let grown = Dressed { stage: d.stage.max(Stage::Fledgling), ..*d };
        let size = 88.0;
        tiles(ui, &all, 170.0, 186.0, |ui, rect, mood| {
            let now = std::mem::discriminant(mood) == std::mem::discriminant(&self.mood);
            let (name, color) = mood.on_the_board();
            let painter = ui.painter();
            if now {
                kit::paint::neon_rect(painter, rect, 1.0, color, 0.4);
            } else {
                painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
            }
            let ground = rect.top() + 112.0;
            let x = rect.left() + rect.width() * 0.42;
            let play = match mood {
                Mood::Installing(_) => kit::sprite::Play::Walk,
                Mood::FriendIn => kit::sprite::Play::Wave,
                Mood::Broke => kit::sprite::Play::Shiver,
                Mood::Update(_) => kit::sprite::Play::Happy,
                _ => kit::sprite::Play::Idle,
            };
            art::paint_buddy(painter, &grown, standing(&grown, pos2(x, ground), size), size, Pose { play: Some((play, 0.4)), ..Pose::default() });
            paint_prop(painter, *mood, self.visitor.as_ref(), pos2(x, ground), size, 0.75, false);
            if let Mood::Installing(Some(done)) = mood {
                let (from, to) = (pos2(rect.left() + 18.0, ground + 8.0), pos2(rect.right() - 18.0, ground + 8.0));
                painter.line_segment([from, to], Stroke::new(3.0, kit::look().track));
                kit::paint::neon_line(painter, vec![from, from.lerp(to, *done)], 3.0, kit::pal::cyan());
            }
            let at = pos2(rect.left() + 14.0, rect.top() + 130.0);
            let galley = painter.layout_job(kit::spaced_job(&name.to_uppercase(), kit::mono(11.0), color, 0.12));
            painter.galley(at, galley, color);
            let what = painter.layout(mood.explained().to_owned(), text(13.0), kit::pal::text(), rect.width() - 24.0);
            painter.galley(at + vec2(0.0, 20.0), what, kit::pal::text());
        });
        ui.add_space(space::XS);
        ui.label(RichText::new("It sleeps when it's late, or when you've been away from the window a while.").color(kit::pal::muted()));
    }
}

impl Mood {
    /// Its name on the moods board, and its colour there.
    fn on_the_board(self) -> (&'static str, Color32) {
        match self {
            Mood::UpToDate => ("All up to date", kit::pal::mint()),
            Mood::Update(_) => ("Update waiting", kit::pal::amber()),
            Mood::Installing(_) => ("Installing", kit::pal::cyan()),
            Mood::ServerAsleep => ("Server is off", kit::pal::amber()),
            Mood::FriendIn => ("Friend came in", kit::pal::violet()),
            Mood::Broke => ("Something broke", kit::pal::amber()),
        }
    }

    fn explained(self) -> &'static str {
        match self {
            Mood::UpToDate => "Pottering by the door. Nothing needs you.",
            Mood::Update(_) => "Turns up with a parcel and waits politely.",
            Mood::Installing(_) => "Paces the progress line until it is done.",
            Mood::ServerAsleep => "Holds a lantern and carries on as ever.",
            Mood::FriendIn => "Waves when someone else opens Banada.",
            Mood::Broke => "Looks worried and offers to send a report.",
        }
    }
}

/// Equal boxes, as many in a row as fit.
fn tiles<T>(ui: &mut egui::Ui, items: &[T], min: f32, height: f32, mut draw: impl FnMut(&mut egui::Ui, Rect, &T)) {
    let width = ui.available_width();
    let fit = (((width + GAP) / (min + GAP)) as usize).clamp(1, items.len().max(1));
    // No lonely last box: 6 go in rows of 6, 3, 2.
    let per_row = (1..=fit).rev().find(|n| items.len().is_multiple_of(*n)).unwrap_or(fit);
    let each = (width - GAP * (per_row - 1) as f32) / per_row as f32;
    let rows = items.len().div_ceil(per_row);
    let (all, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (height + GAP) - GAP), Sense::hover());
    for (i, item) in items.iter().enumerate() {
        let at = all.min + vec2((i % per_row) as f32 * (each + GAP), (i / per_row) as f32 * (height + GAP));
        draw(ui, Rect::from_min_size(at, vec2(each, height)), item);
    }
}
