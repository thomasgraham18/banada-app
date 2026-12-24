//! A Polar Pulse ride as a picture: the sky, the ice with its beat marks,
//! what is in the way, the buddy on its floe, and the numbers on top.

use super::{
    pulse::{Phase, Ride, OUCH},
    *,
};
use crate::games::pulse::{
    level::{nights, Ground, Night, Thing},
    world::{World, BED, BLOCK, CELL, SEA, SPEED},
};
use banada_core::buddy::Glow;
use kit::sprite::Pose;

/// Where the buddy is on screen, in scene units from the left.
const BUDDY_X: f32 = 270.0;
/// The scene is this wide; its height follows the window.
const WIDTH: f32 = 1184.0;

/// From world units (ticks and heights) to the screen.
struct View<'a> {
    painter: Painter,
    rect: Rect,
    /// Points per unit.
    k: f32,
    /// The tick the buddy is at, with its fraction.
    now: f32,
    camera: f32,
    night: &'a Night,
    ride: &'a Ride,
}

pub fn draw(ui: &egui::Ui, rect: Rect, ride: &Ride, desk: &Desk) {
    let night = &nights()[ride.night];
    kit::paint::neon_rect(
        ui.painter(),
        rect,
        1.0,
        kit::accent().gamma_multiply(0.4),
        0.4,
    );
    // The clock is up to a tick further than the world: draw it in between.
    let part = match ride.phase {
        Phase::Riding if ride.wait <= 0.0 && ride.world.tick > 0 => {
            ((ride.clock * night.ticks_a_second()) - f64::from(ride.world.tick)).clamp(0.0, 1.0)
                as f32
        }
        _ => 1.0,
    };
    let height = ride.before + (ride.world.y - ride.before) * part;
    let v = View {
        painter: ui
            .painter()
            .with_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect())),
        rect,
        k: rect.width() / WIDTH,
        now: ride.world.tick as f32 - 1.0 + part,
        camera: ride.camera,
        night,
        ride,
    };
    v.sky();
    v.ground();
    v.beat();
    v.things();
    v.pearls(desk.igloo.get());
    v.buddy(desk, height);
    v.numbers(desk.igloo.get());
    v.words(desk.igloo.get());
}

fn cyan() -> Color32 {
    art::glow_color(Glow::Cyan)
}

fn block(ground: Ground) -> f32 {
    if let Ground::Ice(h) = ground {
        f32::from(h) * BLOCK
    } else {
        0.0
    }
}

impl View<'_> {
    fn x(&self, tick: f32) -> f32 {
        self.rect.left() + (BUDDY_X + (tick - self.now) * SPEED) * self.k
    }

    fn y(&self, height: f32) -> f32 {
        self.rect.center().y + (self.camera - height) * self.k
    }

    fn at(&self, tick: f32, height: f32) -> Pos2 {
        pos2(self.x(tick), self.y(height))
    }

    /// The first and last cell on screen.
    fn cells(&self) -> (usize, usize) {
        let last = self.night.ground.len() - 1;
        let cell =
            |units: f32| (((self.now + units / SPEED) / CELL as f32).max(0.0) as usize).min(last);
        (cell(-BUDDY_X - 80.0), cell(WIDTH - BUDDY_X + 80.0))
    }

    /// The same as ticks.
    fn span(&self) -> std::ops::Range<u32> {
        let (first, last) = self.cells();
        first as u32 * CELL..(last as u32 + 1) * CELL
    }

    /// A glowing line, cheaper than `neon_line`: there are many.
    fn line(&self, from: Pos2, to: Pos2, width: f32, color: Color32) {
        for (extra, alpha) in [(6.0, 0.10), (2.5, 0.22), (0.0, 1.0)] {
            self.painter.line_segment(
                [from, to],
                Stroke::new((width + extra) * self.k, color.gamma_multiply(alpha)),
            );
        }
    }

    /// Something solid in the way.
    fn shape(&self, points: Vec<Pos2>, color: Color32) {
        self.painter.add(egui::Shape::closed_line(
            points.clone(),
            Stroke::new(8.0 * self.k, color.gamma_multiply(0.10)),
        ));
        self.painter.add(egui::Shape::convex_polygon(
            points.clone(),
            kit::look().ground,
            Stroke::NONE,
        ));
        self.painter.add(egui::Shape::closed_line(
            points,
            Stroke::new(2.2 * self.k, color),
        ));
    }

    /// Stars and two aurora lines, far away: they drift slowly.
    fn sky(&self) {
        let (w, h, k) = (self.rect.width(), self.rect.height(), self.k);
        for i in 0..40u32 {
            // Spread out, but the same every time.
            let spread = |salt: u32| {
                let x = (i + 1).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
                let x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
                ((x ^ (x >> 13)) % 1000) as f32 / 1000.0
            };
            let x = (spread(389) * w - self.now * k * 0.10).rem_euclid(w);
            let y = spread(613) * h * 0.5 + self.camera * k * 0.04;
            let color = kit::pal::warm_white().gamma_multiply(0.25 + 0.4 * spread(149));
            self.painter.circle_filled(
                self.rect.min + vec2(x, y),
                (0.8 + spread(71)) * k.max(0.7),
                color,
            );
        }
        for (dy, color, speed) in [
            (0.16, kit::pal::mint(), 0.0013),
            (0.23, kit::pal::violet(), 0.0017),
        ] {
            let line: Vec<Pos2> = (0..=30)
                .map(|i| {
                    let x = i as f32 / 30.0;
                    let wave = (x * 7.0 + self.now * speed).sin()
                        + 0.5 * (x * 13.0 - self.now * 0.0014).sin();
                    self.rect.min + vec2(x * w, h * dy + (wave * 16.0 + self.camera * 0.06) * k)
                })
                .collect();
            self.painter.add(egui::Shape::line(
                line.clone(),
                Stroke::new(7.0 * k, color.gamma_multiply(0.07)),
            ));
            self.painter.add(egui::Shape::line(
                line,
                Stroke::new(1.6 * k, color.gamma_multiply(0.45)),
            ));
        }
    }

    /// Ice, water and open air.
    fn ground(&self) {
        let (first, last) = self.cells();
        let cell = CELL as f32;
        let end = self.night.ground.len();
        // The ice before the first bar and after the last goes on.
        if first == 0 {
            self.line(
                self.at(-200.0, 0.0),
                self.at(0.0, 0.0),
                3.0,
                kit::pal::violet(),
            );
        }
        if last + 1 == end {
            self.line(
                self.at(end as f32 * cell, 0.0),
                self.at(end as f32 * cell + 200.0, 0.0),
                3.0,
                kit::pal::violet(),
            );
        }
        let hole = |tick: f32| {
            self.night
                .things
                .iter()
                .any(|(t, thing)| *thing == Thing::Hole && (*t as f32 - tick).abs() < 0.5)
        };
        for i in first..=last {
            let (from, to) = (i as f32 * cell, (i + 1) as f32 * cell);
            let here = self.night.ground[i];
            let next = self
                .night
                .ground
                .get(i + 1)
                .copied()
                .unwrap_or(Ground::Ice(0));
            if let Ground::Ice(h) = here {
                // Around a thaw hole the ice stops.
                const HALF: f32 = 32.0 / SPEED;
                let a = if hole(from) { from + HALF } else { from };
                let b = if hole(to) { to - HALF } else { to };
                self.line(
                    self.at(a, block(here)),
                    self.at(b, block(here)),
                    3.0,
                    kit::pal::violet(),
                );
                // Faint blocks under raised ice.
                for step in 0..h {
                    let y = f32::from(step) * BLOCK;
                    self.painter.line_segment(
                        [self.at(from, y), self.at(to, y)],
                        Stroke::new(self.k, kit::pal::violet().gamma_multiply(0.16)),
                    );
                }
            } else {
                let sea = if here == Ground::Water { 0.0 } else { SEA };
                let waves: Vec<Pos2> = (0..=6)
                    .map(|n| {
                        let t = from + cell * n as f32 / 6.0;
                        self.at(t, sea + 3.0 * (t * 0.13).sin())
                    })
                    .collect();
                self.painter.add(egui::Shape::line(
                    waves,
                    Stroke::new(2.0 * self.k, cyan().gamma_multiply(0.75)),
                ));
                if here == Ground::Water {
                    self.line(
                        self.at(from, BED),
                        self.at(to, BED),
                        2.0,
                        kit::pal::violet().gamma_multiply(0.8),
                    );
                }
            }
            // The side of a block, a hole or a cliff.
            let deep = |g: Ground| match g {
                Ground::Ice(_) => block(g),
                Ground::Water => BED,
                Ground::Air => SEA - 200.0,
            };
            if deep(here) != deep(next) {
                self.line(
                    self.at(to, deep(here)),
                    self.at(to, deep(next)),
                    3.0,
                    kit::pal::violet(),
                );
            }
        }
    }

    /// A small mark on every beat, and an arrow where a press belongs.
    fn beat(&self) {
        let span = self.span();
        let beat = 2 * CELL;
        let k = self.k;
        for t in (span.start.div_ceil(beat) * beat..span.end).step_by(beat as usize) {
            let ground = self.night.ground_at(t);
            if matches!(ground, Ground::Ice(_)) {
                let at = self.at(t as f32, block(ground));
                self.painter.line_segment(
                    [at + vec2(0.0, 5.0 * k), at + vec2(0.0, 13.0 * k)],
                    Stroke::new(1.5 * k, kit::pal::violet().gamma_multiply(0.45)),
                );
            }
        }
        let start = self.night.cues.partition_point(|c| *c < span.start);
        for c in self.night.cues[start..]
            .iter()
            .take_while(|c| span.contains(c))
        {
            let ground = self.night.ground_at(*c);
            // In the air: under the way through.
            let level = if ground == Ground::Air {
                self.night.path[*c as usize] - 26.0
            } else {
                block(ground)
            };
            let close = (1.0 - (*c as f32 - self.now).abs() / 14.0).max(0.0);
            let color = kit::pal::violet().lerp_to_gamma(kit::pal::warm_white(), close);
            let size = (6.0 + 3.0 * close) * k;
            let tip = self.at(*c as f32, level) + vec2(0.0, 6.0 * k);
            self.painter.add(egui::Shape::convex_polygon(
                vec![
                    tip,
                    tip + vec2(size, size * 1.6),
                    tip + vec2(-size, size * 1.6),
                ],
                color,
                Stroke::NONE,
            ));
        }
    }

    fn things(&self) {
        let span = self.span();
        let k = self.k;
        let start = self.night.things.partition_point(|(t, _)| *t < span.start);
        for (t, thing) in self.night.things[start..]
            .iter()
            .take_while(|(t, _)| span.contains(t))
        {
            let ground = self.night.ground_at(*t);
            let foot = self.at(*t as f32, block(ground));
            match thing {
                Thing::Spikes(n) => {
                    let left = foot.x - f32::from(*n) * 9.0 * k;
                    for i in 0..*n {
                        let x = left + 18.0 * k * f32::from(i);
                        let tall = if i % 2 == 1 { 48.0 } else { 38.0 } * k;
                        self.shape(
                            vec![
                                pos2(x, foot.y),
                                pos2(x + 9.0 * k, foot.y - tall),
                                pos2(x + 18.0 * k, foot.y),
                            ],
                            cyan(),
                        );
                    }
                }
                Thing::Hole => {
                    // Dark water with a little steam.
                    let r = 32.0 * k;
                    let bowl = vec![
                        foot + vec2(-r, 0.0),
                        foot + vec2(-r * 0.7, 11.0 * k),
                        foot + vec2(r * 0.7, 11.0 * k),
                        foot + vec2(r, 0.0),
                    ];
                    self.painter
                        .add(egui::Shape::line(bowl, Stroke::new(2.0 * k, cyan())));
                    for dx in [-0.35, 0.05, 0.42] {
                        let from = foot + vec2(dx * r, 2.0 * k);
                        let steam: Vec<Pos2> = (0..5)
                            .map(|i| {
                                from + vec2(
                                    3.0 * (i as f32 * 1.9 + dx * 9.0).sin(),
                                    -7.0 * i as f32,
                                ) * k
                            })
                            .collect();
                        self.painter.add(egui::Shape::line(
                            steam,
                            Stroke::new(1.3 * k, cyan().gamma_multiply(0.45)),
                        ));
                    }
                }
                Thing::Gate(low, high) => {
                    let water = ground == Ground::Water;
                    // As wide as what the buddy may not touch, less at the ends.
                    let half = 18.0 * k;
                    let (top, bottom) = if water {
                        (0.0, BED)
                    } else {
                        (self.camera + 700.0, SEA)
                    };
                    let x = foot.x;
                    if *high < top {
                        // An icicle.
                        let (up, tip) = (self.y(top), self.y(*high));
                        let side = tip - 14.0 * k;
                        self.shape(
                            vec![
                                pos2(x - half, up),
                                pos2(x + half, up),
                                pos2(x + half * 0.55, side),
                                pos2(x, tip),
                                pos2(x - half * 0.55, side),
                            ],
                            cyan(),
                        );
                    }
                    if *low > bottom {
                        // A rock, or a tooth of ice out of the sea.
                        let (down, tip) = (self.y(bottom), self.y(*low));
                        let rock = vec![
                            pos2(x - half, down),
                            pos2(x - half * 0.75, tip + 9.0 * k),
                            pos2(x - half * 0.2, tip),
                            pos2(x + half * 0.6, tip + 4.0 * k),
                            pos2(x + half, down),
                        ];
                        self.shape(rock, if water { kit::pal::violet() } else { cyan() });
                    }
                }
            }
        }
    }

    /// Pearls, practice lanterns, and the igloo at the end.
    fn pearls(&self, save: &IglooSave) {
        let span = self.span();
        let k = self.k;
        let had = save
            .nights
            .get(self.ride.night)
            .map_or([false; 3], |n| n.pearls);
        for (i, (t, y)) in self.night.pearls.iter().enumerate() {
            if span.contains(t) && !self.ride.world.pearls[i] {
                igloo_art::paint_pearl(&self.painter, self.at(*t as f32, *y), 12.0 * k, had[i]);
            }
        }
        for lantern in self.ride.lanterns.iter().filter(|l| span.contains(&l.tick)) {
            igloo_art::paint_checkpoint(
                &self.painter,
                self.at(lantern.tick as f32, lantern.y),
                62.0 * k,
            );
        }
        if span.end >= self.night.len() {
            let w = 240.0 * k;
            let foot = self.at(self.night.len() as f32 - 14.0, 0.0);
            art::paint_run_igloo(
                &self.painter,
                Rect::from_min_size(
                    foot - vec2(0.0, w * 183.0 / 404.0),
                    vec2(w, w * 190.0 / 404.0),
                ),
            );
        }
    }

    fn buddy(&self, desk: &Desk, height: f32) {
        let (painter, k, w) = (&self.painter, self.k, &self.ride.world);
        let d = desk.dressed();
        let save = desk.igloo.get();
        let color = floe_color(save, &d);
        let ground = self.night.ground_at(w.tick);
        // The same size for everybody: it would not be fair.
        let size = 66.0 * k;
        let feet = self.at(self.now, height);
        if save.nights.get(self.ride.night).is_some_and(|n| n.aurora) {
            let points = self
                .ride
                .trail
                .iter()
                .enumerate()
                .map(|(i, y)| pos2(feet.x - (26.0 + i as f32 * SPEED) * k, self.y(y + 12.0)));
            super::market::trail(painter, points, k * 0.8);
        }
        let flat = Pose {
            scale: vec2(1.0, 0.62),
            ..Pose::default()
        };
        let mut pose = Pose::default();
        let mut foot = buddy::standing(&d, feet - vec2(0.0, 11.0 * k), size);
        // The floe lies on the line and the buddy stands on the floe. (Flattened,
        // its top is lower than where it is painted.)
        let floe = vec2(0.0, -19.5 * k);
        if let Phase::Crashed(t) = self.ride.phase {
            igloo_art::paint_floe(painter, feet + floe, 78.0 * k, color, flat);
            pose.angle = -1.1;
            foot = feet + vec2(-size * 0.3, -size * 0.25);
            // Snow flies.
            let t = if desk.moves {
                (t / OUCH).min(1.0) as f32
            } else {
                0.5
            };
            for i in 0..9 {
                let dir = Vec2::angled(-0.3 - i as f32 * 0.32);
                let flake = feet + (vec2(0.0, -20.0) + dir * (24.0 + 46.0 * t)) * k;
                painter.circle_stroke(
                    flake,
                    3.0 * k,
                    Stroke::new(
                        1.6 * k,
                        kit::pal::warm_white().gamma_multiply(0.9 - 0.6 * t),
                    ),
                );
            }
        } else if ground == Ground::Water {
            // The floe waits above; the buddy swims, nose where it is going.
            igloo_art::paint_floe(
                painter,
                pos2(feet.x, self.y(5.0)) + floe * 0.6,
                78.0 * k,
                color,
                flat,
            );
            let lean = (-w.v * 0.16).clamp(-0.45, 0.45);
            pose.angle = lean + if d.buddy.species.slides() { 0.0 } else { 0.9 };
            // Turned around its middle, not its feet.
            let middle = vec2(0.0, -size * 0.45);
            foot = feet
                - vec2(0.0, World::TALL * 0.5 * k)
                - egui::emath::Rot2::from_angle(pose.angle) * middle;
            for i in 0..3 {
                let up = (self.now * 0.9 + 21.0 * i as f32) % 60.0;
                let bubble = feet + vec2(-26.0 - 9.0 * i as f32, -28.0 - up) * k;
                painter.circle_stroke(
                    bubble,
                    (2.0 + i as f32) * k,
                    Stroke::new(1.2 * k, color.gamma_multiply(0.7 - up / 100.0)),
                );
            }
        } else {
            if !w.standing {
                let steep = if ground == Ground::Air { 0.075 } else { 0.028 };
                pose.angle = (-w.v * steep).clamp(-0.3, 0.3);
            }
            igloo_art::paint_floe(
                painter,
                feet + floe,
                78.0 * k,
                color,
                Pose {
                    angle: pose.angle,
                    ..flat
                },
            );
        }
        art::paint_buddy(painter, &d, foot, size, pose);
        // A ring for each press: mint on the beat.
        if let Some((t, on)) = w.last_press.filter(|_| !w.crashed) {
            let age = (self.now - t as f32) / 20.0;
            if (0.0..1.0).contains(&age) {
                let color = if on {
                    kit::pal::mint()
                } else {
                    kit::pal::muted()
                };
                let ring = Stroke::new(2.0 * k, color.gamma_multiply(0.7 * (1.0 - age)));
                painter.circle_stroke(feet - vec2(0.0, 22.0 * k), (34.0 + 26.0 * age) * k, ring);
            }
        }
    }

    fn label(&self, at: Pos2, right: bool, words: &str, size: f32, color: Color32) {
        let galley = self.painter.layout_job(kit::spaced_job(
            &words.to_uppercase(),
            mono(size),
            color,
            0.12,
        ));
        let at = if right {
            at - vec2(galley.size().x, 0.0)
        } else {
            at
        };
        // Icicles pass behind it.
        self.painter.rect_filled(
            Rect::from_min_size(at, galley.size()).expand2(vec2(4.0, 1.0)),
            0,
            kit::look().ground.gamma_multiply(0.85),
        );
        self.painter.galley(at, galley, color);
    }

    /// How far, how often, and how well on the beat.
    fn numbers(&self, save: &IglooSave) {
        let (painter, rect, ride, world) = (&self.painter, self.rect, self.ride, &self.ride.world);
        let mine = save.night(ride.night);
        let (from, to) = (
            rect.min + vec2(18.0, 18.0),
            pos2(rect.right() - 18.0, rect.top() + 18.0),
        );
        painter.line_segment([from, to], Stroke::new(3.0, kit::look().track));
        if world.tick > 0 {
            let along = world.tick as f32 / self.night.len() as f32;
            kit::paint::neon_line(
                painter,
                vec![from, from.lerp(to, along)],
                3.0,
                kit::accent(),
            );
        }
        if ride.had_best > 0 && !mine.cleared && !ride.practice {
            let x = egui::lerp(from.x..=to.x, ride.had_best as f32 / 100.0);
            painter.line_segment(
                [pos2(x, from.y - 5.0), pos2(x, from.y + 5.0)],
                Stroke::new(2.0, kit::pal::amber()),
            );
        }
        let what = if ride.practice {
            "practice, nothing counts".to_owned()
        } else {
            format!("try {}", mine.attempts)
        };
        self.label(
            rect.min + vec2(18.0, 30.0),
            false,
            &format!("{} · {what}", self.night.name),
            11.0,
            kit::pal::text_body(),
        );
        self.label(
            rect.min + vec2(18.0, 48.0),
            false,
            &format!("{} %", world.percent(self.night)),
            15.0,
            kit::pal::warm_white(),
        );
        for (i, _) in world.pearls.iter().enumerate().filter(|(_, have)| **have) {
            igloo_art::paint_pearl(
                painter,
                rect.min + vec2(100.0 + 20.0 * i as f32, 57.0),
                7.0,
                false,
            );
        }
        if self.night.ground_at(world.tick) == Ground::Air {
            let flaps = kit::plural(world.flaps as usize, "flap");
            self.label(
                rect.min + vec2(18.0, 72.0),
                false,
                &format!("{flaps} left"),
                11.0,
                kit::pal::text_body(),
            );
        }

        // The on-beat meter: violet while it could still be an Aurora clear.
        let right = rect.right() - 18.0;
        let color = match (world.streak, world.flawless()) {
            (0, _) => kit::pal::muted(),
            (_, true) => kit::pal::violet(),
            _ => kit::pal::mint(),
        };
        self.label(
            pos2(right, rect.top() + 30.0),
            true,
            &format!("On the beat x{}", world.streak),
            11.0,
            color,
        );
        for i in 0..12u32 {
            let x = right - 9.0 * (11 - i) as f32 - 6.0;
            let color = if world.streak > i {
                color
            } else {
                kit::look().track
            };
            painter.line_segment(
                [pos2(x, rect.top() + 52.0), pos2(x + 6.0, rect.top() + 52.0)],
                Stroke::new(4.0, color),
            );
        }
        if world.streak > 0 && world.flawless() && !ride.practice {
            self.label(
                pos2(right, rect.top() + 62.0),
                true,
                "Every one so far",
                10.0,
                kit::pal::violet(),
            );
        }
    }

    /// A box with a script line and a small one under it.
    fn say(&self, words: &str, small: &str, color: Color32) {
        let middle = pos2(
            self.rect.center().x,
            self.rect.top() + self.rect.height() * 0.32,
        );
        let galley = self
            .painter
            .layout_no_wrap(words.to_owned(), kit::script(38.0), color);
        let below = self.painter.layout_job(kit::spaced_job(
            &small.to_uppercase(),
            mono(12.0),
            kit::pal::text(),
            0.14,
        ));
        let size = vec2(
            galley.size().x.max(below.size().x) + 56.0,
            galley.size().y + below.size().y + 40.0,
        );
        let place = Rect::from_center_size(middle, size);
        // On the ground's colour, so nothing shines through the words.
        self.painter
            .rect_filled(place, 0, kit::look().ground.gamma_multiply(0.92));
        self.painter.rect_stroke(
            place,
            0,
            Stroke::new(1.0, kit::accent().gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
        self.painter.galley(
            pos2(middle.x - galley.size().x / 2.0, place.top() + 14.0),
            galley,
            color,
        );
        self.painter.galley(
            pos2(
                middle.x - below.size().x / 2.0,
                place.bottom() - 18.0 - below.size().y,
            ),
            below,
            kit::pal::text(),
        );
    }

    fn words(&self, save: &IglooSave) {
        let ride = self.ride;
        let mine = save.night(ride.night);
        let hint = |words: &str| {
            centred(
                &self.painter,
                pos2(self.rect.center().x, self.rect.bottom() - 18.0),
                words,
                11.0,
                kit::pal::text_body(),
                0.14,
            )
        };
        match ride.phase {
            Phase::Tuning => self.say("The band is tuning", "One moment", kit::pal::warm_white()),
            Phase::Paused => self.say(
                "Paused",
                "Space goes on after a short breath",
                kit::pal::warm_white(),
            ),
            Phase::Crashed(t) if t >= OUCH && !ride.practice => {
                let percent = ride.world.percent(self.night);
                let best = if percent > 0 && percent >= ride.had_best {
                    "a new best".to_owned()
                } else {
                    format!("best {} %", mine.best)
                };
                self.say(
                    &format!("{percent} %"),
                    &format!("{best} · Space to go again"),
                    kit::pal::warm_white(),
                );
            }
            Phase::Home(haul) => {
                let mut brings: Vec<String> = vec![];
                if !haul.shells.is_zero() {
                    brings.push(format!("+{} shells", haul.shells.words()));
                }
                if haul.pearls > 0 {
                    brings.push(kit::plural(haul.pearls as usize, "new pearl"));
                }
                if haul.jelly {
                    brings.push("an aurora jelly".into());
                }
                let words = match (ride.practice, brings.is_empty()) {
                    (true, _) => "Now for real?".to_owned(),
                    (_, true) => "No more shells for this today".to_owned(),
                    _ => brings.join(" · "),
                };
                let aurora = haul.jelly || ride.world.aurora(self.night);
                self.say(
                    if aurora { "Aurora clear!" } else { "Home!" },
                    &words,
                    if aurora {
                        kit::pal::mint()
                    } else {
                        kit::pal::warm_white()
                    },
                );
            }
            Phase::Riding if ride.wait > 0.0 => {
                self.say("Ready?", "Here it comes", kit::pal::warm_white())
            }
            Phase::Riding if ride.practice && ride.lanterns.is_empty() => {
                hint("C sets a checkpoint · X removes it")
            }
            // The first rides say what to press.
            Phase::Riding
                if mine.attempts <= 3 && !mine.cleared && ride.world.tick < 100 * CELL =>
            {
                hint(match self.night.ground_at(ride.world.tick + 4 * CELL) {
                    Ground::Ice(_) => "Space at each violet arrow hops",
                    Ground::Water => "Hold Space to rise, let go to sink",
                    Ground::Air => "Tap Space to flap",
                });
            }
            _ => {}
        }
    }
}
