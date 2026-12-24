//! Shells as a 256-bit whole number, and the one way amounts are worded.
//! No float touches an amount (`ratio` is for drawing bars), adding stops at
//! `MAX`, and there is no `-`: shells are only taken by `pay` or
//! `checked_sub`, so none can be lost or made by a wrap.

use std::{fmt, iter::Sum, ops, str::FromStr};

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// An amount of shells: four limbs, the most significant first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Shells([u64; 4]);

/// The longest string of digits that is read.
const MAX_DIGITS: usize = 200;
/// 10^19, the largest power of ten in a limb.
const CHUNK: u64 = 10_000_000_000_000_000_000;

/// The names above a thousand, `LADDER[i]` for 10^(3i + 3): in words and short.
const LADDER: [(&str, &str); 26] = [
    ("thousand", "K"),
    ("million", "M"),
    ("billion", "B"),
    ("trillion", "T"),
    ("quadrillion", "Qa"),
    ("quintillion", "Qi"),
    ("sextillion", "Sx"),
    ("septillion", "Sp"),
    ("octillion", "Oc"),
    ("nonillion", "No"),
    ("decillion", "Dc"),
    ("zigabadillion", "Zg"),
    ("walrusillion", "Wa"),
    ("sardinillion", "Sa"),
    ("krakenillion", "Kr"),
    ("igloozillion", "Ig"),
    ("wafflillion", "Wf"),
    ("tuskillion", "Tu"),
    ("gremlillion", "Gr"),
    ("yetillion", "Ye"),
    ("mammothillion", "Ma"),
    ("auroratillion", "Au"),
    ("thawzillion", "Th"),
    ("gigabajillion", "Gj"),
    ("banadillion", "Ba"),
    // Past `PURSE`'s own name there is nothing: 2^256 ends within it.
    ("", ""),
];

impl Shells {
    pub const ZERO: Shells = Shells([0; 4]);
    pub const MAX: Shells = Shells([u64::MAX; 4]);
    /// One banadillion: a purse stops there.
    pub const PURSE: Shells = Shells::pow10(75);

    /// 10^`n`, for the tables; `MAX` when that doesn't fit.
    pub const fn pow10(n: u32) -> Shells {
        let mut value = Shells([0, 0, 0, 1]);
        let mut i = 0;
        while i < n {
            value = value.times(10);
            i += 1;
        }
        value
    }

    /// The names a typed amount can be in: step 0 is shells themselves, then
    /// "thousand", "million" and up.
    pub fn step_names() -> impl Iterator<Item = &'static str> {
        std::iter::once("shells").chain(LADDER.iter().map(|(name, _)| *name).filter(|name| !name.is_empty()))
    }

    /// `number` (as typed: "5", "2.5", "4,000") of `step_names`' `step`.
    /// `None`: not a number, or finer than one shell, or too large.
    pub fn typed(number: &str, step: usize) -> Option<Shells> {
        let number = number.trim().replace(',', "");
        let (whole, part) = number.split_once('.').unwrap_or((&number, ""));
        let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        let places = 3 * step;
        if whole.is_empty() || !digits(whole) || !digits(part) || part.len() > places || step > LADDER.len() {
            return None;
        }
        let typed: Shells = format!("{whole}{part}{}", "0".repeat(places - part.len())).parse().ok()?;
        // Parsing saturates: more than a purse holds is no price.
        (typed <= Shells::PURSE).then_some(typed)
    }

    /// The number and step that `typed` reads back as exactly this.
    pub fn as_typed(self) -> (String, usize) {
        let digits = self.to_string();
        let zeros = digits.len() - digits.trim_end_matches('0').len();
        // The largest name that leaves at most three digits after the point.
        let step = ((digits.len() - 1) / 3).min((zeros + 3) / 3);
        if step == 0 || self < 1_000_000 {
            return (digits, 0);
        }
        let (whole, part) = digits.split_at(digits.len() - 3 * step);
        let part = part.trim_end_matches('0');
        (if part.is_empty() { whole.to_owned() } else { format!("{whole}.{part}") }, step)
    }

    /// `self * by`, stopping at `MAX`.
    pub const fn times(self, by: u64) -> Shells {
        let mut out = [0u64; 4];
        let mut carry = 0u64;
        let mut i = 4;
        while i > 0 {
            i -= 1;
            let wide = self.0[i] as u128 * by as u128 + carry as u128;
            out[i] = wide as u64;
            carry = (wide >> 64) as u64;
        }
        if carry > 0 {
            Shells::MAX
        } else {
            Shells(out)
        }
    }

    /// Quotient and remainder. By nothing: (`ZERO`, 0).
    pub fn div_rem(self, by: u64) -> (Shells, u64) {
        if by == 0 {
            return (Shells::ZERO, 0);
        }
        let by = u128::from(by);
        let mut out = [0u64; 4];
        let mut rem = 0u128;
        for (q, limb) in out.iter_mut().zip(self.0) {
            let wide = (rem << 64) | u128::from(limb);
            *q = (wide / by) as u64;
            rem = wide % by;
        }
        (Shells(out), rem as u64)
    }

    /// floor(`self` * `num` / `of`), exact also where the product wouldn't
    /// fit. Of nothing: `ZERO`.
    pub fn part(self, num: u64, of: u64) -> Shells {
        if of == 0 {
            return Shells::ZERO;
        }
        let (whole, rest) = self.div_rem(of);
        // `rest < of`, so this fits and is below `num`.
        let tail = u128::from(rest) * u128::from(num) / u128::from(of);
        whole.times(num) + Shells::from(tail as u64)
    }

    pub fn checked_sub(self, other: impl Into<Shells>) -> Option<Shells> {
        let other = other.into();
        let mut out = [0u64; 4];
        let mut borrow = false;
        for i in (0..4).rev() {
            let (a, first) = self.0[i].overflowing_sub(other.0[i]);
            let (b, second) = a.overflowing_sub(u64::from(borrow));
            out[i] = b;
            borrow = first || second;
        }
        (!borrow).then_some(Shells(out))
    }

    pub fn saturating_sub(self, other: impl Into<Shells>) -> Shells {
        self.checked_sub(other).unwrap_or(Shells::ZERO)
    }

    /// Take `price` if it is there; if not, nothing changes.
    #[must_use]
    pub fn pay(&mut self, price: impl Into<Shells>) -> bool {
        match self.checked_sub(price) {
            Some(rest) => {
                *self = rest;
                true
            }
            None => false,
        }
    }

    pub fn is_zero(self) -> bool {
        self == Shells::ZERO
    }

    /// For what only counts to `u32::MAX` (what can be bet or afforded at a
    /// table): more than that counts as that. Never for an amount paid out.
    pub fn up_to_u32(self) -> u32 {
        u32::try_from(self).unwrap_or(u32::MAX)
    }

    /// `self` out of `of`, from 0 to 1: for drawing bars only.
    pub fn ratio(self, of: Shells) -> f32 {
        if of.is_zero() {
            return 0.0;
        }
        let float = |s: Shells| s.0.iter().fold(0.0f64, |sum, limb| sum * 18_446_744_073_709_551_616.0 + *limb as f64);
        (float(self) / float(of)).clamp(0.0, 1.0) as f32
    }

    /// The first three digits (rounded down, as "70.2") and the ladder step,
    /// for a thousand and more.
    fn three(self) -> (String, usize) {
        let digits = self.to_string();
        let step = (digits.len() - 1) / 3;
        let lead = digits.len() - step * 3;
        let mut number = digits[..lead].to_owned();
        let rest = digits[lead..3].trim_end_matches('0');
        if !rest.is_empty() {
            number.push('.');
            number.push_str(rest);
        }
        (number, step - 1)
    }

    /// The name the amount goes by, from a million up: 1 is "million", 2
    /// "billion" and so on. `None` below that.
    pub fn name(self) -> Option<(u32, &'static str)> {
        if self < 1_000_000 {
            return None;
        }
        let step = self.three().1;
        Some((step as u32, LADDER[step].0))
    }

    /// Under a million the number with commas ("999,999"), from there
    /// "70.2 billion": three digits, rounded down.
    pub fn words(self) -> String {
        if self < 1_000_000 {
            return commas(self.up_to_u32());
        }
        let (number, step) = self.three();
        format!("{number} {}", LADDER[step].0)
    }

    /// For tight spots: under 10,000 with a comma, then "12.8K", "70.2B".
    pub fn short(self) -> String {
        if self < 10_000 {
            return commas(self.up_to_u32());
        }
        let (number, step) = self.three();
        format!("{number}{}", LADDER[step].1)
    }

    /// Roughly this many, for moving a shown total from one amount to the
    /// next: never for an amount.
    pub fn roughly(self) -> f64 {
        self.0.iter().fold(0.0f64, |sum, limb| sum * 18_446_744_073_709_551_616.0 + *limb as f64)
    }

    /// `words` for a total that counts while it is watched: the decimals stay
    /// ("1.20 million"), so it isn't a different width from one step to the next.
    pub fn words_steady(self) -> String {
        if self < 1_000_000 {
            return self.words();
        }
        let (number, step) = self.three_kept();
        format!("{number} {}", LADDER[step].0)
    }

    /// `short`, the same way.
    pub fn short_steady(self) -> String {
        if self < 10_000 {
            return self.short();
        }
        let (number, step) = self.three_kept();
        format!("{number}{}", LADDER[step].1)
    }

    /// `three` with its noughts left on.
    fn three_kept(self) -> (String, usize) {
        let digits = self.to_string();
        let step = (digits.len() - 1) / 3;
        let lead = digits.len() - step * 3;
        let mut number = digits[..lead].to_owned();
        if lead < 3 {
            number.push('.');
            number.push_str(&digits[lead..3]);
        }
        (number, step - 1)
    }

    /// The number in full with its name, as an idle game writes it: "46.4
    /// billion", "106.684 quintillion". Up to three decimals, rounded down (so
    /// never more than there is, and never "1000" of anything), with the
    /// noughts at the end left off. Under a million every digit.
    pub fn long(self) -> String {
        let steady = self.long_steady();
        match steady.split_once(' ') {
            Some((number, name)) => format!("{} {name}", number.trim_end_matches('0').trim_end_matches('.')),
            None => steady,
        }
    }

    /// `long` for a total that counts while it is watched: always three
    /// decimals ("46.400 billion"), so that it keeps its width.
    pub fn long_steady(self) -> String {
        if self < 1_000_000 {
            return commas(self.up_to_u32());
        }
        let digits = self.to_string();
        let step = (digits.len() - 1) / 3;
        let lead = digits.len() - step * 3;
        format!("{}.{} {}", &digits[..lead], &digits[lead..lead + 3], LADDER[step - 1].0)
    }

    /// "1 shell", "1,285 shells", "70.2 billion shells".
    pub fn count(self) -> String {
        format!("{} shell{}", self.words(), if self == 1 { "" } else { "s" })
    }
}

/// Below a million.
fn commas(n: u32) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", n / 1000, n % 1000)
    }
}

impl From<u64> for Shells {
    fn from(n: u64) -> Shells {
        Shells([0, 0, 0, n])
    }
}

impl From<u32> for Shells {
    fn from(n: u32) -> Shells {
        Shells::from(u64::from(n))
    }
}

/// More than the number holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TooMany;

impl fmt::Display for TooMany {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("too many shells for this number")
    }
}

impl std::error::Error for TooMany {}

impl TryFrom<Shells> for u64 {
    type Error = TooMany;
    fn try_from(s: Shells) -> Result<u64, TooMany> {
        match s.0 {
            [0, 0, 0, low] => Ok(low),
            _ => Err(TooMany),
        }
    }
}

impl TryFrom<Shells> for u32 {
    type Error = TooMany;
    fn try_from(s: Shells) -> Result<u32, TooMany> {
        u32::try_from(u64::try_from(s)?).map_err(|_| TooMany)
    }
}

impl PartialEq<u32> for Shells {
    fn eq(&self, other: &u32) -> bool {
        *self == Shells::from(*other)
    }
}

impl PartialOrd<u32> for Shells {
    fn partial_cmp(&self, other: &u32) -> Option<std::cmp::Ordering> {
        Some(self.cmp(&Shells::from(*other)))
    }
}

impl ops::Add for Shells {
    type Output = Shells;
    fn add(self, other: Shells) -> Shells {
        let mut out = [0u64; 4];
        let mut carry = false;
        for i in (0..4).rev() {
            let (a, first) = self.0[i].overflowing_add(other.0[i]);
            let (b, second) = a.overflowing_add(u64::from(carry));
            out[i] = b;
            carry = first || second;
        }
        if carry {
            Shells::MAX
        } else {
            Shells(out)
        }
    }
}

impl ops::Add<u32> for Shells {
    type Output = Shells;
    fn add(self, other: u32) -> Shells {
        self + Shells::from(other)
    }
}

impl ops::AddAssign for Shells {
    fn add_assign(&mut self, other: Shells) {
        *self = *self + other;
    }
}

impl ops::AddAssign<u32> for Shells {
    fn add_assign(&mut self, other: u32) {
        *self = *self + Shells::from(other);
    }
}

impl Sum for Shells {
    fn sum<I: Iterator<Item = Shells>>(all: I) -> Shells {
        all.fold(Shells::ZERO, |a, b| a + b)
    }
}

impl fmt::Display for Shells {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Nineteen digits at a time, the lowest first.
        let mut chunks = Vec::new();
        let mut left = *self;
        loop {
            let (rest, chunk) = left.div_rem(CHUNK);
            chunks.push(chunk);
            left = rest;
            if left.is_zero() {
                break;
            }
        }
        let mut text = chunks.pop().unwrap_or(0).to_string();
        for chunk in chunks.iter().rev() {
            text.push_str(&format!("{chunk:019}"));
        }
        f.pad_integral(true, "", &text)
    }
}

impl fmt::Debug for Shells {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Not a string of 1 to 200 digits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotShells;

impl fmt::Display for NotShells {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("not a number of shells")
    }
}

impl std::error::Error for NotShells {}

impl FromStr for Shells {
    type Err = NotShells;
    /// Plain digits; more than `MAX` reads as `MAX`.
    fn from_str(text: &str) -> Result<Shells, NotShells> {
        if text.is_empty() || text.len() > MAX_DIGITS || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(NotShells);
        }
        Ok(text.bytes().fold(Shells::ZERO, |n, b| n.times(10) + u32::from(b - b'0')))
    }
}

/// A number while old apps can read it, a string of digits above that.
impl Serialize for Shells {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match u32::try_from(*self) {
            Ok(n) => s.serialize_u32(n),
            Err(_) => s.collect_str(self),
        }
    }
}

impl<'de> Deserialize<'de> for Shells {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Shells, D::Error> {
        struct Amount;
        impl de::Visitor<'_> for Amount {
            type Value = Shells;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a whole number of shells, or its digits")
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Shells, E> {
                Ok(Shells::from(n))
            }
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<Shells, E> {
                u64::try_from(n).map(Shells::from).map_err(|_| E::custom("fewer than no shells"))
            }
            /// JSON gives a float for a fraction, and for a whole number past
            /// `u64` (which Banada never writes): read only when exact.
            fn visit_f64<E: de::Error>(self, n: f64) -> Result<Shells, E> {
                const EXACT: f64 = 9_007_199_254_740_992.0;
                if n >= 0.0 && n.fract() == 0.0 && n <= EXACT {
                    Ok(Shells::from(n as u64))
                } else if n >= 1.2e77 {
                    Ok(Shells::MAX)
                } else {
                    Err(E::custom("not a whole number of shells"))
                }
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Shells, E> {
                text.parse().map_err(E::custom)
            }
        }
        d.deserialize_any(Amount)
    }
}

/// What a gift does to a purse: so much more, or so much less.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ShellChange {
    pub less: bool,
    pub by: Shells,
}

impl From<i64> for ShellChange {
    fn from(n: i64) -> ShellChange {
        ShellChange { less: n < 0, by: Shells::from(n.unsigned_abs()) }
    }
}

impl ShellChange {
    pub fn is_zero(self) -> bool {
        self.by.is_zero()
    }

    /// Never below nothing, and nothing given past `PURSE` (what is already
    /// above it stays).
    pub fn apply(self, to: &mut Shells) {
        *to = if self.less {
            to.saturating_sub(self.by)
        } else {
            (*to + self.by).min(Shells::PURSE.max(*to))
        };
    }
}

impl Serialize for ShellChange {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match u32::try_from(self.by) {
            Ok(n) => s.serialize_i64(if self.less { -i64::from(n) } else { i64::from(n) }),
            Err(_) => s.collect_str(&format_args!("{}{}", if self.less { "-" } else { "" }, self.by)),
        }
    }
}

impl<'de> Deserialize<'de> for ShellChange {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ShellChange, D::Error> {
        struct Change;
        impl de::Visitor<'_> for Change {
            type Value = ShellChange;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("shells given or taken")
            }
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<ShellChange, E> {
                Ok(n.into())
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<ShellChange, E> {
                Ok(ShellChange { less: false, by: n.into() })
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<ShellChange, E> {
                let (less, digits) = match text.strip_prefix('-') {
                    Some(rest) => (true, rest),
                    None => (false, text),
                };
                let by: Shells = digits.parse().map_err(E::custom)?;
                Ok(ShellChange { less: less && !by.is_zero(), by })
            }
        }
        d.deserialize_any(Change)
    }
}

#[cfg(test)]
mod tests;
