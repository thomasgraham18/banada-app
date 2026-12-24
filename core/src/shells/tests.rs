use super::*;

/// The slow big number the fast one is checked against: decimal digits, the
/// lowest first, no leading zeros (nothing is an empty list).
#[derive(Clone, PartialEq, Eq, Debug)]
struct Slow(Vec<u8>);

impl Slow {
    fn of(text: &str) -> Slow {
        let mut digits: Vec<u8> = text.bytes().rev().map(|b| b - b'0').collect();
        while digits.last() == Some(&0) {
            digits.pop();
        }
        Slow(digits)
    }

    fn text(&self) -> String {
        if self.0.is_empty() {
            return "0".into();
        }
        self.0.iter().rev().map(|d| char::from(b'0' + d)).collect()
    }

    fn less_than(&self, other: &Slow) -> bool {
        (self.0.len(), self.0.iter().rev().collect::<Vec<_>>()) < (other.0.len(), other.0.iter().rev().collect::<Vec<_>>())
    }

    fn add(&self, other: &Slow) -> Slow {
        let (mut out, mut carry) = (Vec::new(), 0);
        for i in 0..self.0.len().max(other.0.len()) {
            let sum = self.0.get(i).unwrap_or(&0) + other.0.get(i).unwrap_or(&0) + carry;
            out.push(sum % 10);
            carry = sum / 10;
        }
        if carry > 0 {
            out.push(carry);
        }
        Slow(out)
    }

    fn sub(&self, other: &Slow) -> Option<Slow> {
        if self.less_than(other) {
            return None;
        }
        let (mut out, mut borrow) = (Vec::new(), 0i8);
        for (i, digit) in self.0.iter().enumerate() {
            let mut d = *digit as i8 - *other.0.get(i).unwrap_or(&0) as i8 - borrow;
            borrow = i8::from(d < 0);
            d += 10 * borrow;
            out.push(d as u8);
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        Some(Slow(out))
    }

    fn times(&self, by: u64) -> Slow {
        let (mut out, mut carry) = (Vec::new(), 0u128);
        for d in &self.0 {
            let wide = u128::from(*d) * u128::from(by) + carry;
            out.push((wide % 10) as u8);
            carry = wide / 10;
        }
        while carry > 0 {
            out.push((carry % 10) as u8);
            carry /= 10;
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        Slow(out)
    }

    fn div_rem(&self, by: u64) -> (Slow, u64) {
        let (mut out, mut rem) = (Vec::new(), 0u128);
        for d in self.0.iter().rev() {
            let wide = rem * 10 + u128::from(*d);
            out.push((wide / u128::from(by)) as u8);
            rem = wide % u128::from(by);
        }
        out.reverse();
        while out.last() == Some(&0) {
            out.pop();
        }
        (Slow(out), rem as u64)
    }

    /// Stopping at `MAX`, as `Shells` does.
    fn capped(self) -> Slow {
        let max = Slow::of(MAX_TEXT);
        if max.less_than(&self) {
            max
        } else {
            self
        }
    }
}

const MAX_TEXT: &str = "115792089237316195423570985008687907853269984665640564039457584007913129639935";

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A limb that is often at an edge.
    fn limb(&mut self) -> u64 {
        match self.next() % 6 {
            0 => 0,
            1 => u64::MAX,
            2 => 1,
            3 => self.next() % 1000,
            4 => u64::MAX - self.next() % 1000,
            _ => self.next(),
        }
    }

    /// Any size, from one limb to four.
    fn shells(&mut self) -> Shells {
        let mut out = [0; 4];
        let from = (self.next() % 4) as usize;
        for limb in &mut out[from..] {
            *limb = self.limb();
        }
        Shells(out)
    }

    fn u128(&mut self) -> u128 {
        (u128::from(self.limb()) << 64 | u128::from(self.limb())) >> (self.next() % 128)
    }
}

fn wide(n: u128) -> Shells {
    Shells([0, 0, (n >> 64) as u64, n as u64])
}

fn slow(s: Shells) -> Slow {
    Slow::of(&s.to_string())
}

#[test]
fn it_agrees_with_u128_on_what_fits() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let (a, b) = (dice.u128(), dice.u128());
        let (small, by) = (dice.limb(), dice.limb());
        assert_eq!(wide(a).to_string(), a.to_string());
        assert_eq!(a.to_string().parse::<Shells>(), Ok(wide(a)));
        assert_eq!(wide(a).cmp(&wide(b)), a.cmp(&b));
        match a.checked_add(b) {
            Some(sum) => assert_eq!(wide(a) + wide(b), wide(sum)),
            None => assert_eq!(wide(a) + wide(b), Shells([0, 1, 0, 0]) + wide(a.wrapping_add(b))),
        }
        assert_eq!(wide(a).checked_sub(wide(b)), a.checked_sub(b).map(wide));
        assert_eq!(wide(a).saturating_sub(wide(b)), wide(a.saturating_sub(b)));
        let mut purse = wide(a);
        assert_eq!(purse.pay(wide(b)), a >= b);
        assert_eq!(purse, wide(if a >= b { a - b } else { a }));
        if let Some(product) = a.checked_mul(u128::from(by)) {
            assert_eq!(wide(a).times(by), wide(product));
        }
        if by > 0 {
            let (q, r) = wide(a).div_rem(by);
            assert_eq!((q, u128::from(r)), (wide(a / u128::from(by)), a % u128::from(by)));
        }
        if small > 0 {
            if let Some(product) = a.checked_mul(u128::from(by)) {
                assert_eq!(wide(a).part(by, small), wide(product / u128::from(small)));
            }
        }
        assert_eq!(u64::try_from(wide(a)).ok(), u64::try_from(a).ok());
        assert_eq!(u32::try_from(wide(a)).ok(), u32::try_from(a).ok());
    }
}

#[test]
fn it_agrees_with_a_slow_big_number_on_what_does_not() {
    let mut dice = Dice(0x1234_5678_9ABC_DEF1);
    for _ in 0..4_000 {
        let (a, b) = (dice.shells(), dice.shells());
        let (by, of) = (dice.limb(), dice.limb());
        let (x, y) = (slow(a), slow(b));
        assert_eq!(x.text().parse::<Shells>(), Ok(a));
        assert_eq!(a < b, x.less_than(&y));
        assert_eq!(slow(a + b), x.add(&y).capped(), "{a} + {b}");
        assert_eq!(a.checked_sub(b).map(slow), x.sub(&y), "{a} - {b}");
        assert_eq!(slow(a.times(by)), x.times(by).capped(), "{a} * {by}");
        if by > 0 {
            let (q, r) = a.div_rem(by);
            assert_eq!((slow(q), r), x.div_rem(by), "{a} / {by}");
        }
        if of > 0 {
            assert_eq!(slow(a.part(by, of)), x.times(by).div_rem(of).0.capped(), "{a} * {by} / {of}");
        }
    }
}

#[test]
fn the_limbs_carry_and_the_ends_hold() {
    let low = Shells([0, 0, 0, u64::MAX]);
    assert_eq!(low + 1, Shells([0, 0, 1, 0]));
    assert_eq!(Shells([0, u64::MAX, u64::MAX, u64::MAX]) + 1, Shells([1, 0, 0, 0]));
    assert_eq!(Shells([1, 0, 0, 0]).checked_sub(1u32), Some(Shells([0, u64::MAX, u64::MAX, u64::MAX])));
    assert_eq!(Shells::MAX + 1, Shells::MAX);
    assert_eq!(Shells::MAX + Shells::MAX, Shells::MAX);
    assert_eq!(Shells::MAX.times(2), Shells::MAX);
    assert_eq!(Shells::MAX.to_string(), MAX_TEXT);
    assert_eq!(Shells::ZERO.checked_sub(1u32), None);
    assert_eq!(Shells::ZERO.saturating_sub(5u32), 0);
    assert_eq!(Shells::MAX.div_rem(0), (Shells::ZERO, 0));
    assert_eq!(Shells::MAX.part(3, 0), 0);
    assert_eq!(Shells::MAX.part(u64::MAX, u64::MAX), Shells::MAX);
    assert_eq!([low, Shells::from(1u32)].into_iter().sum::<Shells>(), Shells([0, 0, 1, 0]));
    assert_eq!(Shells::PURSE.to_string(), format!("1{}", "0".repeat(75)));
    assert_eq!(Shells::pow10(77).to_string().len(), 78);
    assert_eq!(Shells::pow10(78), Shells::MAX);
    assert_eq!(Shells::from(u32::MAX).up_to_u32(), u32::MAX);
    assert_eq!(Shells::PURSE.up_to_u32(), u32::MAX);
}

#[test]
fn bars() {
    assert_eq!(Shells::from(5u32).ratio(Shells::from(10u32)), 0.5);
    assert_eq!(Shells::MAX.ratio(Shells::from(10u32)), 1.0);
    assert_eq!(Shells::ZERO.ratio(Shells::ZERO), 0.0);
    assert_eq!(Shells::pow10(40).ratio(Shells::pow10(40).times(4)), 0.25);
}

#[test]
fn every_step_of_the_ladder() {
    let names = [
        ("thousand", "K"), ("million", "M"), ("billion", "B"), ("trillion", "T"), ("quadrillion", "Qa"), ("quintillion", "Qi"),
        ("sextillion", "Sx"), ("septillion", "Sp"), ("octillion", "Oc"), ("nonillion", "No"), ("decillion", "Dc"),
        ("zigabadillion", "Zg"), ("walrusillion", "Wa"), ("sardinillion", "Sa"), ("krakenillion", "Kr"), ("igloozillion", "Ig"),
        ("wafflillion", "Wf"), ("tuskillion", "Tu"), ("gremlillion", "Gr"), ("yetillion", "Ye"), ("mammothillion", "Ma"),
        ("auroratillion", "Au"), ("thawzillion", "Th"), ("gigabajillion", "Gj"), ("banadillion", "Ba"),
    ];
    let one = Shells::from(1u32);
    for (i, (long, short)) in names.into_iter().enumerate() {
        let n = 3 * i as u32 + 3;
        let at = Shells::pow10(n);
        let below = at.checked_sub(one).unwrap();
        let above = at + one;
        for s in [at, above] {
            match n {
                3 => assert_eq!((s.words(), s.short()), (commas(s.up_to_u32()), commas(s.up_to_u32()))),
                _ => assert_eq!((s.words(), s.short()), (format!("1 {long}"), format!("1{short}")), "10^{n}"),
            }
        }
        match n {
            3 => assert_eq!((below.words(), below.short()), ("999".into(), "999".into())),
            6 => assert_eq!((below.words(), below.short()), ("999,999".into(), "999K".into())),
            _ => {
                let (long, short) = names[i - 1];
                assert_eq!((below.words(), below.short()), (format!("999 {long}"), format!("999{short}")), "10^{n} - 1");
            }
        }
    }
    assert_eq!(Shells::PURSE.words(), "1 banadillion");
    assert_eq!(Shells::MAX.words(), "115 banadillion");
}

#[test]
fn amounts_read_as_they_should() {
    let say = |n: u64| (Shells::from(n).words(), Shells::from(n).short());
    for (n, words, short) in [
        (0, "0", "0"),
        (999, "999", "999"),
        (1_285, "1,285", "1,285"),
        (9_999, "9,999", "9,999"),
        (10_000, "10,000", "10K"),
        (12_899, "12,899", "12.8K"),
        (999_999, "999,999", "999K"),
        (1_050_000, "1.05 million", "1.05M"),
        (1_009_999, "1 million", "1M"),
        (70_000_000_000, "70 billion", "70B"),
        (70_299_999_999, "70.2 billion", "70.2B"),
    ] {
        assert_eq!(say(n), (words.to_owned(), short.to_owned()), "{n}");
    }
    assert_eq!(Shells::from(1u32).count(), "1 shell");
    assert_eq!(Shells::ZERO.count(), "0 shells");
    assert_eq!(Shells::from(1285u32).count(), "1,285 shells");
    assert_eq!(Shells::pow10(9).times(70).count(), "70 billion shells");
    // Never more than six characters in a tight spot, up to a full purse.
    let mut dice = Dice(7);
    for _ in 0..20_000 {
        let s = dice.shells().min(Shells::PURSE).div_rem(1 + dice.next() % 1_000_000).0;
        assert!(s.short().len() <= 6, "{s} {}", s.short());
    }
    for n in 0..=75 {
        for k in [1, 99, 999] {
            assert!(Shells::pow10(n).times(k).min(Shells::PURSE).short().len() <= 6);
        }
    }
}

#[test]
fn serde_keeps_small_amounts_numbers() {
    let max = u64::from(u32::MAX);
    for (s, json) in [
        (Shells::ZERO, "0".to_owned()),
        (Shells::from(u32::MAX), "4294967295".to_owned()),
        (Shells::from(max + 1), "\"4294967296\"".to_owned()),
        (Shells::PURSE, format!("\"1{}\"", "0".repeat(75))),
        (Shells::MAX, format!("\"{MAX_TEXT}\"")),
    ] {
        assert_eq!(serde_json::to_string(&s).unwrap(), json);
        assert_eq!(serde_json::from_str::<Shells>(&json).unwrap(), s);
        // And through a `Value`, as files are looked into.
        assert_eq!(serde_json::from_value::<Shells>(serde_json::from_str(&json).unwrap()).unwrap(), s);
    }
    let read = |text: &str| serde_json::from_str::<Shells>(text).ok();
    assert_eq!(read("4294967296"), Some(Shells::from(max + 1)));
    assert_eq!(read("18446744073709551615"), Some(Shells::from(u64::MAX)));
    assert_eq!(read("5.0"), Some(Shells::from(5u32)));
    assert_eq!(read("1e90"), Some(Shells::MAX));
    assert_eq!(read(&format!("\"{}\"", "9".repeat(200))), Some(Shells::MAX));
    let long = format!("\"{}\"", "1".repeat(201));
    for junk in ["-1", "1.5", "1e30", "\"-1\"", "\"+1\"", "\" 1\"", "\"1 \"", "\"1,000\"", "\"\"", "\"12a\"", "null", "true", "[1]", "{}", &long] {
        assert_eq!(read(junk), None, "{junk}");
    }
}

#[test]
fn a_change_adds_or_takes_and_stops_at_the_ends() {
    let json = |c: ShellChange| serde_json::to_string(&c).unwrap();
    let read = |t: &str| serde_json::from_str::<ShellChange>(t).ok();
    let big = Shells::from(u64::from(u32::MAX) + 1);
    for (change, text) in [
        (ShellChange::from(0), "0".to_owned()),
        (ShellChange::from(50), "50".to_owned()),
        (ShellChange::from(-1_000_000), "-1000000".to_owned()),
        (ShellChange::from(-i64::from(u32::MAX)), "-4294967295".to_owned()),
        (ShellChange { less: false, by: big }, "\"4294967296\"".to_owned()),
        (ShellChange { less: true, by: big }, "\"-4294967296\"".to_owned()),
    ] {
        assert_eq!(json(change), text);
        assert_eq!(read(&text), Some(change));
    }
    assert_eq!(read("-9223372036854775808"), Some(ShellChange::from(i64::MIN)));
    assert_eq!(read("\"-0\""), Some(ShellChange::from(0)));
    for junk in ["1.5", "\"--1\"", "\"+1\"", "\"-\"", "null"] {
        assert_eq!(read(junk), None, "{junk}");
    }
    let mut purse = Shells::from(30u32);
    ShellChange::from(50).apply(&mut purse);
    assert_eq!(purse, 80);
    ShellChange::from(-1000).apply(&mut purse);
    assert_eq!(purse, 0);
    assert!(ShellChange::from(0).is_zero() && !ShellChange::from(-1).is_zero());
    let mut full = Shells::PURSE.checked_sub(3u32).unwrap();
    ShellChange::from(50).apply(&mut full);
    assert_eq!(full, Shells::PURSE);
    let mut over = Shells::PURSE + 9;
    ShellChange::from(50).apply(&mut over);
    assert_eq!(over, Shells::PURSE + 9, "nothing given, nothing lost");
}


#[test]
fn a_price_is_typed_as_a_number_and_its_name() {
    let names: Vec<&str> = Shells::step_names().collect();
    assert_eq!((names[0], names[2], names[4], names.len()), ("shells", "million", "trillion", 26));
    assert_eq!(Shells::typed("5", 4), Some(Shells::pow10(12).times(5)));
    assert_eq!(Shells::typed(" 2.5 ", 1), Some(Shells::from(2_500u32)));
    assert_eq!(Shells::typed("4,000", 0), Some(Shells::from(4_000u32)));
    for wrong in ["", "-1", "1.5", "a", "1.2.3", ".5"] {
        assert_eq!(Shells::typed(wrong, 0), None, "{wrong}");
    }
    assert_eq!(Shells::typed("1.0001", 1), None);
    assert_eq!(Shells::typed("999999", 25), None, "past what an amount holds");
    for price in [1u64, 4_000, 999_999, 1_000_000, 2_500_000, 1_234_567, 5_000_000_000_000] {
        let price = Shells::from(price);
        let (number, step) = price.as_typed();
        assert_eq!(Shells::typed(&number, step), Some(price), "{number} {step}");
    }
    assert_eq!(Shells::from(5_000_000_000_000u64).as_typed(), ("5".to_owned(), 4));
    assert_eq!(Shells::PURSE.as_typed().0, "1");
}
#[test]
fn the_long_way_has_three_decimals_and_a_name() {
    let long = |n: u64| Shells::from(n).long();
    assert_eq!(Shells::from(46_400_000_000u64).long_steady(), "46.400 billion");
    assert_eq!(Shells::from(1_000_000u64).long_steady(), "1.000 million");
    assert_eq!(long(999_999), "999,999");
    assert_eq!(long(1_000_000), "1 million");
    assert_eq!(long(46_400_000_000), "46.4 billion");
    assert_eq!(long(1_070_999_999), "1.07 billion");
    assert_eq!(long(106_684_000_000), "106.684 billion");
    assert_eq!(long(999_999_999_999), "999.999 billion");
    assert_eq!(long(4_600_000_000_000_000_000), "4.6 quintillion");
    assert_eq!(Shells::PURSE.long(), "1 banadillion");
    assert!(Shells::MAX.long().ends_with(" banadillion"));
}
