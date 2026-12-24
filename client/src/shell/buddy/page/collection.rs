//! The Collection tab: trophies and keepsakes on their shelves, the hats, and
//! the achievements, nearest first.

use banada_core::buddy::{Feat, Moment, Stage};
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed, Hat},
    fit::{Arrangement, Fit, Sheet},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align, CursorIcon, Rect, Sense};

use super::{
    super::{feats_shown, hats_shown},
    super::{growth, *},
    alone, day_words, heading,
    shelves::{self, Art, Thing},
    Me, TABS_Y, TABS_Y_SMALL,
};
use crate::shell::{games::room::shelf as trophies, wrapped::Shelf, Nav};

/// The trophies as things on a shelf, newest first.
fn trophy_things(holds: &[String]) -> Vec<Thing> {
    holds
        .iter()
        .filter_map(|word| {
            let (name, under) = trophies::named(word)?;
            Some(Thing {
                art: Art::Trophy(word.clone()),
                name: name.to_owned(),
                under: under.to_owned(),
                words: format!("{name}: {under}"),
                goes: None,
            })
        })
        .collect()
}

/// Everything kept: the year's stamp and cards, what its moments left, Mr.
/// Walrus's ledger, what the group raised and the snow globes.
fn keepsakes(me: &Me, shelf: Shelf) -> Vec<Thing> {
    let thing = |art, name: &str, under: String, words: String| Thing {
        art,
        name: name.to_owned(),
        under,
        words,
        goes: None,
    };
    let mut things = Vec::new();
    if shelf.founding {
        let words = "Founding friend, winter 2026: for everyone who was here before 2027.";
        things.push(thing(
            Art::Stamp,
            "Founding friend",
            "Winter 2026".into(),
            words.into(),
        ));
    }
    if shelf.winter {
        let mut winter = thing(
            Art::Year(2026),
            "The First Winter",
            "Open it again".into(),
            "The First Winter".into(),
        );
        winter.goes = Some(Nav::Keepsake);
        things.push(winter);
    }
    if let Some((year, days)) = shelf.running {
        let words = format!(
            "Still being written: {} so far",
            kit::plural(days as usize, "day")
        );
        things.push(thing(
            Art::Year(year),
            "Still being written",
            format!("{} so far", kit::plural(days as usize, "day")),
            words,
        ));
    }
    for moment in Moment::reached(me.save.days, growth::total(&me.save)) {
        let day = me
            .save
            .memories
            .moments
            .iter()
            .find(|m| m.kind == "moment" && m.detail == moment.word())
            .and_then(|m| day_words(&m.day));
        let words = day.as_ref().map_or_else(
            || moment.label().to_owned(),
            |day| format!("{}, {day}", moment.label()),
        );
        things.push(thing(
            Art::Moment(moment, me.dressed),
            moment.label(),
            day.unwrap_or_default(),
            words,
        ));
    }
    let bricks = &me.igloo.bricks;
    if let Some(day) = &bricks.book_closed {
        let day = day_words(day).unwrap_or_default();
        things.push(thing(
            Art::Ledger,
            "Mr. Walrus's ledger",
            day.clone(),
            format!("Mr. Walrus's ledger, {day}"),
        ));
    }
    let glow = art::glow_color(me.dressed.buddy.glow);
    for goal in &me.igloo.village.keepsakes {
        things.push(thing(
            Art::Goal(*goal, glow),
            goal.label(),
            "Built together".into(),
            format!("You helped raise {}.", goal.label()),
        ));
    }
    for globe in bricks.globes.iter().rev() {
        let landmarks = kit::plural(globe.landmarks as usize, "landmark");
        let with = if globe.friends.is_empty() {
            String::new()
        } else {
            format!(", with {}", globe.friends.join(", "))
        };
        let words = format!("Winter {}: {landmarks}{with}", globe.night);
        let under = if globe.friends.is_empty() {
            landmarks
        } else {
            format!("With {}", globe.friends.join(" and "))
        };
        let mut one = thing(Art::Globe, &format!("Winter {}", globe.night), under, words);
        one.goes = Some(Nav::Go(Page::Bricks));
        things.push(one);
    }
    things
}

/// A hat, as far as it has been won.
#[derive(PartialEq, Debug)]
enum HatState {
    Worn,
    /// Earned, and it can put it on.
    Earned,
    /// Earned, but it is still too small for hats.
    TooSmall,
    Locked,
}

fn hat_state(hat: Hat, save: &BuddySave, dressed: &Dressed) -> HatState {
    match () {
        _ if dressed.hat == Some(hat) => HatState::Worn,
        _ if !save.hats.contains(&hat) => HatState::Locked,
        _ if dressed.stage > Stage::Hatchling => HatState::Earned,
        _ => HatState::TooSmall,
    }
}

/// One hat's card filling `rect` (units). True when it is to be put on or
/// taken off.
fn hat_card(ui: &mut egui::Ui, fit: Fit, rect: Rect, hat: Hat, me: &Me) -> bool {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let state = hat_state(hat, &me.save, &me.dressed);
    let at = fit.rect(x, y, w, h);
    let can = matches!(state, HatState::Worn | HatState::Earned);
    let response = ui.interact(
        at,
        ui.scope_id().with(("hat", hat.word())),
        if can { Sense::click() } else { Sense::hover() },
    );
    let painter = ui.painter().clone();
    let mint = kit::pal::mint();
    let line = match state {
        HatState::Worn => mint,
        HatState::Earned | HatState::TooSmall => kit::accent(),
        HatState::Locked => kit::look().line,
    };
    let worn = state == HatState::Worn;
    fit.card(
        &painter,
        at,
        20.0,
        if worn { 2.5 } else { 1.5 },
        line,
        if worn {
            1.0
        } else if can && response.hovered() {
            0.5
        } else {
            0.0
        },
    );

    // What the card says of it, on as many lines as it takes to be read.
    let count = growth::progress_with_visits(hat.feat(), &me.save, me.igloo)
        .filter(|_| state == HatState::Locked);
    let (note, color) = match state {
        HatState::Worn => ("Wearing it", mint),
        HatState::Earned => ("Put it on", kit::accent()),
        HatState::TooSmall => ("Earned \u{b7} fits once it's grown", kit::accent()),
        HatState::Locked => (hat.todo(), kit::pal::muted()),
    };
    let so_far = count.map(|(have, need)| format!(" {have} of {need}"));
    let font = egui::FontId::new(fit.size(16.0).max(9.0), text(1.0).family);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = fit.len(w - 16.0);
    job.halign = egui::Align::Center;
    job.append(note, 0.0, egui::TextFormat::simple(font.clone(), color));
    if let Some(so_far) = &so_far {
        job.append(
            so_far,
            0.0,
            egui::TextFormat::simple(font.clone(), kit::pal::amber()),
        );
    }
    let said = painter.layout_job(job);
    // Lines beyond the first push the name and the picture up.
    let more = (said.size().y - said.rows.first().map_or(0.0, |r| r.height())) / fit.k;

    let middle = x + w / 2.0;
    let room = h - 118.0 - more;
    if worn {
        let dressed = me.dressed;
        let size = fit.len((h - 126.0 - more).min(w * 0.8));
        alone(
            &painter,
            &dressed,
            fit.pos(middle, y + 18.0 + room - 8.0),
            size,
            Default::default(),
        );
    } else {
        // As wide as the card lets it be: most hats are wider than tall.
        let place = Rect::from_center_size(
            fit.pos(middle, y + 18.0 + room / 2.0),
            fit.vec(w * 0.8, h - 126.0 - more),
        );
        art::paint_hat(&painter, place, hat, state != HatState::Locked);
    }
    let name = if state == HatState::Locked {
        kit::pal::text_body()
    } else {
        kit::pal::text()
    };
    fit.words(
        &painter,
        middle,
        y + h - 85.0 - more,
        Align::Center,
        text_strong,
        21.0,
        0.0,
        name,
        w - 16.0,
        hat.label(),
    );
    let line = said.rows.first().map_or(0.0, |r| r.height());
    painter.galley(
        pos2(
            fit.pos(middle, 0.0).x,
            fit.pos(0.0, y + h - 56.0 - more).y - line / 2.0,
        ),
        said,
        color,
    );
    let words = format!("{}: {note}{}", hat.label(), so_far.unwrap_or_default());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, can, worn, &words));
    let response = response.on_hover_text(hat.how());
    can && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The achievements in the order shown: earned, then the nearest.
fn nearest_first(me: &Me) -> Vec<(Feat, f32)> {
    let mut all: Vec<(Feat, f32)> = feats_shown(&me.save.feats)
        .map(|feat| {
            let near = if me.save.feats.contains(&feat) {
                1.0
            } else {
                // Not yet given is not yet done, however far the count is.
                growth::progress_with_visits(feat, &me.save, me.igloo)
                    .map_or(0.0, |(have, need)| (have as f32 / need as f32).min(0.99))
            };
            (feat, near)
        })
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all
}

fn achievement(ui: &mut egui::Ui, fit: Fit, rect: Rect, feat: Feat, near: f32, me: &Me) {
    let (x, y, w, h) = (rect.left(), rect.top(), rect.width(), rect.height());
    let earned = near >= 1.0;
    let painter = ui.painter().clone();
    let at = fit.rect(x, y, w, h);
    let amber = kit::pal::amber();
    fit.card(
        &painter,
        at,
        18.0,
        1.5,
        if earned { amber } else { kit::look().line },
        if earned { 0.45 } else { 0.0 },
    );
    let icon = Rect::from_center_size(
        fit.pos(x + 45.0, y + h / 2.0),
        fit.vec(62.0, (h - 20.0).min(66.0)),
    );
    art::paint_feat(&painter, icon, feat, near);
    let tx = x + 90.0;
    let room = w - 90.0 - 12.0;
    let bar = !earned && near > 0.0;
    // How it is won wraps where one line would be too small to read.
    let font = egui::FontId::new(fit.size(16.0).max(9.0), text(1.0).family);
    let how = painter.layout(
        feat.short().to_owned(),
        font,
        kit::pal::muted(),
        fit.len(room),
    );
    let lines = how.size().y / fit.k;
    // A long name in a narrow card takes a second line too.
    let more = fit.second_line(&painter, text_strong, 19.0, room, feat.label());
    let tall = 26.0 + more + lines + if bar { 12.0 } else { 0.0 };
    let from = y + (h - tall) / 2.0;
    let name = if earned { amber } else { kit::pal::text() };
    fit.two_lines(
        &painter,
        tx,
        from + 12.0,
        Align::Min,
        text_strong,
        19.0,
        name,
        room,
        feat.label(),
    );
    painter.galley(fit.pos(tx, from + 26.0 + more), how, kit::pal::muted());
    if bar {
        fit.progress(
            &painter,
            fit.rect(tx, from + tall - 4.0, room, 4.0),
            near,
            kit::accent(),
        );
    }
    let response = ui.interact(
        at,
        ui.scope_id().with(("feat", feat.word())),
        Sense::hover(),
    );
    let said = format!(
        "{}: {}",
        feat.label(),
        if earned { "earned" } else { feat.short() }
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    let hint = match (
        growth::progress_with_visits(feat, &me.save, me.igloo),
        Hat::of(feat),
    ) {
        (Some((have, need)), _) if !earned => format!("{have} of {need}"),
        (_, Some(hat)) => format!("Comes with a hat: {}", hat.label().to_lowercase()),
        _ => return,
    };
    response.on_hover_text(hint);
}

/// Returns what was chosen and how far down the page reaches, in units.
pub(super) fn show(
    buddy: &BuddyUi,
    ui: &mut egui::Ui,
    sheet: &Sheet,
    me: &Me,
    settings: &mut SettingsStore,
    shelf: Shelf,
) -> (Option<Nav>, f32) {
    let fit = sheet.fit;
    let (width, height) = (sheet.size.x, sheet.size.y);
    let small = sheet.arrangement == Arrangement::Small;
    let painter = ui.painter().clone();
    let tabs = if small { TABS_Y_SMALL } else { TABS_Y };
    let said = format!("Everything {} has won, worn and been given.", me.save.name);
    // Beside the tabs where there is room, else under them.
    let beside = width >= 1100.0;
    let (sx, sy) = if beside {
        (if small { 552.0 } else { 612.0 }, tabs + 24.0)
    } else {
        (0.0, tabs + 72.0)
    };
    fit.words(
        &painter,
        sx,
        sy,
        Align::Min,
        text,
        20.0,
        0.0,
        kit::pal::muted(),
        width - sx,
        &said,
    );
    let top = tabs + if beside { 92.0 } else { 120.0 };
    // A tall window gives the hats and achievements more room.
    let spare = (height - kit::fit::SHEET.y).max(0.0);

    // Trophies and keepsakes, side by side or one under the other.
    let won = trophy_things(&buddy.talk.holds);
    let kept = keepsakes(me, shelf);
    // With nothing on either yet, they leave the room to the rest.
    let low = small || (won.is_empty() && kept.is_empty());
    // The shelves share the width by what stands on them.
    let share = won.len() as f32 / (won.len() + kept.len()).max(1) as f32;
    let trophy_width = if small {
        width
    } else {
        (width - 60.0) * share.clamp(0.4, 0.62)
    };
    let (kx, ky, kw) = if small {
        (
            0.0,
            top + 40.0 + shelves::height(width, won.len(), true) + 54.0,
            width,
        )
    } else {
        (trophy_width + 60.0, top, width - trophy_width - 60.0)
    };
    heading(ui, fit, 0.0, top + 10.0, kit::accent(), "Trophies");
    if let Some(next) = trophies::next_to_win(&buddy.talk.holds).filter(|_| trophy_width >= 700.0) {
        fit.label(
            &painter,
            trophy_width,
            top + 10.0,
            Align::Max,
            16.0,
            kit::pal::muted(),
            &format!("Next: {next}"),
        );
    }
    heading(ui, fit, kx, ky + 10.0, kit::accent(), "Keepsakes");
    // Deeper where the words under a thing need it.
    let won_spill = shelves::spill(ui, fit, trophy_width, &won);
    let kept_spill = shelves::spill(ui, fit, kw, &kept);
    let ky = if small { ky + won_spill } else { ky };
    let deep = |width, count, spill| {
        shelves::height(width, count, low) + shelves::split(width, count).1 as f32 * spill
    };
    let shelf_height = deep(trophy_width, won.len(), won_spill).max(if small {
        0.0
    } else {
        deep(kw, kept.len(), kept_spill)
    });
    let mut nav = shelves::show(
        ui,
        fit,
        0.0,
        top + 40.0,
        trophy_width,
        kit::pal::amber(),
        won,
        "Win a game with friends and it stands here.",
        low,
    );
    let kept_count = kept.len();
    let chosen = shelves::show(
        ui,
        fit,
        kx,
        ky + 40.0,
        kw,
        kit::pal::violet(),
        kept,
        "What you are given and build together is kept here.",
        low,
    );
    nav = chosen.or(nav);
    let mut y = if small {
        ky + 40.0
            + shelves::height(kw, kept_count, true)
            + shelves::split(kw, kept_count).1 as f32 * kept_spill
            + 54.0
    } else {
        top + 40.0 + shelf_height + 50.0
    };

    // Hats.
    heading(ui, fit, 0.0, y + 10.0, kit::accent(), "Hats");
    let hats: Vec<Hat> = hats_shown(&me.save.hats).collect();
    let owned = Hat::ALL.iter().filter(|h| me.save.hats.contains(h)).count();
    fit.label(
        &painter,
        width,
        y + 10.0,
        Align::Max,
        16.0,
        kit::pal::muted(),
        &format!("{owned} of {}", hats.len()),
    );
    y += 38.0;
    let fits = ((width + 18.0) / 218.0) as usize;
    let columns = if fits >= hats.len() {
        hats.len()
    } else {
        fits.clamp(2, 4)
    };
    let each = (width - 18.0 * (columns - 1) as f32) / columns as f32;
    let tall = 250.0 + (spare * 0.2).min(90.0);
    let mut swap = None;
    for (i, &hat) in hats.iter().enumerate() {
        let at = pos2(
            (i % columns) as f32 * (each + 18.0),
            y + (i / columns) as f32 * (tall + 18.0),
        );
        if hat_card(ui, fit, Rect::from_min_size(at, vec2(each, tall)), hat, me) {
            swap = Some(hat);
        }
    }
    if let Some(hat) = swap {
        crate::shell::games::swap_hat(settings, hat);
        ui.ctx().request_repaint();
    }
    y += hats.len().div_ceil(columns) as f32 * (tall + 18.0) + 26.0;

    // Achievements.
    heading(ui, fit, 0.0, y + 10.0, kit::accent(), "Achievements");
    let all = feats_shown(&me.save.feats).count();
    let of = format!("{} of {all} won", me.save.feats.len());
    fit.label(
        &painter,
        width,
        y + 10.0,
        Align::Max,
        16.0,
        kit::pal::amber(),
        &of,
    );
    y += 38.0;
    let columns = if small {
        ((width / 300.0) as usize).clamp(2, 4)
    } else {
        6
    };
    let rows = all.div_ceil(columns);
    let each = (width - 18.0 * (columns - 1) as f32) / columns as f32;
    let room = height - 26.0 - y - (rows - 1) as f32 * 14.0;
    let tall = (room / rows as f32).clamp(96.0, 230.0);
    for (i, (feat, near)) in nearest_first(me).into_iter().enumerate() {
        let at = pos2(
            (i % columns) as f32 * (each + 18.0),
            y + (i / columns) as f32 * (tall + 14.0),
        );
        achievement(
            ui,
            fit,
            Rect::from_min_size(at, vec2(each, tall)),
            feat,
            near,
            me,
        );
    }
    (nav, y + rows as f32 * (tall + 14.0) - 14.0)
}
