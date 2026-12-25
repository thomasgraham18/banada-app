//! The cards over the ice: the head start, the haul, a new number, the last
//! page, the Thaw and its memory, and Records.

use banada_core::{buddy::Friend, shells::Shells};
use banada_ui::{
    self as kit, igloo_art,
    igloo_art::Food,
    mono_bold,
    sprite::Pose,
    sticker::Sticker,
    text_medium, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use super::{art::Art, records, words, Bricks, Desk, Showing, Tab};
use crate::{
    games::bricks::{self as rules, Aim, Buys, Memory},
    services::brick_sounds::{self as sounds, Cue},
    shell::buddy::talk::BrickNews,
};

/// What Mr. Walrus says as he closes the full ledger, and the button under it.
pub(super) const BOOK: [(&str, &str); 3] = [
    ("That was the last page. I have been filling this book since your first brick.", "Go on"),
    ("Every lantern is in it, and every haul. I added them up twice.", "Go on"),
    ("There\u{2019}s nothing left for me to add. The village keeps itself now. Here. It\u{2019}s yours.", "Take the ledger"),
];

/// Which card lies over the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Over {
    Haul,
    Number,
    Book,
    /// Said once, to a save from when bricks were their own money.
    Bought,
    Records,
    Ask,
    Memory,
}

/// The sheet's lengths: points to a unit.
#[derive(Clone, Copy)]
pub(super) struct Units(f32);

impl Units {
    pub fn len(self, units: f32) -> f32 {
        units * self.0
    }

    /// A font size, never too small to read.
    pub fn size(self, units: f32) -> f32 {
        (units * self.0).max(kit::fit::LEAST_TEXT + 2.0)
    }
}

/// How a card was answered.
#[derive(Default)]
struct Answer {
    go: bool,
    /// The quiet button, Escape, or a click beside the card.
    back: bool,
}

/// A card in the middle of the window, over a dimmed page. `add` says whether
/// its two buttons were pressed.
fn sheet(ctx: &egui::Context, u: Units, wide: f32, add: impl FnOnce(&mut egui::Ui) -> Answer) -> Answer {
    let screen = ctx.content_rect();
    let width = u.len(wide).min(screen.width() - 40.0);
    let frame = egui::Frame::new()
        .fill(kit::look().field)
        .stroke(Stroke::new(u.len(1.5).max(1.0), kit::look().line))
        .corner_radius(u.len(22.0) as u8)
        .inner_margin(egui::Margin { left: u.len(40.0) as i8, right: u.len(40.0) as i8, top: u.len(34.0) as i8, bottom: u.len(40.0) as i8 });
    let shade = kit::look().ground.gamma_multiply(0.85);
    let modal = egui::Modal::new(egui::Id::unique("brick-card")).frame(frame).backdrop_color(shade).show(ctx, |ui| {
        ui.set_width(width - 2.0 * u.len(40.0));
        let most = screen.height() - 40.0 - u.len(80.0);
        egui::ScrollArea::vertical().max_height(most).min_scrolled_height(most).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(u.len(10.0), u.len(8.0));
            ui.vertical_centered(add).inner
        })
    });
    let aside = modal.should_close();
    let mut answer = modal.inner.inner;
    // Space and Enter take the main button, as Escape takes the quiet one.
    let pressed = ctx.input_mut(|i| {
        let pressed = i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Space | egui::Key::Enter, pressed: true, repeat: false, .. }));
        i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        pressed
    });
    answer.go |= pressed;
    answer.back |= aside;
    answer
}

fn title(ui: &mut egui::Ui, u: Units, words: &str) {
    ui.label(RichText::new(words).font(kit::script(u.size(40.0))).color(kit::pal::warm_white()));
}

fn huge(ui: &mut egui::Ui, u: Units, words: &str) {
    ui.add_space(u.len(10.0));
    let room = ui.available_width();
    let galley = kit::fit::line(ui.painter(), room, kit::fit::LEAST_TEXT, mono_bold(u.size(46.0)), 0.0, kit::pal::mint(), words);
    let (rect, response) = ui.allocate_exact_size(vec2(room, galley.size().y), Sense::hover());
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.top()), galley, kit::pal::mint());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

fn body(ui: &mut egui::Ui, u: Units, words: &str) {
    ui.label(RichText::new(words).font(text_medium(u.size(17.0))).color(kit::pal::text_body()));
}

/// Mr. Walrus speaks, in his own lettering.
fn says(ui: &mut egui::Ui, u: Units, words: &str) {
    ui.label(RichText::new(words).font(kit::walrus::font(u.size(17.0))).color(kit::walrus::ink()));
}

fn hero(ui: &mut egui::Ui, u: Units) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), u.len(130.0)), Sense::hover()).0
}

/// The filled coral key, sinking on its edge.
fn go(ui: &mut egui::Ui, u: Units, face: &str) -> bool {
    let galley = ui.painter().layout_job(kit::spaced_job(&face.to_uppercase(), mono_bold(u.size(20.0)), kit::pal::on_fill(), 0.08));
    let size = vec2(galley.size().x + u.len(76.0), u.len(54.0));
    let (slot, response) = ui.allocate_exact_size(size + vec2(0.0, u.len(6.0)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, face));
    let down = kit::feel::press(ui, &response).clamp(-0.3, 1.0) * u.len(6.0);
    let cap = Rect::from_min_size(slot.min + vec2(0.0, down), size);
    let coral = kit::pal::coral();
    let edge = coral.lerp_to_gamma(kit::look().ground, 0.38);
    let glow = egui::Shadow { offset: [0, 0], blur: u.len(24.0).min(255.0) as u8, spread: 0, color: coral.gamma_multiply(0.3) };
    ui.painter().add(glow.as_shape(cap, u.len(14.0)));
    ui.painter().rect_filled(Rect::from_min_max(cap.min, pos2(cap.right(), slot.bottom())), u.len(14.0), edge);
    let fill = if response.hovered() { coral.lerp_to_gamma(Color32::WHITE, 0.07) } else { coral };
    ui.painter().rect_filled(cap, u.len(14.0), fill);
    ui.painter().galley(cap.center() - galley.size() / 2.0, galley, kit::pal::on_fill());
    kit::guide::mark(ui, crate::shell::tour::CARD, slot, kit::guide::Side::Right);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn quiet(ui: &mut egui::Ui, u: Units, face: &str) -> bool {
    let galley = ui.painter().layout_job(kit::spaced_job(face, mono_bold(u.size(15.0)), Color32::PLACEHOLDER, 0.06));
    let size = vec2(galley.size().x + u.len(40.0), u.len(44.0));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, face));
    let color = if response.hovered() { kit::accent() } else { kit::pal::text() };
    let line = if response.hovered() { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(rect, u.len(12.0), Stroke::new(1.0, line), StrokeKind::Inside);
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A lone main button under a card's words.
fn only(ui: &mut egui::Ui, u: Units, face: &str) -> bool {
    ui.add_space(u.len(22.0));
    go(ui, u, face)
}

/// Side by side and centred: the two keys of a question.
fn pair(ui: &mut egui::Ui, u: Units, yes: &str, no: &str) -> Answer {
    ui.add_space(u.len(24.0));
    let wide = |face: &str, size: f32, pad: f32, ui: &egui::Ui| {
        ui.painter().layout_job(kit::spaced_job(face, mono_bold(u.size(size)), Color32::WHITE, 0.08)).size().x + u.len(pad)
    };
    let both = wide(&yes.to_uppercase(), 20.0, 76.0, ui) + wide(no, 15.0, 40.0, ui) + u.len(20.0);
    let mut answer = Answer::default();
    let side = ((ui.available_width() - both) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = u.len(20.0);
        ui.add_space(side);
        answer.go = go(ui, u, yes);
        answer.back = quiet(ui, u, no);
    });
    answer
}

/// The whole of him, standing in the card's picture; `clip` held at a moment.
fn walrus(ui: &mut egui::Ui, u: Units, clip: &str) {
    let rect = hero(ui, u);
    igloo_art::paint_walrus_move(ui.painter(), rect.center_bottom(), u.len(6.0), 0.0, clip, 0.6, false);
}

impl Bricks {
    /// The card that is due, the most pressing first.
    pub(super) fn over(&self, desk: &Desk) -> Option<Over> {
        let b = &desk.igloo.get().bricks;
        match () {
            _ if self.card.is_some() => Some(Over::Haul),
            _ if b.named > b.cheered => Some(Over::Number),
            _ if b.pages >= rules::PAGES && b.book_closed.is_none() => Some(Over::Book),
            _ if !b.walrus_bought.is_zero() => Some(Over::Bought),
            _ => match self.showing {
                Showing::Records => Some(Over::Records),
                Showing::Confirm => Some(Over::Ask),
                Showing::Memory => Some(Over::Memory),
                Showing::Village | Showing::Spring { .. } => None,
            },
        }
    }

    /// Draw `over` and act on its answer.
    pub(super) fn card_show(&mut self, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend], over: Over, scale: f32) {
        let u = Units(scale);
        match over {
            Over::Haul => self.haul_card(ctx, desk, friends, u),
            Over::Number => self.number_card(ctx, desk, u),
            Over::Book => self.book_card(ctx, desk, u),
            Over::Bought => bought_card(ctx, desk, u),
            Over::Records => self.records_card(ctx, desk, u),
            Over::Ask => self.ask_card(ctx, desk, u),
            Over::Memory => self.memory_card(ctx, desk, u),
        }
    }

    fn haul_card(&mut self, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend], u: Units) {
        let Some(card) = &self.card else { return };
        let (away, sardine, start) = (card.away, card.sardine, card.start);
        let buys = rules::buys(desk.igloo.get(), friends);
        let good_for = buys.map(|b| words::buys_words(desk.igloo.get(), b));
        let answer = sheet(ctx, u, 560.0, |ui| {
            if start {
                walrus(ui, u, "pleased");
                title(ui, u, "A little head start");
                huge(ui, u, &format!("+{}", away.gain.made.words()));
                says(ui, u, "\u{201c}And a snowman. Don\u{2019}t tell the others.\u{201d}");
                return Answer { go: only(ui, u, "Thanks"), back: false };
            }
            let rect = hero(ui, u);
            Art::Sticker(Sticker::Snowman).paint(ui.painter(), rect, Pose::default());
            title(ui, u, "While you were away");
            huge(ui, u, &format!("+{}", away.gain.made.words()));
            body(ui, u, &format!("{} of crew work", words::span(away.seconds)));
            if let Some(words) = &good_for {
                ui.label(RichText::new(words).font(text_strong(u.size(16.0))).color(kit::pal::mint()));
            }
            if !away.gain.bonus.is_zero() {
                body(ui, u, &format!("+{} daily bonus", away.gain.bonus.words()));
            }
            if sardine {
                ui.horizontal(|ui| {
                    let words = "1 sardine from the fishing hut";
                    let wide = ui.painter().layout_no_wrap(words.to_owned(), text_medium(u.size(17.0)), Color32::WHITE).size().x;
                    ui.add_space(((ui.available_width() - wide - u.len(34.0)) / 2.0).max(0.0));
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(u.len(24.0)), Sense::hover());
                    igloo_art::paint_food(ui.painter(), rect, Food::Sardine, true);
                    body(ui, u, words);
                });
            }
            Answer { go: only(ui, u, "Collect"), back: false }
        });
        if !answer.go {
            return;
        }
        self.card = None;
        if start {
            self.ice.pour(5);
        } else {
            self.ice.pour(16);
            self.cheer_all(desk);
            sounds::play(Cue::Double);
            let time = ctx.input(|i| i.time);
            self.say_own(BrickNews::Haul, desk, time);
            // Where that is bought, if the lists share a place. Not while the
            // tour has the player at the cube.
            if let Some(Buys::Enough { aim, .. } | Buys::Toward { aim, .. }) = buys.filter(|_| !kit::guide::wanted(ctx, crate::shell::tour::CUBE)) {
                self.tab = if matches!(aim, Aim::Crew(_)) { Tab::Crew } else { Tab::Village };
            }
        }
    }

    /// The purse has a new name: said once.
    fn number_card(&mut self, ctx: &egui::Context, desk: &mut Desk, u: Units) {
        let step = desk.igloo.get().bricks.named;
        let Some((_, word)) = Shells::pow10(3 * (step + 1)).name() else {
            desk.igloo.update(|s| s.bricks.cheered = s.bricks.named);
            return;
        };
        let an = if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
        if std::mem::replace(&mut self.fussed, step) != step {
            sounds::play(Cue::Double);
        }
        let answer = sheet(ctx, u, 560.0, |ui| {
            let rect = hero(ui, u);
            Art::Sticker(Sticker::Shell).paint(ui.painter(), rect, Pose::default());
            title(ui, u, &format!("You made {an} {word}"));
            ui.add_space(u.len(6.0));
            body(ui, u, &format!("1 and {} zeros. That\u{2019}s a lot of shells.", 3 * (step + 1)));
            Answer { go: only(ui, u, "Nice"), back: false }
        });
        if answer.go || answer.back {
            desk.igloo.update(|s| s.bricks.cheered = s.bricks.named);
            self.ice.pour(10);
        }
    }

    /// The ledger is full: Mr. Walrus closes it and gives it away.
    fn book_card(&mut self, ctx: &egui::Context, desk: &mut Desk, u: Units) {
        let at = self.page_of_book.min(BOOK.len() - 1);
        let (words, button) = BOOK[at];
        let last = at + 1 == BOOK.len();
        let answer = sheet(ctx, u, 560.0, |ui| {
            walrus(ui, u, if last { "pleased" } else { "idle" });
            title(ui, u, "The last page");
            ui.add_space(u.len(6.0));
            says(ui, u, &format!("\u{201c}{words}\u{201d}"));
            if last {
                let (rect, _) = ui.allocate_exact_size(vec2(u.len(72.0), u.len(56.0)), Sense::hover());
                super::paint_ledger(ui.painter(), rect);
            }
            Answer { go: only(ui, u, button), back: false }
        });
        if !answer.go {
            return;
        }
        if last {
            self.page_of_book = 0;
            desk.igloo.update(|s| s.bricks.book_closed = Some(crate::services::local_date()));
        } else {
            self.page_of_book = at + 1;
        }
    }

    fn records_card(&mut self, ctx: &egui::Context, desk: &mut Desk, u: Units) {
        let save = desk.igloo.get().bricks.clone();
        let answer = sheet(ctx, u, 760.0, |ui| {
            title(ui, u, "Records");
            if !save.globes.is_empty() {
                ui.add_space(u.len(16.0));
                records::shelf(ui, u, &save.globes);
            }
            ui.add_space(u.len(20.0));
            ui.label(RichText::new("NUMBERS REACHED").font(mono_bold(u.size(13.0))).color(kit::accent()));
            ui.add_space(u.len(8.0));
            records::numbers(ui, u, &save);
            ui.add_space(u.len(24.0));
            Answer { go: false, back: quiet(ui, u, "Close") }
        });
        if answer.go || answer.back {
            self.showing = Showing::Village;
        }
    }

    fn ask_card(&mut self, ctx: &egui::Context, desk: &mut Desk, u: Units) {
        let keep = format!("+{}% for good", rules::STAR_PERCENT * u64::from(desk.igloo.get().bricks.standing()));
        // Never with a key: whoever taps the cube with Space would melt a Winter.
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Space | egui::Key::Enter, .. })));
        let answer = sheet(ctx, u, 760.0, |ui| {
            title(ui, u, "Let spring in?");
            ui.add_space(u.len(18.0));
            ui.columns(2, |columns| {
                let goes = ["Crew and tools", "The village, except guest igloos"];
                let stays = [keep.as_str(), "Shells and Mr. Walrus\u{2019}s book", "One memory and a snow globe"];
                let lists = [("MELTS", kit::pal::coral(), &goes[..]), ("STAYS", kit::pal::mint(), &stays[..])];
                for (ui, (name, color, list)) in columns.iter_mut().zip(lists) {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.label(RichText::new(name).font(mono_bold(u.size(13.0))).color(color));
                        for words in list {
                            let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                            ui.painter().hline(rule.x_range(), rule.center().y, Stroke::new(1.0, super::parts::hair()));
                            ui.label(RichText::new(*words).font(text_medium(u.size(16.0))).color(kit::pal::text()));
                        }
                    });
                }
            });
            pair(ui, u, "Thaw", "Not yet")
        });
        if answer.back {
            self.showing = Showing::Village;
        } else if answer.go {
            self.showing = Showing::Spring { since: None, drips: 0 };
        }
    }

    /// One memory is taken along; picking it is the Thaw.
    fn memory_card(&mut self, ctx: &egui::Context, desk: &mut Desk, u: Units) {
        self.ice.thaw(1.0);
        let offers: Vec<Memory> = rules::memories(&desk.igloo.get().bricks).collect();
        let mut picked = None;
        sheet(ctx, u, 760.0, |ui| {
            title(ui, u, "Take one memory along");
            ui.add_space(u.len(20.0));
            ui.columns(offers.len().max(1), |columns| {
                for (ui, memory) in columns.iter_mut().zip(&offers) {
                    if pick(ui, u, *memory) {
                        picked = Some(*memory);
                    }
                }
            });
            Answer::default()
        });
        let Some(memory) = picked else { return };
        let day = desk.settings.get().buddy.days;
        if desk.igloo.update(|s| rules::thaw(s, memory, day)).is_some() {
            self.ice.thaw(0.0);
            self.ice.clear();
            self.ice.pour(8);
            sounds::play(Cue::Build);
            let time = ctx.input(|i| i.time);
            self.say_own(BrickNews::Thaw, desk, time);
            self.tab = Tab::Crew;
        }
        self.showing = Showing::Village;
    }
}

fn bought_card(ctx: &egui::Context, desk: &mut Desk, u: Units) {
    let bought = desk.igloo.get().bricks.walrus_bought;
    let answer = sheet(ctx, u, 560.0, |ui| {
        walrus(ui, u, "idle");
        body(ui, u, &format!("Mr. Walrus bought all your bricks: {}.", bought.count()));
        ui.add_space(u.len(22.0));
        Answer { go: false, back: quiet(ui, u, "Close") }
    });
    if answer.go || answer.back {
        desk.igloo.update(|s| s.bricks.walrus_bought = Shells::ZERO);
    }
}

fn pick(ui: &mut egui::Ui, u: Units, memory: Memory) -> bool {
    let what = match memory {
        Memory::EarlyRisers => "Five more snowmen at the start of every Winter",
        Memory::LongNights => "The crew works two hours longer while you\u{2019}re away",
        Memory::WarmMittens => "Taps cut twice as much",
    };
    let wide = ui.available_width();
    let mut job = kit::spaced_job(what, text_medium(u.size(15.0)), kit::pal::text_body(), 0.0);
    (job.wrap.max_width, job.wrap.max_rows) = (wide - u.len(24.0), 3);
    job.halign = egui::Align::Center;
    let about = ui.painter().layout_job(job);
    let tall = u.len(20.0 + 104.0 + 14.0 + 24.0 + 7.0 + 20.0) + about.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(wide, tall.max(u.len(230.0))), Sense::click());
    let spoken = format!("{}. {}", memory.label(), memory.about());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, u.len(16.0), kit::look().selected);
    }
    let picture = Rect::from_min_size(rect.min + vec2(0.0, u.len(20.0)), vec2(wide, u.len(104.0)));
    Art::of_memory(memory).paint(painter, picture, Pose::default());
    let name = picture.bottom() + u.len(26.0);
    painter.text(pos2(rect.center().x, name), Align2::CENTER_CENTER, memory.label(), text_strong(u.size(18.0)), kit::pal::warm_white());
    painter.galley(pos2(rect.center().x, name + u.len(19.0)), about, kit::pal::text_body());
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
