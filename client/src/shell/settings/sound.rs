//! The Sound section, as Thomas approved it (approved/sound-settings-page): all
//! of Banada in one long bar, then a slider and a mute for each kind of sound,
//! then the switches.

use banada_ui::{
    self as kit, notch, pieces::{self, Size},
    text, text_strong,
    tip::Tip as _,
};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Vec2};

use super::{
    draw::{self, Desk},
    options::{Id, Opt},
    Tab,
};
use crate::{
    services::{
        brick_sounds, card_sounds, clicks, place_sounds,
        settings::SettingsStore,
        voices,
        volumes::Kind,
    },
    shell::{buddy, sound_panel},
};

/// What is measured in the sketch's pixels, which was drawn at 1366 x 768.
pub(super) fn by(size: Size) -> f32 {
    size.px(1.28)
}

/// The names, the slider under them and the mute at the right of both.
const HIGH: f32 = 80.0;
/// How long a sound that goes on is heard after its slider was moved.
const TRY_SECS: f64 = 5.0;

pub(super) fn page(ui: &mut egui::Ui, size: Size, desk: &mut Desk, list: &[Opt]) {
    let by = by(size);
    let mine = || list.iter().filter(|o| o.tab == Tab::Sound);
    pieces::label(ui, size, "All of Banada");
    ui.add_space(12.0 * by);
    sound_panel::lying(ui, by, desk.cx.settings);
    ui.add_space(22.0 * by);
    pieces::rule(ui);
    ui.add_space(10.0 * by);

    let kinds: Vec<(Kind, &str)> = mine().filter_map(|o| if let Id::SoundOf(kind) = o.id { Some((kind, o.tip.as_str())) } else { None }).collect();
    // With all of it muted the rest steps back.
    let quiet = desk.cx.settings.get().app_muted;
    ui.scope(|ui| {
        if quiet {
            ui.multiply_opacity(0.45);
        }
        beside(ui, size, &kinds, |ui, &(what, tip)| kind(ui, size, desk.cx.settings, what, tip));
    });
    ui.add_space(12.0 * by);

    let more: Vec<&Opt> = mine().filter(|o| o.group == "More").collect();
    if more.is_empty() {
        return;
    }
    pieces::rule(ui);
    ui.add_space(14.0 * by);
    pieces::label(ui, size, "More");
    ui.add_space(4.0 * by);
    // Across, then down.
    let (left, right): (Vec<_>, Vec<_>) = more.iter().enumerate().partition(|(i, _)| i % 2 == 0);
    let down: Vec<&Opt> = left.into_iter().chain(right).map(|(_, o)| *o).collect();
    beside(ui, size, &down, |ui, o| draw::sound_switch(ui, size, desk, o));
}

/// Two columns, the first half down the left; or one, where it is narrow.
fn beside<T>(ui: &mut egui::Ui, size: Size, all: &[T], mut each: impl FnMut(&mut egui::Ui, &T)) {
    let gap = 56.0 * by(size);
    let columns = if size.narrow() { 1 } else { 2 };
    let wide = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
    let start = ui.cursor().min;
    let mut foot = start.y;
    for (i, half) in all.chunks(all.len().div_ceil(columns).max(1)).enumerate() {
        let place = Rect::from_min_size(pos2(start.x + (wide + gap) * i as f32, start.y), vec2(wide, 0.0));
        let mut column = ui.new_child(egui::UiBuilder::new().id_salt(("column", i)).max_rect(place).layout(egui::Layout::top_down(egui::Align::Min)));
        column.spacing_mut().item_spacing.y = 0.0;
        half.iter().for_each(|one| each(&mut column, one));
        foot = foot.max(column.min_rect().bottom());
    }
    ui.allocate_rect(Rect::from_min_max(start, pos2(start.x + ui.available_width(), foot)), Sense::hover());
}

/// One kind of sound: its slider and its mute.
pub(super) fn kind(ui: &mut egui::Ui, size: Size, settings: &mut SettingsStore, kind: Kind, tip: &str) {
    ui.push_id(kind.name(), |ui| row(ui, size, settings, kind, tip));
}

fn row(ui: &mut egui::Ui, size: Size, settings: &mut SettingsStore, kind: Kind, tip: &str) {
    let by = by(size);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH * by), Sense::hover());
    let muted = settings.get().muted(kind);
    let mute = sound_panel::MUTE * by;
    let key = Rect::from_center_size(pos2(rect.right() - mute / 2.0, rect.center().y), Vec2::splat(mute));
    let long = key.left() - 20.0 * by - rect.left();

    // The name, and for Windows' own why there is no slider.
    let painter = ui.painter();
    let name = painter.layout_no_wrap(kind.name().to_owned(), size.font(text_strong, 19.0), kit::pal::text());
    let words = (kind == Kind::Popups).then(|| painter.layout_no_wrap("As loud as Windows plays them".to_owned(), size.font(text, 16.0), kit::pal::muted()));
    let middle = rect.top() + if words.is_some() { 30.0 } else { 18.0 } * by;
    let at = Rect::from_min_size(pos2(rect.left(), middle - name.size().y / 2.0), name.size());
    if let Some(words) = words {
        painter.galley(pos2(rect.left(), middle + 20.0 * by - words.size().y / 2.0), words, kit::pal::muted());
    }
    painter.galley(at.min, name, kit::pal::text());
    ui.interact(at, ui.scope_id().with("name"), Sense::hover()).tip(tip);

    if kind != Kind::Popups {
        let was = usize::from(settings.get().notch(kind)).min(card_sounds::NOTCHES - 1);
        let mut now = was;
        let line = Rect::from_min_size(pos2(rect.left(), rect.top() + 28.0 * by), vec2(long, 44.0 * by));
        // The middle, where every sound is as loud as it was mixed.
        let usual = notch::notch_x_scaled(line.left(), long, f32::from(card_sounds::USUAL_NOTCH), card_sounds::NOTCHES, by);
        let mark = Rect::from_center_size(pos2(usual, line.top() + 42.0 * by), vec2(2.0, 6.0 * by));
        ui.painter().rect_filled(mark, 1.0, kit::look().line);
        let mut there = ui.new_child(egui::UiBuilder::new().max_rect(line));
        let moves = kit::smooth::watched(ui.ctx());
        let slider = notch::slider_of_many(&mut there, kind.name(), long, &mut now, card_sounds::NOTCHES, moves, by, !muted);
        // Also where it stood already: a touch of it is meant to be heard.
        if now != was || (muted && (slider.clicked() || slider.dragged())) {
            settings.update(|s| s.set_notch(kind, now as u8));
            ui.ctx().request_repaint();
        }
        if slider.clicked() || slider.drag_stopped() || (now != was && !slider.dragged()) {
            sample(ui.ctx(), settings, kind);
        }
    }
    if sound_panel::mute_key(ui, key, by, &format!("Mute {}", kind.name()), muted) {
        settings.update(|s| s.set_muted(kind, !muted));
        if muted {
            sample(ui.ctx(), settings, kind);
        } else {
            // What was being tried ends with it.
            ui.ctx().data_mut(|d| d.remove::<(Kind, f64)>(tried()));
        }
    }
}

fn tried() -> egui::Id {
    egui::Id::unique("sound-tried")
}

/// Music or fire that plays for a moment, wherever it otherwise wouldn't, so
/// that a slider just moved can be heard.
pub(in crate::shell) fn trying(ctx: &egui::Context) -> Option<Kind> {
    let (kind, until) = ctx.data(|d| d.get_temp::<(Kind, f64)>(tried()))?;
    let left = until - ctx.input(|i| i.time);
    if left > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        return Some(kind);
    }
    ctx.data_mut(|d| d.remove::<(Kind, f64)>(tried()));
    None
}

/// Let the kind be heard as loud as it now is.
fn sample(ctx: &egui::Context, settings: &SettingsStore, kind: Kind) {
    let now = ctx.input(|i| i.time);
    match kind {
        Kind::Fire if !place_sounds::has_room() => place_sounds::sample(),
        Kind::Music | Kind::Fire => {
            ctx.data_mut(|d| d.insert_temp(tried(), (kind, now + TRY_SECS)));
        }
        Kind::Voices => {
            let dressed = buddy::of(settings.get());
            voices::sample(voices::mine(&dressed.buddy, dressed.stage, settings.get().buddy.voice), now);
        }
        Kind::Cards => card_sounds::play(card_sounds::Cue::Deal, now),
        Kind::Chips => card_sounds::play(card_sounds::Cue::Bet, now),
        Kind::Games => brick_sounds::play(brick_sounds::Cue::Tap(2)),
        Kind::Buttons => clicks::sample(),
        Kind::Popups => {}
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};

    use super::*;
    use crate::services::{card_sounds::USUAL_NOTCH, settings::Settings};

    /// The kinds alone, at the size of a 1366 x 768 window. What is pressed
    /// there is told by its name to screen readers.
    struct Rig {
        ctx: Context,
        settings: SettingsStore,
        time: f64,
    }

    impl Rig {
        fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
            self.time += 0.1;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 730.0))), time: Some(self.time), focused: true, events, ..Default::default() };
            let mut out = self.ctx.run_ui(input, |ui| {
                let size = Size::at(ui);
                beside(ui, size, &Kind::ALL, |ui, &what| kind(ui, size, &mut self.settings, what, ""));
            });
            out.textures_delta.clear();
            let nodes = out.platform_output.accesskit_update.unwrap().nodes;
            let place = |b: egui::accesskit::Rect| Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32));
            nodes.into_iter().filter_map(|(_, n)| Some((n.label()?.to_owned(), place(n.bounds()?)))).collect()
        }

        fn click(&mut self, name: &str, along: f32) {
            let rect = self.frame(vec![]).into_iter().find(|n| n.0 == name).unwrap_or_else(|| panic!("no {name}")).1;
            let pos = pos2(rect.left() + rect.width() * along, rect.center().y);
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            for event in [Event::PointerMoved(pos), button(true), button(false)] {
                self.frame(vec![event]);
            }
        }
    }

    #[test]
    fn every_kind_has_its_slider_and_its_mute() {
        let ctx = Context::default();
        kit::setup(&ctx);
        ctx.enable_accesskit();
        let mut rig = Rig { ctx, settings: SettingsStore::open(None).0, time: 1.0 };
        let kinds = |s: &Settings| Kind::ALL.map(|k| s.heard(k));
        let mut want = [Some(USUAL_NOTCH); 8];
        assert_eq!(kinds(rig.settings.get()), want);
        for (i, kind) in Kind::ALL.into_iter().enumerate() {
            let mute = format!("Mute {}", kind.name());
            rig.click(&mute, 0.5);
            want[i] = None;
            assert_eq!(kinds(rig.settings.get()), want, "{mute}");
            if kind == Kind::Popups {
                rig.click(&mute, 0.5);
                want[i] = Some(USUAL_NOTCH);
            } else {
                // Moving the slider is heard again.
                rig.click(kind.name(), 0.98);
                want[i] = Some(4);
            }
            assert_eq!(kinds(rig.settings.get()), want, "{kind:?}");
        }
        // One arrow moves the one with the focus, not all of them.
        let arrow = Event::Key { key: egui::Key::ArrowLeft, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        rig.click("Cards", 0.98);
        rig.frame(vec![arrow]);
        want[2] = Some(3);
        assert_eq!(kinds(rig.settings.get()), want);
    }
}
