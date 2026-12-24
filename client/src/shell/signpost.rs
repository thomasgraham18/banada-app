//! The signpost at the left of every page: the logo, a sign for each place on
//! one post, the buddy on its patch of snow at the foot, and the quiet icons.
//! It has no ground and no edge of its own: the page goes on behind it (on
//! Home the village's land and sky, see `scene::Layout::going_on`).
//! Sizes follow the window (`Sizes::of`), and in a low one everything closes
//! up rather than touch: `lay` says where each thing is, and paints nothing.

use banada_ui::{
    self as kit,
    paint::{self, Icon},
    scene::Palette,
    sticker::{self, Sticker},
};
use eframe::egui::{
    self, epaint::Mesh, lerp, pos2, vec2, Color32, CursorIcon, Painter, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, Vec2,
};

use super::{buddy, tour, App, Nav, Page};
use crate::features::Feature;

/// How wide it is folded: only the pictures.
pub const FOLDED: f32 = 68.0;
/// The most of a window's width it takes.
const MOST: f32 = 0.1835;
/// The least a sign and the gap under it get before the signs scroll.
const LEAST_SIGN: f32 = 28.0;
const LEAST_GAP: f32 = 4.0;
/// A buddy smaller than this is left out.
const LEAST_BUDDY: f32 = 60.0;
/// How far a sign's point reaches, as a share of its height.
const POINT: f32 = 0.4;
/// Seconds it takes to fold or unfold.
const FOLDING: f32 = 0.22;

/// Wood and snow are what they are in every theme.
const WOOD: [Color32; 2] = [
    Color32::from_rgb(0xc0, 0x8a, 0x62),
    Color32::from_rgb(0x8f, 0x62, 0x48),
];
const SNOW: [Color32; 3] = [
    Color32::from_rgb(0xf2, 0xf8, 0xff),
    Color32::from_rgb(0xc3, 0xd8, 0xfb),
    Color32::from_rgb(0x86, 0xa6, 0xe6),
];

/// The approved drawing's measures in a 660, a 1080 and a 1440 high window.
macro_rules! sizes {
    ($($name:ident: $of:expr),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub struct Sizes { $($name: f32),+ }

        impl Sizes {
            fn at(t: f32) -> Sizes {
                let of = |[a, b, c]: [f32; 3]| if t < 1.0 { lerp(a..=b, t) } else { lerp(b..=c, t - 1.0) };
                Sizes { $($name: of($of).round()),+ }
            }
        }
    };
}

sizes! {
    width: [176.0, 240.0, 272.0],
    sign: [43.0, 62.0, 70.0],
    gap: [5.0, 17.0, 24.0],
    logo: [34.0, 46.0, 54.0],
    logo_top: [4.0, 12.0, 14.0],
    post_top: [44.0, 78.0, 96.0],
    first: [52.0, 100.0, 150.0],
    left: [7.0, 12.0, 12.0],
    right: [5.0, 10.0, 10.0],
    pad: [7.0, 10.0, 10.0],
    text: [15.0, 18.0, 20.0],
    buddy: [96.0, 150.0, 190.0],
    // How far above the bottom the buddy's feet and the snow are.
    foot: [47.0, 78.0, 94.0],
    snow_up: [38.0, 60.0, 76.0],
    snow: [30.0, 50.0, 56.0],
    quiet: [34.0, 34.0, 42.0],
    quiet_up: [3.0, 8.0, 8.0],
}

impl Sizes {
    fn of(window: Vec2) -> Sizes {
        let high = window.y;
        let t = if high < 1080.0 {
            (high - 660.0) / 420.0
        } else {
            1.0 + (high - 1080.0) / 360.0
        };
        // Not more than its share of a window that is high but not wide.
        let most = window.x * MOST;
        let wide = if most < 240.0 {
            (most - 176.0) / 64.0
        } else {
            1.0 + (most - 240.0) / 32.0
        };
        Sizes::at(t.min(wide).clamp(0.0, 2.0))
    }
}

/// How wide it is in a window of this size.
pub fn width(window: Vec2) -> f32 {
    Sizes::of(window).width
}

/// Too narrow for all of it beside a page.
fn narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < kit::zoom::NARROW
}

// ----------------------------------------------------------------- Places ---

#[derive(Clone, Copy, PartialEq, Debug)]
enum Art {
    Sticker(Sticker),
    /// The player's own buddy.
    Head,
}

/// One sign on the post.
#[derive(Clone, Debug)]
pub struct Sign {
    art: Art,
    label: String,
    page: Page,
    color: Color32,
    /// New versions waiting there.
    count: usize,
    /// Stands apart from the sign above it.
    apart: bool,
}

/// The sign that is lit while `page` shows, by the sign's own page. `id`: a
/// feature's name (`Feature::id`), empty for any other page.
fn stands_under(page: Page, id: &str) -> Under {
    match page {
        Page::Home => Under::Home,
        Page::Buddy | Page::Pantry | Page::SnowMarket | Page::Levels => Under::Buddy,
        Page::GameNight
        | Page::Fair
        | Page::PolarPulse
        | Page::Igloo21
        | Page::Holdem
        | Page::SnowRun
        | Page::Bricks => Under::Games,
        Page::Activity => Under::Activity,
        // Opened from Settings > This PC.
        Page::Settings | Page::CheckPc | Page::Space | Page::Hours => Under::Settings,
        Page::Feature(_) => match id {
            "minecraft" => Under::Minecraft,
            "mods" => Under::Mods,
            "downloads" | "send" => Under::Files,
            "requests" => Under::Movies,
            _ => Under::Settings,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Under {
    Home,
    Buddy,
    Games,
    Minecraft,
    Mods,
    Files,
    Movies,
    Activity,
    Settings,
}

/// The feature with this id, as a page. Not every PC has all of them.
pub fn feature(features: &[Box<dyn Feature>], id: &str) -> Option<usize> {
    features.iter().position(|f| f.id() == id)
}

// ------------------------------------------------------------------- Where ---

/// Where everything is.
pub struct Post {
    sizes: Sizes,
    folded: bool,
    logo: Pos2,
    wood: Rect,
    signs: Vec<Rect>,
    /// What the signs have to stay in; they scroll if they are higher.
    room: Rect,
    snow: Option<Rect>,
    /// Where the buddy's feet are, and how high it is.
    buddy: Option<(Pos2, f32)>,
    /// Activity, Request help, Settings and Fold.
    quiet: [Rect; 4],
}

/// `area`: from the title bar to the window's foot. `apart`: for each sign,
/// whether it stands apart from the one above.
fn lay(area: Rect, window: Vec2, apart: &[bool], buddy: bool, folded: bool) -> Post {
    let s = Sizes::of(window);
    let high = area.height();
    let (left, right) = if folded {
        (6.0, 6.0)
    } else {
        (s.left, s.right)
    };
    let first = if folded { 12.0 } else { s.first };

    // The quiet icons: a row at the foot, or one over the other when folded.
    let size = if folded {
        vec2(area.width(), 32.0)
    } else {
        Vec2::splat(s.quiet)
    };
    let quiet_high = if folded {
        4.0 * size.y + 6.0
    } else {
        s.quiet_up + s.quiet
    };
    let quiet = std::array::from_fn(|i| {
        let i = i as f32;
        if folded {
            return Rect::from_min_size(
                pos2(area.left(), area.bottom() - quiet_high + i * size.y),
                size,
            );
        }
        let gap = ((area.width() - 4.0 * size.x) / 5.0).clamp(2.0, 12.0);
        let from = area.center().x - (4.0 * size.x + 3.0 * gap) / 2.0;
        Rect::from_min_size(
            pos2(from + i * (size.x + gap), area.bottom() - quiet_high),
            size,
        )
    });
    // Folded, the buddy stands over the icons rather than behind them.
    let (up, tall) = if folded {
        (quiet_high + 14.0, LEAST_BUDDY)
    } else {
        (s.foot, s.buddy)
    };

    // The gaps close first, then the buddy gets smaller, then it goes, and the
    // signs get lower last.
    let n = apart.len() as f32;
    let gaps = (n - 1.0).max(0.0) + apart.iter().filter(|a| **a).count() as f32;
    let above = |foot: f32| high - first - foot - 8.0;
    let mut sign = if folded { s.sign.min(50.0) } else { s.sign };
    let tightest = n * sign + gaps * LEAST_GAP;
    let mut tall = if buddy {
        tall.min(above(up) - tightest)
    } else {
        0.0
    };
    let snow = tall >= LEAST_BUDDY || !buddy && above(up) >= tightest;
    if !snow {
        tall = 0.0;
    }
    let room = if snow {
        above(up + tall)
    } else {
        above(quiet_high)
    };
    let gap = ((room - n * sign) / gaps.max(1.0))
        .clamp(LEAST_GAP, if folded { s.gap.min(10.0) } else { s.gap });
    sign = ((room - gaps * gap) / n.max(1.0)).clamp(LEAST_SIGN, sign);

    let wide = area.width() - left - right;
    let mut y = area.top() + first;
    let signs = apart
        .iter()
        .enumerate()
        .map(|(i, apart)| {
            y += if *apart { gap } else { 0.0 };
            let shift = if folded || i % 2 == 0 {
                0.0
            } else {
                wide * 0.06
            };
            let rect = Rect::from_min_size(
                pos2(area.left() + left + shift, y),
                vec2(if folded { wide } else { wide * 0.94 }, sign),
            );
            y += sign + gap;
            rect
        })
        .collect();

    let middle = area.center().x;
    let (side, snow_high, snow_up) = if folded {
        (3.0, 18.0, quiet_high + 4.0)
    } else {
        ((area.width() * 0.09).round(), s.snow, s.snow_up)
    };
    let snow = snow.then(|| {
        let bottom = area.bottom() - snow_up;
        Rect::from_min_max(
            pos2(area.left() + side, bottom - snow_high),
            pos2(area.right() - side, bottom),
        )
    });
    let post_top = if folded { 6.0 } else { s.post_top };
    // Without snow it goes down to the icons.
    let post_foot = match snow {
        Some(snow) => snow.top() + snow.height() * 0.45,
        None => area.bottom() - quiet_high - 4.0,
    };
    Post {
        sizes: s,
        folded,
        logo: pos2(middle, area.top() + s.logo_top),
        wood: Rect::from_min_max(
            pos2(middle - 8.0, area.top() + post_top),
            pos2(middle + 8.0, post_foot),
        ),
        signs,
        room: Rect::from_min_size(
            pos2(area.left(), area.top() + first),
            vec2(area.width(), room.max(LEAST_SIGN)),
        ),
        snow,
        buddy: (tall > 0.0).then(|| (pos2(middle, area.bottom() - up), tall)),
        quiet,
    }
}

// ------------------------------------------------------------------- Paint ---

impl Post {
    /// Everything that isn't a sign or an icon, and not the buddy.
    fn paint(&self, painter: &Painter) {
        let edge = Palette::of(kit::theme()).path_edge;
        painter.rect_filled(self.wood.expand(3.0), 8.0, edge);
        paint::gradient_rect(painter, self.wood, 6.0, false, |t| {
            WOOD[0].lerp_to_gamma(WOOD[1], t)
        });
        if let Some(snow) = self.snow {
            heap(painter, snow);
        }
        if !self.folded {
            let galley = painter.layout_no_wrap(
                "Banada".to_owned(),
                kit::script(self.sizes.logo),
                kit::pal::warm_white(),
            );
            let at = self.logo - vec2(galley.size().x / 2.0, 0.0);
            paint::glow_galley(painter, at, &galley, kit::pal::coral_glow());
            painter.galley(at, galley, kit::pal::warm_white());
        }
    }
}

/// The patch of snow the post and the buddy stand in: flat below, round above.
fn heap(painter: &Painter, rect: Rect) {
    const AROUND: usize = 72;
    // Two thirds of it are over its widest line.
    let middle = pos2(rect.center().x, rect.top() + rect.height() * 0.68);
    let outline = |out: f32| -> Vec<Pos2> {
        (0..AROUND)
            .map(|i| {
                let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
                let up = if sin < 0.0 {
                    middle.y - rect.top()
                } else {
                    rect.bottom() - middle.y
                };
                middle + vec2(cos * (rect.width() / 2.0 + out), sin * (up + out))
            })
            .collect()
    };
    let color = |y: f32| {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        if t < 0.55 {
            SNOW[0].lerp_to_gamma(SNOW[1], t / 0.55)
        } else {
            SNOW[1].lerp_to_gamma(SNOW[2], (t - 0.55) / 0.45)
        }
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, color(middle.y));
    for p in outline(0.0) {
        mesh.colored_vertex(p, color(p.y));
    }
    for i in 0..AROUND as u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % AROUND as u32);
    }
    let rim = kit::pal::cyan();
    for (out, alpha) in [(8.0, 0.05), (5.0, 0.08), (3.0, 0.12)] {
        painter.add(Shape::closed_line(
            outline(out),
            Stroke::new(3.0, rim.gamma_multiply(alpha * kit::look().glow)),
        ));
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(
        outline(0.5),
        Stroke::new(1.5, rim.gamma_multiply(0.6)),
    ));
}

/// A board with its point to the right.
fn board(rect: Rect) -> Vec<Pos2> {
    let (r, point) = (rect.height() * 0.09, rect.height() * POINT);
    let shoulder = rect.right() - point;
    vec![
        pos2(rect.left(), rect.top() + r),
        pos2(rect.left() + r * 0.3, rect.top() + r * 0.3),
        pos2(rect.left() + r, rect.top()),
        pos2(shoulder - 1.5, rect.top()),
        pos2(shoulder + 1.0, rect.top() + 1.0),
        pos2(rect.right() - 0.8, rect.center().y - 1.2),
        pos2(rect.right() - 0.8, rect.center().y + 1.2),
        pos2(shoulder + 1.0, rect.bottom() - 1.0),
        pos2(shoulder - 1.5, rect.bottom()),
        pos2(rect.left() + r, rect.bottom()),
        pos2(rect.left() + r * 0.3, rect.bottom() - r * 0.3),
        pos2(rect.left(), rect.bottom() - r),
    ]
}

/// How a sign looks just now, each 0 to 1.
#[derive(Clone, Copy, Default)]
struct Light {
    hover: f32,
    chosen: f32,
}

/// A sign's board, picture and words.
fn paint_sign(
    painter: &Painter,
    post: &Post,
    rect: Rect,
    sign: &Sign,
    light: Light,
    dressed: Option<&kit::buddy::Dressed>,
    framed: bool,
) {
    let look = kit::look();
    let s = &post.sizes;
    // The night's own blue in every theme; by day a white board.
    let plain = if look.light {
        look.surface
    } else {
        Palette::of(kit::theme())
            .mountain
            .lerp_to_gamma(look.ground, 0.15)
    };
    let fill = plain.lerp_to_gamma(sign.color, 0.07 * light.chosen);
    let edge = look.line.lerp_to_gamma(look.text_body, light.hover * 0.6);
    let around = board(rect);
    painter.add(Shape::convex_polygon(
        around.clone(),
        fill,
        Stroke::new(2.0, edge),
    ));
    if light.chosen > 0.0 {
        paint::neon_closed(
            painter,
            around,
            2.5,
            sign.color.gamma_multiply(light.chosen),
        );
    }

    let high = rect.height();
    let shrunk = (high / s.sign).min(1.0);
    let (pad, wide) = if post.folded {
        (0.0, rect.width() - high * POINT * 0.45)
    } else {
        (s.pad, high * 0.86)
    };
    let art = Rect::from_center_size(
        pos2(rect.left() + pad + wide / 2.0, rect.center().y),
        vec2(wide, high * 0.74),
    );
    match sign.art {
        Art::Sticker(what) => {
            let size = what.size();
            let k = (art.width() / size.x).min(art.height() / size.y);
            sticker::paint(
                painter,
                Rect::from_center_size(art.center(), size * k),
                what,
            );
        }
        Art::Head => {
            if let Some(d) = dressed {
                kit::buddy3d::paint_head(
                    painter,
                    d,
                    Rect::from_center_size(art.center(), Vec2::splat(art.height() * 1.02)),
                    1.0,
                );
            }
        }
    }
    if !post.folded {
        let color = look
            .text_body
            .lerp_to_gamma(look.text, (0.35 + light.hover + light.chosen).min(1.0));
        let mut from = art.right() + if high < 50.0 { 6.0 } else { 9.0 };
        from += if framed { 7.0 } else { 0.0 };
        let room = rect.right() - high * POINT * 0.6 - from;
        let font = kit::text_strong((s.text * shrunk).max(12.0));
        let words = paint::text_elided(
            painter,
            pos2(from, rect.center().y),
            &sign.label,
            font,
            color,
            room,
        );
        if framed {
            super::games::name_frame(painter, words);
        }
    }
    if sign.count > 0 {
        let corner = if post.folded {
            rect.right_top() + vec2(-10.0, 3.0)
        } else {
            rect.right_top() + vec2(-high * 0.52, 2.0)
        };
        badge(painter, corner, sign.count);
    }
}

/// How many, in a red spot.
fn badge(painter: &Painter, center: Pos2, count: usize) {
    let words = if count > 99 {
        "99".to_owned()
    } else {
        count.to_string()
    };
    let galley = painter.layout_no_wrap(words, kit::text_strong(11.0), kit::pal::on_fill());
    let rect = Rect::from_center_size(center, vec2((galley.size().x + 9.0).max(17.0), 17.0));
    painter.rect_filled(rect, 8.5, kit::pal::coral());
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        kit::pal::on_fill(),
    );
}

/// The signs as they will hang here, the first `struck` of them lit up: for the
/// lights coming on (`simple::reveal`).
pub fn paint_still(
    painter: &Painter,
    area: Rect,
    window: Vec2,
    signs: &[Sign],
    struck: f32,
    dressed: &kit::buddy::Dressed,
) {
    let apart: Vec<bool> = signs.iter().map(|s| s.apart).collect();
    let post = lay(area, window, &apart, false, false);
    post.paint(painter);
    for (i, (sign, rect)) in signs.iter().zip(&post.signs).enumerate() {
        let on = (struck - i as f32).clamp(0.0, 1.0);
        let mut dim = painter.clone();
        dim.set_opacity(0.35 + 0.65 * on);
        // The one being lit flares.
        let chosen = if sign.page == Page::Home {
            on
        } else {
            on * (1.0 - on) * 4.0
        };
        paint_sign(
            &dim,
            &post,
            *rect,
            sign,
            Light { hover: 0.0, chosen },
            Some(dressed),
            false,
        );
    }
}

// --------------------------------------------------------------- In the app ---

impl App {
    /// The space for the signpost, taken before the page gets the rest. How
    /// far it is unfolded, 0 to 1, comes with it.
    pub(super) fn signpost_room(&mut self, ui: &mut egui::Ui) -> (Rect, f32) {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B)) {
            self.fold_signpost(ui.ctx());
        }
        // In a narrow window (zoomed in) it folds by itself, unless the
        // player opens it there. That doesn't touch their setting.
        let narrow = narrow(ui.ctx());
        if !narrow {
            self.opened_narrow = false;
        }
        let folded = if narrow {
            !self.opened_narrow
        } else {
            self.settings.get().sidebar_folded
        };
        let time = if self.buddy.moves() { FOLDING } else { 0.0 };
        let open = ui.ctx().animate_bool_with_time_and_easing(
            egui::Id::unique("shell-nav-open"),
            !folded,
            time,
            egui::emath::easing::cubic_in_out,
        );
        let full = width(ui.ctx().content_rect().size());
        let panel = egui::Panel::left("shell-nav")
            .exact_size(lerp(FOLDED..=full, open).round())
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new())
            .show(ui, |_| ());
        (panel.response.rect, open)
    }

    fn fold_signpost(&mut self, ctx: &egui::Context) {
        if narrow(ctx) {
            self.opened_narrow = !self.opened_narrow;
        } else {
            self.settings
                .update(|s| s.sidebar_folded = !s.sidebar_folded);
        }
    }

    /// The places, from the top. One that this PC doesn't have has no sign.
    pub(super) fn signs(&self) -> Vec<Sign> {
        let sign = |what, label: &str, page, color| Sign {
            art: Art::Sticker(what),
            label: label.to_owned(),
            page,
            color,
            count: 0,
            apart: false,
        };
        let mut signs = vec![sign(
            Sticker::IglooAwake,
            "Home",
            Page::Home,
            kit::pal::cyan(),
        )];
        if buddy::has_buddy(self.settings.get()) {
            let name = &self.settings.get().buddy.name;
            signs.push(Sign {
                art: Art::Head,
                ..sign(Sticker::IglooAwake, name, Page::Buddy, kit::pal::mint())
            });
            signs.push(sign(
                Sticker::Igloo21,
                "Games",
                Page::GameNight,
                kit::pal::cards(),
            ));
        }
        for (id, label, what, color, apart) in [
            (
                "minecraft",
                "Minecraft",
                Sticker::SignMinecraft,
                kit::pal::mint(),
                true,
            ),
            ("mods", "Mods", Sticker::SignMods, kit::pal::amber(), false),
            (
                "downloads",
                "Files",
                Sticker::SignFiles,
                kit::pal::violet(),
                false,
            ),
            (
                "requests",
                "Movies",
                Sticker::SignMovies,
                kit::pal::cards(),
                true,
            ),
        ] {
            if let Some(i) = feature(&self.features, id) {
                signs.push(Sign {
                    count: self.features[i].updates().len(),
                    apart,
                    ..sign(what, label, Page::Feature(i), color)
                });
            }
        }
        signs
    }

    /// Downloads and Send files share a sign: the switch between them, over
    /// either.
    pub(super) fn files_switch(&mut self, ui: &mut egui::Ui) -> Option<Nav> {
        let pages = [
            feature(&self.features, "downloads")?,
            feature(&self.features, "send")?,
        ];
        let chosen = pages.iter().position(|i| self.page == Page::Feature(*i))?;
        let titles = pages.map(|i| self.features[i].title().to_owned());
        let margin = egui::Margin {
            left: kit::PAGE_MARGIN_X as i8,
            right: kit::PAGE_MARGIN_X as i8,
            top: kit::PAGE_MARGIN_TOP as i8,
            bottom: 0,
        };
        let bar = egui::Panel::top("files-switch")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(margin));
        let picked = bar
            .show(ui, |ui| {
                kit::tabs(ui, &titles.each_ref().map(String::as_str), chosen)
            })
            .inner;
        picked.map(|i| Nav::Go(Page::Feature(pages[i])))
    }

    /// Whose sign is lit while this page shows.
    fn under(&self, page: Page) -> Under {
        let id = if let Page::Feature(i) = page {
            self.features[i].id()
        } else {
            ""
        };
        stands_under(page, id)
    }

    /// Paint it over the page's ground, in the space `signpost_room` gave.
    pub(super) fn signpost(&mut self, ui: &mut egui::Ui, area: Rect, open: f32) -> Option<Nav> {
        // Each look keeps its own width while it folds, so nothing in it is
        // squeezed on the way; halfway the one fades into the other.
        let folded = open <= 0.5;
        let window = ui.ctx().content_rect().size();
        let own = Rect::from_min_size(
            area.min,
            vec2(if folded { FOLDED } else { width(window) }, area.height()),
        );
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("signpost", folded))
                .max_rect(own),
        );
        // Its glow may reach over the page, but only once it stands still.
        ui.set_clip_rect(if open == 0.0 || open == 1.0 {
            area.expand2(vec2(12.0, 0.0))
        } else {
            area
        });
        ui.set_opacity((open * 2.0 - 1.0).abs());

        let signs = self.signs();
        let has_buddy = buddy::has_buddy(self.settings.get());
        let apart: Vec<bool> = signs.iter().map(|s| s.apart).collect();
        let post = lay(own, window, &apart, has_buddy, folded);
        post.paint(ui.painter());
        let mut nav = None;
        // Its snow waits empty while it is out on the page.
        let out = matches!(self.page, Page::Feature(i) if self.features[i].has_the_buddy());
        if let Some((foot, tall)) = post.buddy.filter(|_| !out) {
            nav = self.buddy.on_the_snow(&mut ui, &self.settings, foot, tall);
        }

        let end = post.signs.last().map_or(0.0, |r| r.bottom());
        if end > post.room.bottom() + 1.0 {
            // Zoomed in until nothing fits: they scroll between the logo and
            // the icons.
            let mut inside =
                ui.new_child(egui::UiBuilder::new().id_salt("signs").max_rect(post.room));
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut inside, |ui| {
                    let (all, _) = ui.allocate_exact_size(
                        vec2(post.room.width(), end - post.room.top()),
                        Sense::hover(),
                    );
                    nav = self
                        .hang(ui, &post, &signs, all.top() - post.room.top())
                        .or(nav.take());
                });
        } else {
            nav = self.hang(&mut ui, &post, &signs, 0.0).or(nav);
        }
        self.quiet(&mut ui, &post).or(nav)
    }

    /// The signs themselves, `down` points lower than `lay` has them.
    fn hang(&mut self, ui: &mut egui::Ui, post: &Post, signs: &[Sign], down: f32) -> Option<Nav> {
        const FADE: f32 = 0.12;
        let mut nav = None;
        let here = self.under(self.page);
        let dressed = buddy::of(self.settings.get());
        let framed = self.games.igloo.get().uses(kit::Item::TagFrame);
        for (sign, rect) in signs.iter().zip(&post.signs) {
            let rect = rect.translate(vec2(0.0, down));
            let under = self.under(sign.page);
            let mut response = ui.interact(
                rect,
                ui.scope_id()
                    .with(&sign.label)
                    .with(sign.page == Page::Buddy),
                Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, under == here, &sign.label)
            });
            let hover = ui.ctx().animate_bool_with_time(
                response.id.with("hover"),
                response.hovered(),
                FADE,
            );
            let chosen = ui.ctx().animate_bool_with_time(
                response.id.with("chosen"),
                under == here,
                FADE * 1.5,
            );
            let shown = rect.translate(vec2(if post.folded { 0.0 } else { 5.0 * hover }, 0.0));
            paint_sign(
                ui.painter(),
                post,
                shown,
                sign,
                Light { hover, chosen },
                Some(&dressed),
                framed && sign.art == Art::Head,
            );
            if response.has_focus() {
                kit::notch::focus_outline(ui, &board(shown.expand(4.0)));
            }
            if under == Under::Minecraft && self.pointing() {
                tour::point_at(ui, rect);
            }
            let tip = match sign.count {
                0 if !post.folded => None,
                0 => Some(sign.label.clone()),
                n => Some(format!("{}: {}", sign.label, kit::plural(n, "update"))),
            };
            if let Some(tip) = tip {
                response = to_the_right(response, &tip);
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                nav = Some(Nav::Go(sign.page));
            }
        }
        nav
    }

    /// Activity, Request help, Settings and folding, small at the foot.
    fn quiet(&mut self, ui: &mut egui::Ui, post: &Post) -> Option<Nav> {
        let mut nav = None;
        let here = self.under(self.page);
        // Nothing is new in Activity while looking at it.
        let unread = if self.page == Page::Activity {
            0
        } else {
            self.notes.unread()
        };
        let busy = self.tasks.any_running() && self.page != Page::Activity;
        let update = self.updates.available().is_some();
        let [activity, help, settings, fold] = post.quiet;

        let bell = quiet_icon(
            ui,
            activity,
            Icon::Bell,
            "Activity",
            here == Under::Activity,
        );
        let corner = bell.rect.center() + vec2(9.0, -9.0);
        if unread > 0 {
            badge(ui.painter(), corner, unread);
        } else if busy {
            dot(ui.painter(), corner);
        }
        if bell.clicked() {
            nav = Some(Nav::Go(Page::Activity));
        }

        let owner = self.owner();
        let response = quiet_icon(ui, help, Icon::Lifebuoy, "Request help", false);
        self.help
            .popup_from(&response, &owner, egui::RectAlign::TOP_START);
        if self.pointing() {
            tour::point_at(ui, help);
        }

        let response = quiet_icon(
            ui,
            settings,
            Icon::Sliders,
            "Settings",
            here == Under::Settings,
        );
        if update {
            dot(ui.painter(), response.rect.center() + vec2(9.0, -9.0));
        }
        if response.clicked() {
            nav = Some(Nav::Go(Page::Settings));
        }

        let hint = if post.folded {
            "Unfold the sidebar (Ctrl+B)"
        } else {
            "Fold the sidebar (Ctrl+B)"
        };
        if quiet_icon(ui, fold, Icon::Sidebar, hint, false).clicked() {
            self.fold_signpost(ui.ctx());
        }
        nav
    }
}

fn dot(painter: &Painter, at: Pos2) {
    painter.circle_filled(at, 6.0, kit::accent().gamma_multiply(0.15));
    painter.circle_filled(at, 3.0, kit::accent());
}

fn quiet_icon(
    ui: &mut egui::Ui,
    rect: Rect,
    icon: Icon,
    name: &str,
    chosen: bool,
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(name), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let color = if chosen {
        kit::accent()
    } else {
        kit::pal::text_body().lerp_to_gamma(kit::pal::text(), hover)
    };
    let at = Rect::from_center_size(rect.center(), Vec2::splat((rect.height() * 0.62).min(26.0)));
    if chosen {
        paint::glow(
            ui.painter(),
            rect.center(),
            rect.height() * 0.6,
            kit::accent().gamma_multiply(0.3),
        );
    }
    paint::icon(ui.painter(), at, icon, color);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            kit::radius::BUTTON,
            Stroke::new(1.0, kit::accent()),
            StrokeKind::Inside,
        );
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
    to_the_right(response, name).on_hover_cursor(CursorIcon::PointingHand)
}

/// A tip beside the thing: under it, it would cover the next one.
fn to_the_right(response: egui::Response, words: &str) -> egui::Response {
    let mut tip = egui::Tooltip::for_enabled(&response);
    tip.popup = tip.popup.align(egui::RectAlign::RIGHT);
    tip.show(|ui| ui.label(words));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; 7] = [false, false, false, true, false, false, true];

    fn windows() -> impl Iterator<Item = Vec2> {
        // The lowest is the smallest window zoomed in as far as it goes.
        let highs = [
            420.0, 520.0, 600.0, 660.0, 700.0, 800.0, 960.0, 1080.0, 1300.0, 1440.0, 2000.0,
        ];
        [640.0, 900.0, 960.0, 1280.0, 1720.0, 1920.0, 3440.0, 5120.0]
            .into_iter()
            .flat_map(move |w| highs.map(|h| vec2(w, h)))
    }

    #[test]
    fn nothing_on_the_post_touches() {
        for window in windows() {
            for (folded, buddy, apart) in [
                (false, true, &ALL[..]),
                (true, true, &ALL),
                (false, false, &ALL[..5]),
                (true, false, &ALL[..5]),
            ] {
                let wide = if folded { FOLDED } else { width(window) };
                let area = Rect::from_min_max(pos2(0.0, 36.0), pos2(wide, window.y));
                let post = lay(area, window, apart, buddy, folded);
                let what = format!("{window:?} folded {folded} buddy {buddy}");
                assert!(
                    post.signs
                        .windows(2)
                        .all(|w| w[0].bottom() + LEAST_GAP - 0.1 <= w[1].top()),
                    "{what}: signs touch"
                );
                assert!(
                    post.signs
                        .iter()
                        .chain(&post.quiet)
                        .chain(&post.snow)
                        .all(|r| r.left() >= 0.0 && r.right() <= wide),
                    "{what}: off the side"
                );
                let last = post.signs.last().unwrap().bottom();
                let under = post
                    .buddy
                    .map_or(post.quiet[0].top(), |(foot, tall)| foot.y - tall);
                // Else they scroll, and the room for that ends in time.
                assert!(
                    last <= under || post.room.bottom() <= under + 0.1,
                    "{what}: signs to {last}, {under} under them"
                );
                assert!(
                    window.y < 600.0 || last <= post.room.bottom() + 1.0,
                    "{what}: the signs scroll"
                );
                assert!(
                    post.quiet.iter().all(|q| q.bottom() <= window.y),
                    "{what}: icons off the foot"
                );
                if let Some(snow) = post.snow {
                    assert!(
                        post.quiet.iter().all(|q| q.top() + 4.0 >= snow.bottom()),
                        "{what}: icons in the snow"
                    );
                }
            }
        }
    }

    #[test]
    fn it_is_the_approved_drawing_at_its_three_sizes() {
        for (window, wide, sign) in [
            (vec2(960.0, 660.0), 176.0, 43.0),
            (vec2(1920.0, 1080.0), 240.0, 62.0),
            (vec2(3440.0, 1440.0), 272.0, 70.0),
        ] {
            assert_eq!(width(window), wide);
            let post = lay(
                Rect::from_min_max(pos2(0.0, 36.0), pos2(wide, window.y)),
                window,
                &ALL,
                true,
                false,
            );
            assert_eq!(post.signs[0].height(), sign);
            assert!(post.buddy.is_some());
        }
    }

    #[test]
    fn every_page_lights_a_sign_or_an_icon() {
        assert_eq!(stands_under(Page::SnowRun, ""), Under::Games);
        assert_eq!(stands_under(Page::Levels, ""), Under::Buddy);
        assert_eq!(stands_under(Page::Hours, ""), Under::Settings);
        assert_eq!(stands_under(Page::Feature(3), "send"), Under::Files);
        assert_eq!(stands_under(Page::Feature(4), "winutil"), Under::Settings);
    }
}
