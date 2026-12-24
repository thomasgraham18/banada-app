//! Home with a buddy: the village fills the page, with the news, and the
//! sign on it, and everything larger below, by scrolling.

use banada_ui::{self as kit, scene::Layout, space};
use eframe::egui::{self, pos2, vec2, CursorIcon, Rect, Sense};

use super::{below, greeting, news, sign, Do, Home, Section};
use crate::shell::{buddy, hosts, page_frame, sign_in, Nav};

/// The chevron that says there is more below.
const MORE: egui::Vec2 = vec2(40.0, 24.0);
/// About the Arrange button's size.
const ARRANGE: egui::Vec2 = vec2(96.0, 30.0);
/// Wide and high enough for more lines of news.
const BIG: (f32, f32) = (1600.0, 900.0);
/// This much of what is below in view, and it needs no arrow.
const SEEN: f32 = 120.0;

/// `beside`: the signpost's width, which the village goes on behind.
pub(super) fn show(ui: &mut egui::Ui, beside: f32, home: &mut Home) -> Option<Nav> {
    let mut nav = None;
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            let panel = ui.available_size();
            // No bar over the picture: the arrow at the foot of the village says
            // there is more, and goes there.
            let mut page = egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .id_salt("home")
                .auto_shrink([false, false]);
            // Arrange keeps the whole village in view, and Done with it.
            if home.buddy.arranging.is_some() {
                page = page.vertical_scroll_offset(0.0);
            }
            page.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // The first screen is the village, exactly; a very tall one has
                // room under it for the start of the rest. What is placed on it
                // doesn't move what comes below.
                let screen = Rect::from_min_size(ui.cursor().min, panel);
                let plots = buddy::village::plots(home.cx.settings, home.friends);
                let layout = Layout::at_comfort(screen, plots.count, kit::fit::comfort(ui.ctx()))
                    .going_on(beside);
                let (first, _) = ui.allocate_exact_size(layout.scene.size(), Sense::hover());
                let mut over = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("home-village")
                        .max_rect(first),
                );
                let seen = over.clip_rect();
                over.set_clip_rect(Rect::from_min_max(seen.min - vec2(beside, 0.0), seen.max));
                let top = first_screen(&mut over, home, &plots, &layout);
                nav = top.nav;
                // Nothing below can be reached while arranging.
                if home.buddy.arranging.is_some() {
                    return;
                }
                if let Some(go) = below_the_village(ui, home, first, top.rest, top.scroll) {
                    nav = Some(go);
                }
            });
        });
    nav
}

/// What the first screen leaves for the rest of the page.
struct Top {
    nav: Option<Nav>,
    /// The news there was no room for.
    rest: Vec<news::Line>,
    /// The part asked for.
    scroll: Option<Section>,
}

fn first_screen(
    ui: &mut egui::Ui,
    home: &mut Home,
    plots: &buddy::village::order::Plots,
    layout: &Layout,
) -> Top {
    let mut nav = None;
    let owner = home.content.owner().unwrap_or("the owner").to_owned();
    let seen = buddy::village::Seen {
        igloo: home.igloo,
        owner: &owner,
        friends: home.friends,
        stall: home.stall,
        song: home.song.clone(),
        playing: home.playing,
        burst: home.burst.clone(),
    };
    if let Some(go) =
        buddy::village::show(ui, home.buddy, home.cx.settings, &seen, plots, layout, None)
    {
        nav = Some(go);
    }

    let mut asked = None;
    let mut rest = Vec::new();
    if home.buddy.arranging.is_some() {
        arranging_words(ui, home, layout);
    } else {
        let (shown, other) = greeting_and_sign(ui, home, layout, &seen);
        rest = other;
        asked = shown;
        if !crate::games::yard::owned(home.igloo, &crate::shell::games::stall_on_hand(home.stall))
            .is_empty()
        {
            arrange_button(ui, home, layout);
        }
        // There is more below, until it is seen: the page has been scrolled to
        // it, or is tall enough.
        let seen = layout.area.bottom() - layout.scene.bottom() > SEEN;
        if !seen
            && layout.scene.top() >= ui.clip_rect().top() - 1.0
            && more_below(ui, layout.clear_at_foot(MORE.x, 16.0))
        {
            asked = Some(Do::Below(Section::More));
        }
    }

    let scroll = match asked {
        Some(Do::Nav(go)) => {
            nav = Some(go);
            None
        }
        Some(Do::Below(section)) => Some(section),
        None => None,
    };
    Top { nav, rest, scroll }
}

/// The greeting and the news at the top left, and the sign at the top right.
/// Returns what was asked for, and the news there was no room for.
fn greeting_and_sign(
    ui: &mut egui::Ui,
    home: &mut Home,
    layout: &Layout,
    seen: &buddy::village::Seen,
) -> (Option<Do>, Vec<news::Line>) {
    let friends = home.friends.others();
    let settings = home.cx.settings.get();
    let name = settings.buddy.name.clone();
    let me = buddy::key(settings);
    let sign_in = sign_in::offered(settings) && settings.account.is_none();
    let made = home.haul.map(|made| made.long());
    let ruling = home.buddy.talk.home.as_ref().map(|r| r.words.clone());
    let updates: Vec<_> = home
        .features
        .iter()
        .enumerate()
        .flat_map(|(i, f)| f.updates().into_iter().map(move |u| (i, u)))
        .collect();
    // What an update being fetched says already isn't said twice.
    let fetching = |i: usize| updates.iter().any(|(of, u)| *of == i && u.busy.is_some());
    let work = home
        .features
        .iter()
        .enumerate()
        .filter(|(i, _)| !fetching(*i))
        .filter_map(|(i, f)| Some((i, f.news()?)))
        .collect();
    let facts = news::Facts {
        here: friends.iter().filter(|f| f.here).count(),
        friends: friends.len(),
        welcome: home.buddy.welcome.then_some(name.as_str()),
        parcel: home.parcel.is_some(),
        updates,
        work,
        // A pretend friend has no Disk space page.
        pc: settings
            .pc_watch
            .line()
            .map(|(words, space)| (words, space && !crate::services::pretend::on())),
        jams: hosts(friends)
            .into_iter()
            .map(|(_, who, link)| (who, link))
            .collect(),
        hosting: home.hosting,
        haul: made,
        new_games: home.new_games.as_deref(),
        ruling: ruling.as_deref(),
        message: home.content.message().map(|m| (m, home.content.owner())),
        sign_in: sign_in.then_some(name.as_str()),
        firework: buddy::village::firework_from(seen, &me, &name),
    };
    let big = layout.area.width() >= BIG.0 && layout.area.height() >= BIG.1;
    let (mut shown, mut rest) = news::split(news::lines(facts), if big { 5 } else { 3 });
    let hello = if friends.is_empty() {
        "Welcome home"
    } else {
        greeting(crate::services::local_hour())
    };
    let under = heading(ui, layout, hello);
    let (corner, size, wide) = news_column(layout);
    // Friends' names stay clear: what would run onto them waits below.
    let names = buddy::village::names_under(ui.ctx(), corner.x..=corner.x + wide);
    let mut below = shown.split_off(news::fitting(ui, wide, size, &shown, names - under - 4.0));
    below.append(&mut rest);
    let rest = below;
    let mut asked = news::show(ui, pos2(corner.x, under), wide, size, shown);
    if let Some(go) = sign::show(
        ui,
        layout,
        home.features,
        &home.playables,
        home.parcel.is_none(),
    ) {
        asked = Some(go);
    }
    (asked, rest)
}

/// The script words at the top left. Returns where what goes under them starts.
fn heading(ui: &egui::Ui, layout: &Layout, words: &str) -> f32 {
    let (corner, ..) = news_column(layout);
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        words.to_owned(),
        kit::script((82.0 * layout.sign_scale).max(34.0)),
        kit::pal::warm_white(),
    );
    kit::paint::glow_galley(painter, corner, &galley, kit::pal::coral_glow());
    let under = corner.y + galley.size().y + 4.0;
    painter.galley(corner, galley, kit::pal::warm_white());
    under
}

/// In Arrange mode: what to do in place of the greeting and the news, and Done
/// where the sign was. Esc is Done too, or lets go of what is dragged.
fn arranging_words(ui: &mut egui::Ui, home: &mut Home, layout: &Layout) {
    let under = heading(ui, layout, "Arrange your place");
    let (corner, size, wide) = news_column(layout);
    let area = Rect::from_min_size(pos2(corner.x, under), vec2(wide, 0.0));
    let mut words = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("home-arrange")
            .max_rect(area),
    );
    for line in [
        "Drag anything to a free spot.",
        "Or click a thing, then a place.",
    ] {
        words.label(
            egui::RichText::new(line)
                .font(kit::text(size))
                .color(kit::pal::text()),
        );
    }
    let sign = layout.sign();
    let corner = Rect::from_min_max(pos2(sign.right() - 120.0, sign.top()), sign.right_bottom());
    let right = egui::Layout::right_to_left(egui::Align::Min);
    let mut over = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("home-done")
            .max_rect(corner)
            .layout(right),
    );
    let done = kit::primary_button(&mut over, "Done", true);
    let escaped = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let let_go = escaped && home.buddy.arranging.as_mut().is_some_and(|a| a.drop_held());
    if done || (escaped && !let_go) {
        home.buddy.arranging = None;
        ui.ctx().request_repaint();
    }
}

/// The way into Arrange mode, at the bottom right of the village.
fn arrange_button(ui: &mut egui::Ui, home: &mut Home, layout: &Layout) {
    let chevron = (layout.clear_at_foot(MORE.x, 16.0).x, MORE.x);
    let at = Rect::from_center_size(
        layout.clear_at_right(ARRANGE.x, ARRANGE.y / 2.0 + 10.0, chevron),
        ARRANGE,
    );
    let mut over = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("home-arrange-button")
            .max_rect(at),
    );
    over.painter().rect_filled(
        at,
        banada_ui::radius::BUTTON,
        kit::look().surface.gamma_multiply(0.8),
    );
    if kit::secondary_button(&mut over, "Arrange", true) {
        home.buddy.arranging = Some(Default::default());
        ui.ctx().request_repaint();
    }
}

/// The chevron at the foot of the village, and whether it was clicked.
fn more_below(ui: &mut egui::Ui, at: egui::Pos2) -> bool {
    let tip = Rect::from_center_size(at, MORE);
    let more = ui
        .interact(tip, ui.scope_id().with("home-down"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "More below"));
    ui.painter()
        .rect_filled(tip, 12.0, kit::look().surface.gamma_multiply(0.7));
    let c = tip.center();
    ui.painter().line(
        vec![
            c + vec2(-8.0, -3.0),
            c + vec2(0.0, 4.0),
            c + vec2(8.0, -3.0),
        ],
        egui::Stroke::new(2.0, kit::accent()),
    );
    more.clicked()
}

fn below_the_village(
    ui: &mut egui::Ui,
    home: &mut Home,
    first: Rect,
    rest: Vec<news::Line>,
    scroll: Option<Section>,
) -> Option<Nav> {
    let mut nav = None;
    let start = ui.cursor().top();
    if scroll == Some(Section::More) {
        let top = Rect::from_min_size(pos2(first.left(), start), vec2(1.0, first.height() * 0.7));
        ui.scroll_to_rect(top, Some(egui::Align::Max));
    }
    let margins = egui::Margin {
        left: kit::PAGE_MARGIN_X as i8,
        right: kit::PAGE_MARGIN_X as i8,
        top: space::XL as i8,
        bottom: space::XL as i8,
    };
    egui::Frame::new().inner_margin(margins).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::S;
        if let Some(go) = rest_of_home(ui, home, rest, scroll) {
            nav = Some(go);
        }
    });
    nav
}

/// Where the greeting and the news go: their top left corner, the news' text
/// size and how wide they may be, clear of the sign.
fn news_column(layout: &Layout) -> (egui::Pos2, f32, f32) {
    let z = layout.sign_scale;
    let corner = layout.area.min + vec2(46.0 * z + 4.0, 26.0 * z);
    let size = 14.0 * layout.comfort;
    let wide = (layout.sign().left() - corner.x - space::L).min(size * 30.0);
    (corner, size, wide)
}

/// The larger things, under the village. `rest`: the news there was no room
/// for; `scroll`: the part asked for from above.
fn rest_of_home(
    ui: &mut egui::Ui,
    home: &mut Home,
    rest: Vec<news::Line>,
    mut scroll: Option<Section>,
) -> Option<Nav> {
    let mut nav = None;
    if !rest.is_empty() {
        kit::section_label(ui, "Also");
        let wide = ui.available_width().min(640.0);
        let shown = ui.scope(|ui| {
            let top = ui.cursor().min;
            news::show(ui, top, wide, 14.0, rest)
        });
        match shown.inner {
            Some(Do::Nav(go)) => nav = Some(go),
            Some(Do::Below(section)) => scroll = Some(section),
            None => {}
        }
        ui.add_space(space::XL);
    }
    let settings = home.cx.settings.get();
    let name = settings.buddy.name.clone();
    let nudge = sign_in::offered(settings) && settings.account.is_none();
    // Where a part asked for is shown, the page goes to it.
    let goto = |wanted: Section, scroll: Option<Section>, response: &egui::Response| {
        if scroll == Some(wanted) {
            response.scroll_to_me(Some(egui::Align::Center));
        }
    };
    if home.buddy.welcome {
        let part = ui.scope(|ui| below::welcome_card(ui, &name, home.cx));
        goto(Section::Welcome, scroll, &part.response);
        if part.inner {
            home.buddy.welcome = false;
        }
    }
    if let Some(cards) = home.parcel {
        if below::wrapped_card(ui, &name, cards, false) {
            nav = Some(Nav::Unwrap);
        }
        ui.add_space(space::XL);
    }
    // One pack is all on the sign; more are listed here.
    if home.playables.len() > 1 {
        let part = ui.scope(|ui| below::play_section(ui, &home.playables, false, false));
        goto(Section::Play, scroll, &part.response);
        if let Some(go) = part.inner {
            nav = Some(go);
        }
        ui.add_space(space::XL);
    } else if home.playables.is_empty() {
        if let Some((i, steps)) = home
            .features
            .iter()
            .enumerate()
            .find_map(|(i, f)| f.guide().map(|g| (i, g)))
        {
            if below::guide_section(ui, home.features[i].title(), &steps, false) {
                nav = Some(Nav::Go(crate::shell::Page::Feature(i)));
            }
            ui.add_space(space::XL);
        }
    }
    if nudge {
        let part = ui.scope(|ui| sign_in::nudge(ui, home.account, &name));
        goto(Section::SignIn, scroll, &part.response);
        ui.add_space(space::XL);
    }
    if let Some(message) = home.content.message() {
        let part = ui.scope(|ui| below::owner_message(ui, message, home.content.owner()));
        goto(Section::Message, scroll, &part.response);
        ui.add_space(space::XL);
    }
    let to_updates =
        std::mem::take(&mut home.buddy.show_updates) || scroll == Some(Section::Updates);
    if let Some(go) =
        below::updates_and_recent(ui, home.features, home.content, home.cx, to_updates)
    {
        nav = Some(go);
    }
    nav
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_ui::scene;

    /// The page beside the sidebar, at every size a window has, and zoomed.
    #[test]
    fn nothing_is_off_the_page_at_any_size() {
        for width in (700..=3400).step_by(100) {
            for height in [560.0, 625.0, 720.0, 765.0, 1044.0, 1264.0, 1405.0, 1700.0] {
                for friends in [0, 5, 16] {
                    let area = Rect::from_min_size(pos2(260.0, 36.0), vec2(width as f32, height));
                    let layout = Layout::new(area, friends);
                    let at = format!("{width}x{height}, {friends} friends");
                    let (corner, _, wide) = news_column(&layout);
                    let sign = layout.sign();
                    assert!(area.contains_rect(sign), "{at}: the sign {sign:?}");
                    assert!(
                        wide >= 180.0 && corner.x + wide <= sign.left(),
                        "{at}: news {wide}"
                    );
                    // The buddy's feet. (The scene's own things: `banada_ui::scene`.)
                    let pal = layout.to_screen(scene::PAL.group, scene::PAL.x, scene::PAL.y);
                    assert!(layout.scene.contains(pal), "{at}: the buddy at {pal:?}");
                    // No bare edge under it: it fills the page, or there is
                    // room for the start of what is below.
                    let under = area.bottom() - layout.scene.bottom();
                    assert!(
                        (-1.0..=1.0).contains(&under) || under > SEEN,
                        "{at}: {under} left"
                    );
                }
            }
        }
    }
}
