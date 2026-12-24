//! What the friends' table says beside what lies on it: the words at the
//! seats and in Mr. Walrus's bubble, the result, the seal, and why there is no
//! table.

use super::*;

impl FriendsTable {
    pub(super) fn trouble(
        &mut self,
        ui: &mut egui::Ui,
        page: &Stage,
        problem: Problem,
    ) -> Option<Nav> {
        let line = match problem {
            Problem::SignedOut => "Sign in with Discord to sit at the friends' table. You can do that in Settings.",
            Problem::NotLetIn => "You're signed in, but not let in yet. This opens once you are.",
            Problem::NoCard => "Friends can't see your buddy, so it has no seat. Turn \"Who uses Banada\" back on in Settings.",
            Problem::SiteOff => "The server is off right now. A bet of yours comes back.",
            Problem::TooOld => "The server needs an update before this works.",
            Problem::TooMany => "Too many tries just now. Give it a minute.",
            Problem::Trouble => "Something went wrong at the server.",
        };
        let mut nav = None;
        top::column(ui, page, 720.0, |ui| {
            top::say(ui, page, line, 17.0, kit::pal::text());
            top::say(ui, page, "Solo works as always.", 15.0, kit::pal::muted());
            kit::centred_row(ui, "friends-trouble", |ui| {
                if matches!(problem, Problem::SignedOut | Problem::NoCard)
                    && top::button(
                        ui,
                        page,
                        "Open Settings",
                        "",
                        top::Weight::Other,
                        true,
                        190.0,
                        false,
                    )
                {
                    nav = Some(Nav::Go(Page::Settings));
                }
                if problem != Problem::SignedOut
                    && top::button(
                        ui,
                        page,
                        "Try again",
                        "",
                        top::Weight::Other,
                        true,
                        190.0,
                        false,
                    )
                {
                    self.service.retry();
                    ui.ctx().request_repaint();
                }
            });
        });
        nav
    }

    /// Once a visit while the bets go down, Mr. Walrus speaks of a friend's
    /// buddy.
    pub(super) fn walrus_aside(
        &mut self,
        ui: &egui::Ui,
        desk: &mut Desk,
        answer: &Answer,
        friends: &[Friend],
        time: f64,
    ) -> Option<String> {
        let busy = self.cloth.busy(answer);
        let quiet =
            !busy && !answer.over && !matches!(answer.phase, Phase::Asking | Phase::Picking);
        let aside = self.aside.line(quiet, time, || {
            let seated: Vec<_> = answer
                .seats
                .iter()
                .enumerate()
                .filter(|(i, c)| answer.me != Some(*i) && !c.you && !c.show && !c.gone)
                .filter_map(|(_, c)| friends.iter().find(|f| f.key == c.key))
                .map(|f| (f.card.buddy.species, f.card.name.clone()))
                .collect();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let line = tale::about_friends(
                &mut memories,
                &seated,
                desk.igloo.get().rank.is_master() && desk.igloo.get().envelope.is_some(),
            )?;
            desk.settings.update(|s| s.buddy.memories = memories);
            Some(line)
        });
        match aside {
            Some((line, left)) => {
                ui.ctx().request_repaint_after(left);
                Some(line.to_owned())
            }
            None => None,
        }
    }

    /// The seal's small word at the top left, and what became of the last
    /// round under it.
    pub(super) fn fair(&self, ui: &egui::Ui, felt: &Felt, answer: &Answer) {
        let p = &felt.places;
        let painter = ui.painter();
        let left = p.pick(24.0, 14.0);
        let style = felt::mono(p, p.pick(13.0, 11.5));
        let at = p.at(pos2(left, p.pick(24.0, 14.0)));
        let fair = top::words(
            painter,
            at,
            Align2::LEFT_CENTER,
            p.len(160.0),
            "Fair deal",
            &style,
            kit::pal::cyan(),
        );
        painter.hline(
            fair.x_range(),
            fair.bottom(),
            Stroke::new(1.0, kit::pal::cyan().gamma_multiply(0.5)),
        );
        ui.interact(fair.expand(4.0), ui.scope_id().with("fair"), Sense::hover())
            .on_hover_text(self.rules_words().join("\n"))
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Fair deal"));
        let (words, color, loud) = match self.verdict.filter(|v| v.0 == answer.round) {
            Some((_, Some(true))) => (
                "Checked: these cards match the seal",
                kit::pal::mint(),
                false,
            ),
            Some((_, Some(false))) => (
                "This round's cards don't match the seal",
                kit::pal::amber(),
                true,
            ),
            Some((_, None)) => ("This round couldn't be checked", kit::pal::muted(), false),
            None => return,
        };
        let style = felt::sans(p, p.pick(14.0, 12.0));
        // Short of the Walrus's doorway.
        let room = p.len((p.cx - p.arch - left - 16.0).max(150.0));
        let at = pos2(fair.left(), fair.bottom() + p.len(8.0));
        let r = top::paragraph(painter, at, Align2::LEFT_TOP, room, 2, words, &style, color);
        if loud {
            painter.rect_stroke(
                r.expand2(vec2(6.0, 2.0)),
                kit::radius::BUTTON,
                Stroke::new(1.5, color),
                egui::StrokeKind::Outside,
            );
        }
        top::named(ui, r, words);
    }

    /// How it ended: your headline, and what the whole table did.
    pub(super) fn result(&mut self, ui: &egui::Ui, felt: &Felt, desk: &Desk, answer: &Answer) {
        let p = &felt.places;
        let mine = answer.mine().filter(|c| !c.hands.is_empty());
        let head = mine.map(|chair| {
            let round = words::round_of(chair, answer);
            // The hand's own: the side bets have their sentence.
            let gain = chair.hand_gain().unwrap_or(0);
            let natural =
                round.hands.len() == 1 && rules::natural(&round.hands[0].cards) && gain > 0;
            let unit = round_unit(answer, chair);
            let fun = chair.fun;
            let chips = move |n: u32| {
                if fun {
                    n.to_string()
                } else {
                    rules::in_shells(n.into(), unit).short()
                }
            };
            let amount = rules::in_shells(gain.unsigned_abs(), unit).short();
            let surrendered =
                round.hands.len() == 1 && round.hands[0].outcome == Some(Outcome::Surrender);
            let title = match gain {
                _ if surrendered => "Surrendered".to_owned(),
                1.. if chair.fun => "You win, for fun".to_owned(),
                1.. if natural => format!("Blackjack! You win {amount}"),
                1.. => format!("You win {amount}"),
                0 => "Even".to_owned(),
                _ if chair.fun => "Walrus wins, for fun".to_owned(),
                _ => "Walrus wins".to_owned(),
            };
            let mut sentence = words::result_lines(&round, &chips).join(" ");
            let won: u32 = chair.sides.iter().map(|s| s.chips * s.pays).sum();
            if won > 0 && !chair.fun {
                sentence = format!("{sentence} Your side bets won {}.", chips(won));
            }
            let tone = match gain {
                1.. => labels::Tone::Win,
                0 => labels::Tone::Even,
                _ => labels::Tone::Lose,
            };
            (title, sentence, tone)
        });
        let bonus = answer.bonus.then(|| {
            let had = desk.igloo.get().today.table_bonuses >= BONUS_A_DAY && mine.is_some();
            let extra = if had {
                " You've had today's three."
            } else {
                ""
            };
            // Each is paid what their own village makes it.
            let bonus =
                economy::worth(desk.igloo.get(), economy::TABLE_BONUS_MINUTES, BONUS_SHELLS);
            format!(
                "The whole table beat the Walrus: +{} for you.{extra}",
                bonus.words()
            )
        });
        let head = head.or_else(|| {
            bonus
                .as_ref()
                .map(|_| ("All ahead".to_owned(), String::new(), labels::Tone::Win))
        });
        if let Some((title, sentence, tone)) = head {
            labels::headline(
                ui,
                p,
                &mut self.anim.scene,
                answer.round,
                &title,
                &sentence,
                tone,
            );
        }
        if let Some(words) = bonus {
            felt.waiting(ui, &words);
        }
    }
}

/// What Mr. Walrus says as the round goes: nothing the table doesn't show.
pub(super) fn walrus_says(cloth: &Cloth, answer: &Answer, bare: bool) -> &'static str {
    if bare {
        return "Mind the cold ones.";
    }
    let busy = cloth.busy(answer);
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    if busy || dealt && !answer.over {
        let mine = answer
            .me
            .filter(|&seat| !busy && cloth.lies(answer, seat))
            .and_then(|seat| Some((seat, answer.mine()?)));
        let turn = mine
            .filter(|(_, c)| !c.ready)
            .and_then(|(seat, c)| cloth.hands[seat].get(c.active()?));
        return match turn.map(|cards| rules::total(cards).0) {
            Some(0..=11) => "One more can't hurt you.",
            Some(12..=16) => "A tricky one. No hurry.",
            Some(_) => "Looks fine from here.",
            None => "Let me see...",
        };
    }
    let Some((chair, gain)) = answer.mine().and_then(|c| Some((c, c.hand_gain()?))) else {
        return "";
    };
    let only = |o| chair.hands.len() == 1 && chair.hands[0].outcome == Some(o);
    match gain {
        1.. => "Well played. That's yours.",
        _ if only(Outcome::Surrender) => "Wise. Half of it goes home with you.",
        0 => "Nobody's. Keep it.",
        _ if only(Outcome::Bust) => "One too many. Happens to me all the time.",
        _ => "Mine, this time.",
    }
}

/// The words under a friend's name. `has`: what their laid cards come to.
pub(super) fn stakes(
    answer: &Answer,
    chair: &Chair,
    gain: Option<i64>,
    has: Option<String>,
    bare: bool,
) -> Vec<Part> {
    let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
    let bet = if bare || chair.bet > 0 {
        chair.bet
    } else {
        chair.past_bet
    };
    let muted = kit::pal::muted();
    let amount = felt::amounts(chair, bare);
    let line = match gain.filter(|_| !chair.fun && !chair.show && bet > 0) {
        Some(gain @ 1..) => (
            format!(
                "won {}",
                rules::in_shells(gain.unsigned_abs(), round_unit(answer, chair)).short()
            ),
            kit::pal::mint(),
        ),
        Some(0) => ("even".to_owned(), kit::pal::cyan()),
        Some(_) => ("lost".to_owned(), muted),
        None => match has {
            Some(has) => (has, muted),
            None if chair.show => ("for show".to_owned(), muted),
            None if bet > 0 && chair.fun => (
                if bare {
                    "plays for fun".to_owned()
                } else {
                    format!("bet {bet} for fun")
                },
                muted,
            ),
            None if bet > 0 => (format!("bet {}", amount(bet.into())), muted),
            None if bare => ("betting".to_owned(), muted),
            None if dealt && chair.hands.is_empty() => ("no bet".to_owned(), muted),
            None => (String::new(), muted),
        },
    };
    vec![line]
}

/// Shells a chip of the round on the felt: while betting, that is the last one.
pub(super) fn round_unit(answer: &Answer, chair: &Chair) -> Shells {
    if answer.phase == Phase::Betting {
        chair.past_unit
    } else {
        chair.unit
    }
}
