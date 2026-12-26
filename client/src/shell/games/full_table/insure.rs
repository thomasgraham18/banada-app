//! Insurance and even money, for one who never takes them: after three
//! "No thanks" in a row Mr. Walrus offers to stop asking, and "Rules" has the
//! same switch. The tables read it here, whichever page they are on; the games'
//! page keeps it in the settings.

use eframe::egui;

/// So many "No thanks" in a row before he offers.
const OFFER_AFTER: u8 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::shell) struct Insure {
    /// He doesn't ask: "No thanks" answers itself.
    pub skip: bool,
    /// "No thanks" said by hand, in a row.
    pub noes: u8,
}

fn key() -> egui::Id {
    egui::Id::unique("insurance-asking")
}

pub(in crate::shell) fn get(ctx: &egui::Context) -> Insure {
    ctx.data(|d| d.get_temp(key())).unwrap_or_default()
}

pub(in crate::shell) fn set(ctx: &egui::Context, to: Insure) {
    ctx.data_mut(|d| d.insert_temp(key(), to));
}

/// An answer given by hand; `took` it or not.
pub(in crate::shell) fn answered(ctx: &egui::Context, took: bool) {
    let now = get(ctx);
    set(ctx, Insure { noes: if took { 0 } else { now.noes.saturating_add(1) }, ..now });
}

/// Stop asking, or ask again (which starts the count over).
pub(in crate::shell) fn switch(ctx: &egui::Context, skip: bool) {
    set(ctx, Insure { skip, noes: 0 });
}

/// Time to offer to stop.
pub(in crate::shell) fn offers(ctx: &egui::Context) -> bool {
    let now = get(ctx);
    !now.skip && now.noes >= OFFER_AFTER
}

/// His question, as the tables write it.
pub(in crate::shell) const ASKS: &str = "An ace. Care to insure?";

/// What he is to say where a table has `line`: his offer goes with the
/// question, and there is no question for one who turned it off.
pub(in crate::shell) fn said(ctx: &egui::Context, line: String) -> String {
    match line.as_str() {
        ASKS if get(ctx).skip => "Let me see...".to_owned(),
        ASKS if offers(ctx) => "An ace again. Care to insure, or shall I stop asking?".to_owned(),
        _ => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_offers_to_stop_after_three_no_thanks_in_a_row() {
        let ctx = egui::Context::default();
        for said in 1..=3 {
            assert!(!offers(&ctx), "offered after {}", said - 1);
            answered(&ctx, false);
        }
        assert!(offers(&ctx));
        answered(&ctx, true);
        assert!(!offers(&ctx), "taking it starts the count over");
        (0..5).for_each(|_| answered(&ctx, false));
        switch(&ctx, true);
        assert!(get(&ctx).skip && !offers(&ctx));
        switch(&ctx, false);
        assert_eq!(get(&ctx), Insure::default());
    }
}
