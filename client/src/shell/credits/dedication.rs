//! The last thing on the credits page: a dedication that builds itself from
//! falling blocks the first time it is seen, then lights up letter by letter.
//! The letters hop when pointed at. It is there for friends to come across.

use eframe::egui::{self, pos2, vec2, Color32, Id, Pos2, Rect, Sense};

use banada_ui::{self as kit, pieces::Size, script, smooth};

use super::cubes::{corners, kept, put, seams, View, PLAIN};
use crate::shell::simple::vox::{light, Block, Blocks, Camera, Look, Pen, CORAL, ICE, SNOW, WARM};

const WORDS: &str = "The Boys of Banada";
const DEEP: i32 = 2;
/// Seconds: one block's fall, from letter to letter, and before the first.
const FALL: f32 = 0.42;
const APART: f32 = 0.13;
const FIRST: f32 = 0.5;
/// How long a letter's hop takes.
const HOP: f32 = 0.45;

fn rows(letter: char) -> [&'static str; 7] {
    match letter {
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'h' => ["#...", "#...", "###.", "#..#", "#..#", "#..#", "#..#"],
        'e' => ["....", "....", ".##.", "#..#", "####", "#...", ".###"],
        'o' => ["....", "....", ".##.", "#..#", "#..#", "#..#", ".##."],
        'y' => ["....", "....", "#..#", "#..#", ".###", "...#", ".##."],
        's' => ["....", "....", ".###", "#...", ".##.", "...#", "###."],
        'f' => [".##", "#..", "###", "#..", "#..", "#..", "#.."],
        'n' => ["....", "....", "###.", "#..#", "#..#", "#..#", "#..#"],
        'a' => ["....", "....", ".##.", "...#", ".###", "#..#", ".###"],
        'd' => ["...#", "...#", ".###", "#..#", "#..#", "#..#", ".###"],
        _ => [""; 7],
    }
}

struct Letter {
    /// Where it starts, and how wide it is, in blocks.
    x: f32,
    wide: f32,
    cells: Vec<[i32; 2]>,
    color: Color32,
}

impl Letter {
    fn middle(&self) -> f32 {
        self.x + self.wide / 2.0
    }
}

/// The letters, centred on 0, and how wide they are together.
fn letters() -> (Vec<Letter>, f32) {
    let (mut x, mut out, mut color) = (0, Vec::new(), WARM);
    for (at, letter) in WORDS.char_indices() {
        if letter == ' ' {
            x += 3;
            continue;
        }
        if WORDS[at..].starts_with("Banada") {
            color = CORAL;
        }
        let rows = rows(letter);
        let cells = (0..).zip(rows).flat_map(|(down, row)| (0..).zip(row.bytes()).filter(|(_, on)| *on == b'#').map(move |(i, _)| [i, 6 - down])).collect();
        let wide = rows[0].len() as i32;
        out.push(Letter { x: x as f32, wide: wide as f32, cells, color });
        x += wide + 2;
    }
    let all = (x - 2) as f32;
    out.iter_mut().for_each(|l| l.x -= all / 2.0);
    (out, all)
}

/// The slab of ice they stand on, with a little snow at its ends.
fn ground(wide: i32) -> Blocks {
    let mut out = Blocks::new(1.0, [-wide as f32 / 2.0, -2.0, -4.0]);
    let block = |cell, color, fill| Block { cell, color, fill, lit: 0.0 };
    for (x, z) in (0..wide).flat_map(|x| (0..8).map(move |z| (x, z))) {
        let end = x.min(wide - 1 - x);
        if end < 1 && !(2..=5).contains(&z) {
            continue;
        }
        out.put(block([x, 1, z], ICE, 1.9));
        if end > 1 && (z == 6 || end == 2 && (1..7).contains(&z)) {
            out.put(block([x, 0, z], ICE, 1.5));
        }
    }
    let far = wide - 1;
    for (x, z, high) in [(2, 5, 1), (3, 5, 2), (3, 6, 1), (far - 4, 5, 1), (far - 3, 5, 1), (far - 3, 6, 1), (far - 3, 4, 2)] {
        for y in 0..high {
            out.put(block([x, 2 + y, z], SNOW, 2.4));
        }
    }
    out
}

/// Down fast, then the smallest bounce.
fn fall(t: f32) -> f32 {
    if t < 0.72 { (t / 0.72).powi(2) } else { 1.0 - ((t - 0.72) / 0.28 * std::f32::consts::PI).sin() * 0.045 }
}

/// How lit a letter is, `t` seconds after its light was switched on.
fn flicker(t: f32) -> f32 {
    match t {
        t if t < 0.0 => 0.0,
        t if t < 0.08 => 1.0,
        t if t < 0.16 => 0.2,
        t if t < 0.26 => 0.9,
        t if t < 0.33 => 0.45,
        _ => 1.0,
    }
}

/// One letter, `built` seconds since its first block fell, `on` of its light on.
fn letter(pen: &mut Pen, camera: &Camera, l: &Letter, line: f32, built: f32, on: f32) {
    let look = |color, front: bool| {
        let (fill, lit) = match (on > 0.0, front) {
            (true, true) => (3.4 * on, 0.2 + 0.66 * on),
            (true, false) => (2.1, 0.3 * on),
            // `faded` takes half of it away again.
            (false, _) => (3.4, 0.0),
        };
        move |cell| Block { cell, color, fill, lit }
    };
    let shade = if on > 0.0 { 0.0 } else { 0.5 };
    let pose = Look { line: line * 1.05, grid: 0.42, glow: if on > 0.0 { 1.25 } else { 0.2 }, clear: None, faded: shade };
    let mut rest = Blocks::new(1.0, [l.x, 0.0, -DEEP as f32 / 2.0]);
    for &[x, y] in &l.cells {
        let since = built - y as f32 * 0.075 - ((x * 7 + y * 3) % 5) as f32 * 0.018;
        let t = since / FALL;
        if t < 0.0 {
            continue;
        }
        let blocks = (0..DEEP).map(|z| look(l.color, z == DEEP - 1)([x, y, z]));
        if t >= 1.0 {
            blocks.for_each(|b| rest.put(b));
            continue;
        }
        let mut one = Blocks::new(1.0, [l.x, (1.0 - fall(t)) * 8.5, -DEEP as f32 / 2.0]);
        blocks.for_each(|b| one.put(b));
        // Out of the dark above.
        let seen = (t / 0.45).min(1.0);
        pen.blocks(&one.faces(&camera.turned([0.0; 3], 0.0)), Look { faded: 1.0 - (1.0 - shade) * seen, glow: pose.glow * seen, ..pose });
    }
    let faces = rest.faces(&camera.turned([0.0; 3], 0.0));
    pen.blocks(&faces, pose);
    if on > 0.0 {
        seams(pen, &faces, l.color, 0.42);
    }
}

/// What it remembers while the page is open.
#[derive(Clone, Default)]
struct Told {
    /// The last pass it was drawn in: a gap means the page was left.
    pass: u64,
    began: Option<f64>,
    hops: Vec<f64>,
    pointed: Option<usize>,
}

pub fn show(ui: &mut egui::Ui, size: Size) {
    let u = size.u;
    ui.add_space(size.px(56.0));
    let ctx = ui.ctx().clone();
    let id = Id::unique("credits dedication");
    let (mut letters, across) = letters();
    // The cream would be lost on a light page, and light can't be seen on it.
    let day = kit::look().light;
    if day {
        letters.iter_mut().filter(|l| l.color == WARM).for_each(|l| l.color = kit::accent());
    }
    let width = ui.available_width();
    let wide = width.min(size.px(1240.0));
    let high = (wide * 0.185).max(118.0);
    let head = size.px(38.0 * 1.1);
    let (all, response) = ui.allocate_exact_size(vec2(width, head - size.px(26.0) + high), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Dedicated to The Boys of Banada"));
    ui.add_space(size.px(34.0));
    let rect = Rect::from_min_max(pos2(all.center().x - wide / 2.0, all.bottom() - high), pos2(all.center().x + wide / 2.0, all.bottom()));

    let now = ui.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let mut told: Told = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if told.pass + 1 < pass {
        told = Told::default();
    }
    told.pass = pass;
    told.hops.resize(letters.len(), f64::MIN);
    let moves = smooth::watched(&ctx) && smooth::lively();
    let visible = ui.clip_rect().intersect(all);
    if told.began.is_none() && visible.height() >= all.height() * 0.7 {
        told.began = Some(now);
    }
    // The one thing on the page that isn't there at once.
    let since = if smooth::lively() { told.began.map_or(-1.0, |at| (now - at) as f32) } else { f32::MAX };
    let lights = FIRST + letters.len() as f32 * APART + 0.95;
    let done = lights + letters.len() as f32 * 0.07 + 0.9;

    let slab = ground(across as i32 + 14);
    let half = (across + 14.0) / 2.0;
    // The slab's outline: its corners are cut off, and it is narrower below.
    let mut points = corners([-half, -1.0, -2.0], [half, 0.0, 2.0]);
    points.extend(corners([1.0 - half, -1.0, -4.0], [half - 1.0, 0.0, 4.0]));
    points.extend(corners([2.0 - half, -2.0, -3.0], [half - 2.0, -1.0, 3.0]));
    points.extend([[-across / 2.0, 8.6, 2.0], [across / 2.0, 8.6, 2.0]]);
    let room = Rect::from_min_max(pos2(4.0, 14.0) * u, pos2(wide - 4.0 * u, high - 8.0 * u));
    let camera = View { turn: 0.0, up: 13.0, far: 135.0, look: [0.0, 3.0, 0.0] }.fit(&points, room);
    let ppp = ctx.pixels_per_point();
    let line = (wide / 900.0).max(1.0);
    let stamp = [wide, high, u, ppp, f32::from(u8::from(day))].map(f32::to_bits).to_vec();
    let painter = ui.painter().with_clip_rect(ui.clip_rect());

    // "Dedicated to", in the logo's hand.
    let galley = painter.layout_no_wrap("Dedicated to".to_owned(), size.font(script, 38.0), Color32::PLACEHOLDER);
    let at = pos2(all.center().x - galley.size().x / 2.0, all.top());
    let there = (since / 0.5).clamp(0.0, 1.0);
    if there > 0.0 && ui.is_rect_visible(all) {
        for _ in 0..2 {
            kit::paint::glow_galley(&painter, at, &galley, kit::pal::coral_glow().gamma_multiply(there));
        }
        painter.galley_with_override_text_color(at, galley, kit::pal::warm_white().gamma_multiply(there));
    }

    let floor = kept(&ctx, id.with("floor"), stamp.clone(), || {
        let mut pen = Pen::new(PLAIN, ppp);
        pen.blocks(&slab.faces(&camera.turned([0.0; 3], 0.0)), Look { line, grid: 0.3, glow: 1.0, clear: None, faded: 0.0 });
        pen.mesh
    });
    put(&painter, &floor, rect.min);

    // Which letter is pointed at; it hops as the pointer comes to it, or at a click.
    let over = response.hover_pos().and_then(|p| {
        let x = p.x - rect.left();
        letters.iter().position(|l| {
            let edge = |x: f32| camera.at([x, 3.0, DEEP as f32 / 2.0]).x;
            (edge(l.x - 0.5)..=edge(l.x + l.wide + 0.5)).contains(&x)
        })
    });
    if let Some(i) = over.filter(|_| moves && since >= done) {
        if response.clicked() || told.pointed != over && now - told.hops[i] > 0.5 {
            told.hops[i] = now;
        }
    }
    told.pointed = over;

    let on: Vec<f32> = (0..letters.len()).map(|i| flicker(since - lights - i as f32 * 0.07)).collect();
    let mut glow = Pen::new(PLAIN, ppp);
    let block = camera.at([1.0, 0.0, 0.0]).x - camera.at([0.0; 3]).x;
    for (l, on) in letters.iter().zip(&on).filter(|(_, on)| **on > 0.0) {
        glow.blob(camera.at([l.middle(), 0.0, 3.0]), vec2(5.0, 1.5) * block, light(l.color, 0.2 * on), 0.5);
        if !day {
            glow.blob(camera.at([l.middle(), 3.5, 0.0]), egui::Vec2::splat(6.9 * block), light(CORAL, 0.2 * on), 0.5);
        }
    }
    put(&painter, &glow.mesh, rect.min);

    let mut order: Vec<usize> = (0..letters.len()).collect();
    order.sort_by(|a, b| letters[*b].middle().abs().total_cmp(&letters[*a].middle().abs()));
    let mut hopping = false;
    for i in order {
        let l = &letters[i];
        let built = since - FIRST - i as f32 * APART;
        if built < 0.0 {
            continue;
        }
        if since < done {
            let mut pen = Pen::new(PLAIN, ppp);
            letter(&mut pen, &camera, l, line, built, on[i]);
            put(&painter, &pen.mesh, rect.min);
            continue;
        }
        let mesh = kept(&ctx, id.with(i), stamp.clone(), || {
            let mut pen = Pen::new(PLAIN, ppp);
            letter(&mut pen, &camera, l, line, f32::MAX, 1.0);
            pen.mesh
        });
        let hop = (now - told.hops[i]) as f32;
        let up = if moves && hop < HOP { (hop / HOP * std::f32::consts::PI).sin() * 1.5 * block } else { 0.0 };
        hopping |= up > 0.0 || hop < HOP;
        put(&painter, &mesh, rect.min - vec2(0.0, up));
        // Now and then a light walks along the words.
        let walk = (since - done) % 9.0 * 22.0 - 12.0 - (l.middle() + across / 2.0);
        let near = 1.0 - walk.abs() / 7.0;
        if moves && near > 0.0 {
            let mut pen = Pen::new(PLAIN, ppp);
            for &[x, y] in &l.cells {
                let (x, y) = (l.x + x as f32, y as f32);
                let corner = |a: f32, b: f32| -> Pos2 { camera.at([x + a, y + b, DEEP as f32 / 2.0]) };
                pen.shape(&[corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], Color32::WHITE.gamma_multiply(near * 0.55));
            }
            put(&painter, &pen.mesh, rect.min - vec2(0.0, up));
        }
    }
    let walking = (since - done) % 9.0 * 22.0 < across + 26.0;
    if moves && told.began.is_some() && ui.is_rect_visible(all) && (since < done || hopping || walking) {
        smooth::next(&ctx);
    } else if moves && told.began.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    ctx.data_mut(|d| d.insert_temp(id, told));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter has its blocks, and the last word is Banada's colour.
    #[test]
    fn the_words_can_be_built() {
        let (letters, wide) = letters();
        assert_eq!(letters.len(), WORDS.replace(' ', "").len());
        assert!(letters.iter().all(|l| l.cells.len() > 6));
        assert_eq!(letters.iter().filter(|l| l.color == CORAL).count(), "Banada".len());
        assert!((letters[0].x + wide / 2.0).abs() < 0.01, "centred");
        for (a, b) in letters.iter().zip(&letters[1..]) {
            assert!(b.x - a.x - a.wide >= 2.0, "letters keep apart");
        }
    }

    #[test]
    fn a_block_lands_and_a_light_stays_on() {
        assert_eq!((fall(0.0), flicker(-1.0), flicker(5.0)), (0.0, 0.0, 1.0));
        assert!((fall(1.0) - 1.0).abs() < 0.001);
    }
}
