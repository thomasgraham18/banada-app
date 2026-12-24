//! The village's projects: each with its pot, who chipped in and the chips,
//! or what a built one does.

use super::*;

const ART: f32 = 170.0;
const CHIP: f32 = 54.0;
const BETWEEN: (f32, f32) = (60.0, 34.0);

/// What one project's card says.
struct Card {
    project: Project,
    built: bool,
    pot: Option<Pot>,
    /// Who chipped in; empty on a built one with nobody to name.
    names: String,
    /// Under the chips: how a chip went, or why some can't be pressed.
    note: Option<String>,
    /// The wishing hole, once built: the wish, or why no toss.
    wish: Option<Vec<String>>,
}

impl Card {
    fn of(project: Project, desk: &Desk) -> Card {
        let save = desk.igloo.get();
        let built = save.village.built(project);
        let pot = desk.village.pot(project);
        let names = names_line(pot.as_ref().filter(|p| !built || !p.names.is_empty()));
        let note = (!built)
            .then(|| {
                desk.village.chip_status(save, project).or_else(|| {
                    // A closed site is said once, over the cards.
                    desk.village.closed_words().is_none().then(|| purse_words(project, pot.as_ref(), save.shells.up_to_u32())).flatten()
                })
            })
            .flatten();
        let wish = (built && project == Project::Wish).then(|| {
            let short = Shells::from(WISH_PRICE).saturating_sub(save.shells);
            if save.today.wished {
                let line = save.village.last_wish.and_then(|i| WISHES.get(usize::from(i)));
                line.map(|l| (*l).to_owned()).into_iter().chain(["One wish a day.".to_owned()]).collect()
            } else if !short.is_zero() {
                vec![format!("{} more to go.", short.count())]
            } else {
                vec![]
            }
        });
        Card { project, built, pot, names, note, wish }
    }

    fn tall(&self, ui: &egui::Ui, fit: Fit, wide: f32) -> f32 {
        let mut tall = 44.0 + 32.0 + lines(ui, fit, 23.0, wide, rules::about_project(self.project));
        if !self.built {
            tall += 22.0 + CHIP + 16.0;
            if let Some(note) = &self.note {
                tall += 30.0 + lines(ui, fit, 20.0, wide, note);
            }
        }
        if let Some(wish) = &self.wish {
            tall += 16.0 + CHIP + wish.iter().map(|w| 30.0 + lines(ui, fit, 20.0, wide, w)).sum::<f32>();
        }
        if !self.names.is_empty() {
            tall += 34.0 + lines(ui, fit, 20.0, wide, &self.names);
        }
        tall.max(ART)
    }

    #[allow(clippy::too_many_arguments)]
    fn show(&self, ui: &mut egui::Ui, fit: Fit, desk: &mut Desk, x: f32, y: f32, width: f32, height: f32) {
        let project = self.project;
        let painter = ui.painter().clone();
        let goal = project.pot();
        let full = if self.built { 1.0 } else { share(project, self.pot.as_ref()) };
        // Fainter until it is nearer.
        let mut shown = painter.clone();
        shown.multiply_opacity(0.45 + 0.55 * full);
        village_art::paint_fit(&shown, Piece::Project(project), fit.rect(x, y + height / 2.0 - 75.0, ART - 20.0, 140.0), glow(desk));

        let left = x + ART + 8.0;
        let wide = width - ART - 8.0;
        let mut at = y + 22.0;
        let right = if self.built { "Built".to_owned() } else { pot_words(project, self.pot.as_ref()) };
        let figures = if self.built {
            fit.label(&painter, left + wide, at, Align::Max, 19.0, kit::pal::mint(), &right)
        } else {
            fit.words(&painter, left + wide, at, Align::Max, mono_bold, 23.0, 0.0, kit::pal::warm_white(), wide * 0.55, &right)
        };
        named(ui, figures, &format!("{}-pot", project.word()), &format!("{}: {right}", project.label()));
        let room = wide - figures.width() / fit.k - 16.0;
        let name = fit.words(&painter, left, at, Align::Min, text_strong, 28.0, 0.0, kit::pal::warm_white(), room, project.label());
        named(ui, name, project.word(), project.label());
        at += 40.0;
        at += said(ui, fit, left, at, Align::Min, 23.0, kit::pal::text_body(), wide, rules::about_project(project)) + 32.0;

        let mut mine = own(ui, project.word());
        if !self.built {
            fit.progress(&painter, fit.rect(left, at, wide, 6.0), share(project, self.pot.as_ref()), kit::pal::mint());
            at += 22.0;
            debug_assert!(goal > 0);
            let chips = chips(project, self.pot.as_ref());
            // As wide as their words need, sharing what there is.
            let weights = [1.0, 1.0, 1.15, 2.0];
            let gap = 8.0;
            let each = ((wide - gap * 3.0) / weights.iter().sum::<f32>()).min(80.0);
            let mut chip_x = left;
            for ((words, how, shells), weight) in chips.into_iter().zip(weights) {
                let accessible = format!("Chip in {how} for {}", project.label());
                let parts = [Part::Words(words)];
                let mut button = Button::outline(&accessible, &parts, kit::accent());
                button.enabled = desk.village.can_chip(desk.igloo.get(), project, shells);
                if fit.button(&mut mine, fit.rect(chip_x, at, each * weight, CHIP), &button).clicked() && desk.village.chip(desk.igloo, project, shells) {
                    mine.ctx().request_repaint();
                }
                chip_x += each * weight + gap;
            }
            at += CHIP + 30.0;
            if let Some(note) = &self.note {
                let good = note == Note::Chipped.words() || note == Note::Topped.words();
                let color = if good { kit::pal::mint() } else { kit::pal::muted() };
                at += said(ui, fit, left, at, Align::Min, 20.0, color, wide, note) + 30.0;
            }
        }
        if let Some(wish) = &self.wish {
            let price = Shells::from(WISH_PRICE);
            let accessible = format!("Toss a shell, {} shells", price.words());
            let amount = price.short();
            let parts = [Part::Words("Toss a shell"), Part::Picture(Sticker::Shell, 26.0), Part::Words(&amount)];
            let save = desk.igloo.get();
            let mut button = Button::outline(&accessible, &parts, kit::accent());
            button.enabled = !save.today.wished && save.shells >= price;
            if fit.button(&mut mine, fit.rect(left, at - 8.0, 300.0_f32.min(wide), CHIP), &button).clicked() {
                // Any number will do for which line.
                let roll = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 1000);
                desk.igloo.update(|s| rules::wish(s, roll));
                mine.ctx().request_repaint();
            }
            at += CHIP + 20.0;
            for words in wish {
                at += said(ui, fit, left, at, Align::Min, 20.0, kit::pal::warm_white(), wide, words) + 30.0;
            }
        }
        if !self.names.is_empty() {
            said(ui, fit, left, at + 4.0, Align::Min, 20.0, kit::pal::muted(), wide, &self.names);
        }
    }
}

pub(super) fn show(ui: &mut egui::Ui, fit: Fit, at: Columns, desk: &mut Desk, y: f32, lowest: f32) -> f32 {
    let painter = ui.painter().clone();
    let width = at.left;
    let columns = if at.small { 1 } else if width < 1900.0 { 2 } else { 3 };
    let each = (width - BETWEEN.0 * (columns - 1) as f32) / columns as f32;
    let cards: Vec<Card> = Project::ALL.iter().map(|p| Card::of(*p, desk)).collect();
    let rows: Vec<f32> = cards.chunks(columns).map(|row| row.iter().map(|c| c.tall(ui, fit, each - ART - 8.0)).fold(0.0, f32::max)).collect();
    let closed = desk.village.closed_words();
    let tall = rows.iter().map(|r| r + BETWEEN.1).sum::<f32>() + if closed.is_some() { 50.0 } else { 0.0 };
    let mut y = y + ((lowest - y - tall) / 2.0).max(0.0);
    if let Some(words) = closed {
        said(ui, fit, 0.0, y + 18.0, Align::Min, 24.0, kit::pal::muted(), width, words);
        y += 50.0;
    }
    for (row, height) in cards.chunks(columns).zip(rows) {
        for (i, card) in row.iter().enumerate() {
            let x = i as f32 * (each + BETWEEN.0);
            card.show(ui, fit, desk, x, y, each, height);
            painter.hline(fit.pos(x, 0.0).x..=fit.pos(x + each, 0.0).x, fit.pos(0.0, y + height + BETWEEN.1 / 2.0).y, Stroke::new(1.0, kit::look().line_soft));
        }
        y += height + BETWEEN.1;
    }
    y
}
