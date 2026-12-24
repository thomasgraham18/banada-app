//! The pieces Banada Admin's pages are built from, in the look of the approved
//! drawing: outlines and hairlines, never filled boxes. Everything is a plain
//! flow-layout function that takes `ui` and a scale `k`, with the sizes of the
//! drawing (1rem = 10 units) and, where possible, its names. A page never
//! paints or picks colours of its own when a piece here does the job; a piece
//! that is missing is added here.
//!
//! See every piece: `cargo run -p banada-ui --example panes`.
//!
//! # A page
//!
//! ```no_run
//! # use banada_ui::panes::{self, Cell, Track::*, Tracks};
//! # fn draw(ui: &mut eframe::egui::Ui) {
//! panes::page(ui, "example", |ui, p| {
//!     let k = p.k;
//!     panes::bar(ui, p, |ui| panes::title(ui, p, "Evening"), |ui| {
//!         panes::lk(ui, k, "Check again");
//!     });
//!     let tracks = Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]);
//!     panes::grid(ui, p, "cols", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, i| match i {
//!         0 => panes::sec(ui, k, "Behind it", "", |ui| {
//!             panes::Row::new("Your PC shares the files").sub("Port 8787").dot(panes::MI).show(ui, k);
//!         }),
//!         1 => {
//!             panes::Card::new("Light\u{2019}s on", panes::MI).show(ui, p, |ui| panes::says(ui, k, "Friends can reach your site.", ""));
//!         }
//!         _ => panes::fade(ui, k, "Nothing else."),
//!     });
//! });
//! # }
//! ```
//!
//! # The pieces
//!
//! Scale and layout
//! - `page(ui, id, |ui, p: Page|)`: the whole page: margins, one scale from the window; large: columns scroll by themselves, small: the page scrolls as one.
//! - `Page { k, small, tight, wide }`, `Page::of(ui)`, `window_scale(ctx) -> K` (for things outside a page).
//! - `grid(ui, p, id, &Tracks, &[Cell], |ui, column|)`: columns. `Tracks::new(large).wide(..).small(..).tight(..)` of `Track::Fr(weight)` / `Track::Fix(units)`; `Cell::scroll()`, `full()` (a card fills it), `span()` (a whole row in a small window).
//! - `split(ui, k, n, gap, |ui, i|)`: `n` equal parts side by side (the drawing's `.fs`, `.duo`, `.two2`).
//! - `bt(ui, k, |ui|)`: buttons in a wrapping row; `acts(ui, k, |ui|)`: the same, at the right.
//!
//! The head of a page
//! - `bar(ui, p, |ui| left, |ui| right)`: the line at the top, actions at the right.
//! - `places(ui, p, &[Place], chosen) -> Option<usize>`: tabs with a sticker, words and a count.
//! - `title(ui, p, words)`: the script title. `seg(..)` also serves as plain tabs.
//!
//! Lists and text
//! - `sec(ui, k, title, side, |ui|)`, `sec_with(ui, k, title, |ui| action, |ui| body)`: a section under its cyan head.
//! - `Row::new(name)` with `.sub(..)`, `.tail(words, colour)`, `.sticker(..)`, `.dot(..)`, `.buddy(..)`, `.number(..)`, `.value(..)`, `.clickable()`, `.on(..)`, `.thin()`, `.indent(n)`, `.tint(..)`; `.show(ui, k)` or `.show_with(ui, k, |ui| right) -> Response`.
//! - `st(ui, k, colour, words)`, `dot(painter, k, at, colour)`, `value(ui, k, words, colour)`, `tag(ui, k, words, colour)`.
//! - `say(ui, k, units, colour, words)`, `fade`, `note`, `lab`, `quote`, `says(ui, k, words, muted)`.
//! - `stats(ui, k, &[(value, label, colour)])`, `steps(ui, k, &[(words, time)], at, bad)`, `trk(ui, k, part, colour)`, `spark(ui, k, &[f32], most, colour)`, `gauge(..)`.
//! - `empty(ui, k, sticker, title, line)`, `loading(ui, k, words)`, `hair(ui, k)`, `gap(ui, k, units)`.
//!
//! Controls (each has a name for screen readers and works by keyboard)
//! - `btn(ui, k, Btn, words) -> Response`, `btn_big`, `btn_tall` (a card's full-width button), `button(..)` for another name or size.
//! - `cta(ui, k, Cta::{Large, Small, Full}, words, enabled)`: the page's one coral button.
//! - `lk(ui, k, words)`, `lk_in(ui, k, colour, words)`.
//! - `sw(ui, k, &mut bool, name, sub)`, `seg(ui, k, words, chosen) -> Option<usize>`, `seg_fill`, `toggle(ui, k, on, words)`.
//! - `field(ui, k, label, &mut String, hint)`, `area(.., rows)`, `password(..)`, `input(ui, k, &mut String, Field)`.
//! - `pick(ui, k, label, &[impl AsRef<str>], chosen) -> Option<usize>`, `slide(ui, k, label, &mut f64, range, step, unit)`.
//! - `srch(ui, k, &mut String, hint, |ui| after)`, `cmd(ui, k, &mut String, hint, button) -> bool`.
//!
//! Big pieces
//! - `Card::new(title, colour)` with `.art(Art::..)`, `.title_size(..)`, `.centred()`, `.sub(..)`, `.art_high(..)`; `.show(ui, p, |ui| foot)`, `.show_with(ui, p, |ui| top_right, |ui| foot)`.
//! - `stops(ui, p, &[Stop], &[lit], |ui, i| acts)`: three stops with arrows.
//! - `scene(ui, p, &[Stand]) -> Option<usize>`: Today's village.
//! - `doing(ui, k, &[Do]) -> Option<usize>`, `games(ui, k, &[Game]) -> Option<usize>`, `style::tiles` for smaller ones.
//! - `log(ui, k, id, height, boxed, |ui|)`, `log_line(ui, k, time, words, colour)`, `chat(..)`, `reactions(..)`, `motd(..)`, `disc(..)`.
//! - `drop_zone(ui, k, sticker, title, line) -> Response`, `tl(ui, k, &[Tick], chosen) -> Option<usize>`.
//!
//! Over the page
//! - `warn(ui, k, colour, words, |ui| buttons)`: the strip.
//! - `ask(ctx, k, title, colour, wide, |ui|) -> bool`: the one pop-up; true when Esc or a click outside closes it.
//! - `Toast`: `toast.say(words, bad)` anywhere, `toast.show(ctx, k)` once a frame.

pub mod art;
mod bar;
mod big;
mod card;
mod grid;
mod input;
mod list;
mod meter;
mod over;
mod page;
mod slide;
pub mod style;
mod talk;

pub use bar::*;
pub use big::*;
pub use card::*;
pub use grid::*;
pub use input::*;
pub use list::*;
pub use meter::*;
pub use over::*;
pub use page::*;
pub use slide::*;
pub use talk::*;
pub use style::{faint, Btn, K, AM, BACK, CO, CY, EDGE, EMPTY, ER, MI, MUT, SEP, TX, VI};
