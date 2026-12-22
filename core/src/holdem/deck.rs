//! The deck, the dice that shuffle it, and the wrapper that keeps it unseen.

use std::fmt;

use super::Card;

/// Something no answer or log may ever hold: it can't be serialised, and
/// prints as `hidden`.
#[derive(Clone)]
pub struct Secret<T>(T);

impl<T> Secret<T> {
    pub(super) fn new(value: T) -> Self {
        Secret(value)
    }

    pub(super) fn reveal(&self) -> &T {
        &self.0
    }

    pub(super) fn reveal_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

/// A number under `n`, every one as likely as the next, from a source of
/// random words. `None` if `n` is 0 or the source gives nothing usable.
pub fn below(n: u32, word: &mut impl FnMut() -> Option<u64>) -> Option<u32> {
    let n = u64::from(n);
    // Words from `limit` up would favour the small numbers: drawn again.
    let limit = u64::MAX - u64::MAX.checked_rem(n)?;
    // A working source all but never misses once, let alone this often.
    for _ in 0..64 {
        let w = word()?;
        if w < limit {
            return u32::try_from(w % n).ok();
        }
    }
    None
}

/// SplitMix64: dice from a seed, the same everywhere. For solo and tests; the
/// friends' table draws from the system instead.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Under `n` (0 if `n` is 0).
    pub fn below(&mut self, n: u32) -> u32 {
        below(n, &mut || Some(self.next_u64())).unwrap_or(0)
    }
}

/// One shuffled pack of 52.
#[derive(Clone)]
pub struct Deck {
    cards: Secret<Vec<Card>>,
}

impl Deck {
    /// Fisher-Yates. `below(n)` must give an unbiased number under `n`; `None`
    /// from it (or a number too big) means no deal now.
    pub fn shuffled(below: &mut impl FnMut(u32) -> Option<u32>) -> Option<Deck> {
        let mut cards: Vec<Card> = (0..52).map(Card).collect();
        for i in (1..52u32).rev() {
            let j = below(i + 1).filter(|j| *j <= i)?;
            cards.swap(i as usize, j as usize);
        }
        // Drawn from the end.
        Some(Deck { cards: Secret::new(cards) })
    }

    /// A deck that deals these, first one first.
    #[cfg(test)]
    pub(super) fn stacked(top: &[Card]) -> Deck {
        Deck { cards: Secret::new(top.iter().rev().copied().collect()) }
    }

    /// The next card. A full deck is far more than one hand needs.
    pub(crate) fn draw(&mut self) -> Option<Card> {
        self.cards.reveal_mut().pop()
    }
}
