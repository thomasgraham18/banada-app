//! The menu at the left, as the drawing has it: the logo, the eight pages with
//! their numbers and what waits on each, and at the foot whether the site is
//! reachable, the compact switch and the version.

use banada_ui::tip::Tip as _;
use banada_ui::{
    self as kit, fit,
    panes::{faint, style::K, AM, BACK, CY, ER, MI, MUT, SEP, TX},
};
use eframe::egui::{self, pos2, vec2, Align, Color32, CursorIcon, Margin, Rect, Sense, Stroke, StrokeKind};

use crate::{
    app::{App, Screen},
    config,
    pages::{setup::SetupTab, Tab},
    theme,
    worker::Tunnel,
};

/// Its width, and in a narrow window. Like the drawing's, it isn't scaled.
const WIDE: f32 = 236.0;
const NARROW: f32 = 170.0;
/// Below this height the entries move closer together.
const LOW: f32 = 760.0;
/// The three lines under the entries.
const FOOT: f32 = 62.0;

const PAGES: [(Screen, &str); 8] = [
    (Screen::Today, "Today"),
    (Screen::Release, "Release"),
    (Screen::Friends, "Friends"),
    (Screen::Buddies, "Buddies"),
    (Screen::McServer, "Server"),
    (Screen::Packs, "Packs"),
    (Screen::Bot, "Bot"),
    (Screen::Setup, "Setup"),
];

/// What stands at an entry's right.
#[derive(Clone, Copy)]
enum Badge {
    /// Things waiting there.
    Count(usize),
    /// Something is broken (red) or wants a look (amber).
    Mark(Color32),
}

fn badge(app: &mut App, screen: Screen) -> Option<Badge> {
    let count = |n: usize| (n > 0).then_some(Badge::Count(n));
    match screen {
        Screen::Friends => {
            let files = usize::from(app.inbox.files.unseen());
            count(app.help.len() + app.inbox.open_items() + files + crate::pages::friends::waiting(app).len())
        }
        // Changes made here that friends don't have yet.
        Screen::Packs => count(crate::server_page::changes(app).len()),
        Screen::McServer => app.mcserver.crashed().then_some(Badge::Mark(ER)),
        Screen::Setup => {
            if app.tunnel == Some(Tunnel::Down) || app.server_error.is_some() {
                Some(Badge::Mark(ER))
            } else {
                crate::health_page::needs_attention(app).then_some(Badge::Mark(AM))
            }
        }
        _ => None,
    }
}

/// The site in two words, with its colour.
fn site(app: &App) -> (Color32, &'static str) {
    if app.server_error.is_some() {
        return (ER, "Not serving");
    }
    match app.tunnel {
        Some(Tunnel::Up) => (MI, "Site on"),
        Some(Tunnel::NotPublished) => (AM, "Nothing published"),
        Some(Tunnel::Down) => (ER, "Site off"),
        None => (MUT, "Checking site"),
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let k = K(1.0);
    let screen = ui.ctx().content_rect();
    let narrow = screen.width() < kit::zoom::NARROW;
    let low = screen.height() < LOW;
    let (width, side) = if narrow { (NARROW, 16.0) } else { (WIDE, 24.0) };
    // The builder is a pack's page.
    let current = if app.screen == Screen::Builder { Screen::Packs } else { app.screen };
    let entries: Vec<_> = PAGES.iter().map(|&(s, name)| (s, name, badge(app, s))).collect();
    let mut go = None;
    let margin = Margin { left: side as i8, right: side as i8, top: if low { 10 } else { 16 }, bottom: 10 };
    let panel = egui::Panel::left("nav")
        .exact_size(width)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(BACK).inner_margin(margin))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.horizontal(|ui| {
                ui.add_space(if narrow { 0.0 } else { 6.0 });
                ui.spacing_mut().item_spacing.x = if narrow { 4.0 } else { 8.0 };
                theme::brand(ui, if narrow { 28.0 } else { 40.0 });
            });
            ui.add_space(if low { 10.0 } else { 22.0 });
            let each = (ui.available_height() - FOOT) / entries.len() as f32 - 3.0;
            let high = each.min(if low { 36.0 } else { 44.0 }).floor();
            for (n, &(page, name, badge)) in entries.iter().enumerate() {
                if entry(ui, k, n + 1, name, page == current, badge, high) && app.screen != page {
                    go = Some(page);
                }
                ui.add_space(3.0);
            }
            foot(app, ui, k);
        });
    let edge = panel.response.rect;
    ui.painter().vline(edge.right(), edge.y_range(), Stroke::new(1.0, SEP));
    if let Some(page) = go {
        app.go(page);
    }
}

fn entry(ui: &mut egui::Ui, k: K, number: usize, name: &str, lit: bool, badge: Option<Badge>, high: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, name));
    let hot = response.hovered() || response.has_focus();
    let ink = if lit { CY } else if hot { TX } else { MUT };
    let painter = ui.painter();
    let y = rect.center().y;
    k.line(painter, pos2(rect.left(), y), Align::Min, kit::mono, 14.5, 0.0, ink, 0.0, &format!("{number:02}"));
    k.line(painter, pos2(rect.left() + 32.0, y), Align::Min, kit::mono, 14.5, 0.0, ink, 0.0, name);
    if lit {
        // The lit line with its light falling under it.
        let under = Rect::from_min_max(pos2(rect.left() + 6.0, rect.bottom() - 1.0), pos2(rect.right() - 6.0, rect.bottom() + 1.0));
        fit::soft(painter, under, 1.0, faint(CY, 0.55), 9.0, false);
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.5, CY));
    } else {
        painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, SEP));
    }
    if response.has_focus() {
        painter.rect_stroke(rect, 8.0, Stroke::new(1.0, CY), StrokeKind::Inside);
    }
    if let Some(badge) = badge {
        let (color, words) = match badge {
            Badge::Count(n) => (AM, n.to_string()),
            Badge::Mark(color) => (color, "!".to_owned()),
        };
        let wide = painter.layout_no_wrap(words.clone(), kit::mono(12.0), color).size().x.max(8.0) + 12.0;
        let at = Rect::from_min_size(pos2(rect.right() - 2.0 - wide, y - 10.0), vec2(wide, 20.0));
        painter.rect_stroke(at, 10.0, Stroke::new(1.0, color), StrokeKind::Inside);
        k.line(painter, at.center(), Align::Center, kit::mono, 12.0, 0.0, color, 0.0, &words);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A small line that can be pressed.
fn line(ui: &mut egui::Ui, k: K, color: Color32, words: &str, dot: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let painter = ui.painter();
    let mut x = rect.left();
    if dot {
        painter.circle_filled(pos2(x + 3.5, rect.center().y), 3.5, color);
        x += 14.0;
    }
    let ink = if response.hovered() || response.has_focus() { TX } else if dot { color } else { MUT };
    k.line(painter, pos2(x, rect.center().y), Align::Min, kit::mono, 11.5, 0.06, ink, 0.0, words);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn foot(app: &mut App, ui: &mut egui::Ui, k: K) {
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        let version = concat!("Banada Admin ", env!("CARGO_PKG_VERSION"));
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, version));
        k.line(ui.painter(), pos2(rect.left(), rect.center().y), Align::Min, kit::mono, 11.5, 0.06, MUT, 0.0, version);
        let words = if app.config.compact { "Compact: on" } else { "Compact: off" };
        if line(ui, k, MUT, words, false).clicked() {
            app.config.compact = !app.config.compact;
            config::save(&app.config);
        }
        // Everything else about the site's server is in Setup.
        if app.ws.is_some() {
            let (color, words) = site(app);
            if line(ui, k, color, words, true).tip("Setup, Your site").clicked() {
                app.go_to(Screen::Setup, Tab::Setup(SetupTab::Site));
            }
        }
    });
}
