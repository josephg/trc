//! Divisions by a constant without one: by shifts, or by the high half of a product (T. Granlund and P. L. Montgomery, "Division by
//! invariant integers using multiplication", PLDI 1994).
use crate::{func::*, values::make};

pub fn by_constant(f: &mut Func, o: Division, a: Value, b: Value) -> Option<Value> {
    let t = f.type_of(a);
    let d = f.constant(b)?;
    let sign = 1u64 << (t.bits() - 1);
    match o {
        _ if d == 0 => None,
        Division::Unsigned => Some(unsigned(f, t, a, d)),
        Division::RemUnsigned if d.is_power_of_two() => {
            let low = f.number(t, d as i64 - 1);
            Some(make(f, Pure::Binary(Binary::And, a, low)))
        }
        Division::RemUnsigned => {
            let q = unsigned(f, t, a, d);
            Some(rest(f, a, q, b))
        }
        // By -1 it can fail, and nobody divides by the smallest number.
        Division::Signed | Division::RemSigned if d == t.mask() || d == sign => None,
        Division::Signed | Division::RemSigned => {
            let is_below = d & sign != 0;
            let q = signed(f, t, a, if is_below { d.wrapping_neg() & t.mask() } else { d });
            let zero = f.number(t, 0);
            let q = if is_below {
                make(f, Pure::Binary(Binary::Sub, zero, q))
            } else {
                q
            };
            Some(if o == Division::Signed { q } else { rest(f, a, q, b) })
        }
    }
}
fn rest(f: &mut Func, a: Value, q: Value, d: Value) -> Value {
    let whole = make(f, Pure::Binary(Binary::Mul, q, d));
    make(f, Pure::Binary(Binary::Sub, a, whole))
}
fn shift(f: &mut Func, o: Binary, a: Value, by: u32) -> Value {
    let by = f.number(f.type_of(a), by as i64);
    make(f, Pure::Binary(o, a, by))
}
/// `m` and `s` so that `x / d` is `x * m >> bits + s` for all of `bits` bits. `m` may have one bit more.
fn factor(d: u64, bits: u32) -> (u128, u32) {
    let mut s = 64 - (d - 1).leading_zeros();
    // 2^(bits + s) may have a bit more than there is room for; only its quotient counts.
    let quotient = |more: u128| {
        let (high, low) = (1u128 << (bits + s - 1), d as u128);
        let (q, r) = (high / low * 2, high % low * 2 + more);
        q + r / low
    };
    let (mut low, mut high) = (quotient(0), quotient(1 << s));
    while s > 0 && low >> 1 < high >> 1 {
        low >>= 1;
        high >>= 1;
        s -= 1;
    }
    (high, s)
}
fn unsigned(f: &mut Func, t: Type, a: Value, d: u64) -> Value {
    if d.is_power_of_two() {
        return shift(f, Binary::ShrUnsigned, a, d.trailing_zeros());
    }
    let bits = t.bits();
    if d > t.mask() >> 1 {
        // Once or not at all.
        let d = f.number(t, d as i64);
        let is_there = make(f, Pure::Compare(Compare::LessEqualUnsigned, d, a));
        return if t == Type::BOOL {
            is_there
        } else {
            make(f, Pure::Convert(Convert::ZeroExtend, t, is_there))
        };
    }
    let (m, s) = factor(d, bits);
    if t != Type::I64 {
        // All of the product fits in 64 bits, as `m` does if the number is even or `m` has not that one bit more.
        let has_more = m >> bits != 0;
        if !has_more {
            let wide = make(f, Pure::Convert(Convert::ZeroExtend, Type::I64, a));
            let m = f.number(Type::I64, m as i64);
            let product = make(f, Pure::Binary(Binary::Mul, wide, m));
            let q = shift(f, Binary::ShrUnsigned, product, bits + s);
            return make(f, Pure::Convert(Convert::Truncate, t, q));
        }
    }
    let low = f.number(t, m as i64);
    let high = make(f, Pure::Binary(Binary::MulHighUnsigned, a, low));
    if m >> bits == 0 {
        return shift(f, Binary::ShrUnsigned, high, s);
    }
    // (a + high) >> s, whose sum may not fit: ((a - high) >> 1) + high) >> s - 1.
    let less = make(f, Pure::Binary(Binary::Sub, a, high));
    let half = shift(f, Binary::ShrUnsigned, less, 1);
    let sum = make(f, Pure::Binary(Binary::Add, half, high));
    shift(f, Binary::ShrUnsigned, sum, s - 1)
}
/// For `d` from 1 to the largest number.
fn signed(f: &mut Func, t: Type, a: Value, d: u64) -> Value {
    let bits = t.bits();
    if d == 1 {
        return a;
    }
    let sign = shift(f, Binary::ShrSigned, a, bits - 1);
    if d.is_power_of_two() {
        // Towards 0: one below it gets d - 1 more first.
        let n = d.trailing_zeros();
        let more = shift(f, Binary::ShrUnsigned, sign, bits - n);
        let sum = make(f, Pure::Binary(Binary::Add, a, more));
        return shift(f, Binary::ShrSigned, sum, n);
    }
    let l = 64 - (d - 1).leading_zeros();
    let m = (1u128 << (bits + l - 1)) / d as u128 + 1;
    let q = if t == Type::I64 {
        // The high half of a signed product: of the unsigned one, less what the signs have added. `m` is one that looks like it is
        // below 0, if its highest bit is set.
        let low = f.number(t, m as i64);
        let high = make(f, Pure::Binary(Binary::MulHighUnsigned, a, low));
        let less = make(f, Pure::Binary(Binary::And, sign, low));
        let high = make(f, Pure::Binary(Binary::Sub, high, less));
        shift(f, Binary::ShrSigned, high, l - 1)
    } else {
        let wide = make(f, Pure::Convert(Convert::SignExtend, Type::I64, a));
        let m = f.number(Type::I64, m as i64);
        let product = make(f, Pure::Binary(Binary::Mul, wide, m));
        let q = shift(f, Binary::ShrSigned, product, bits + l - 1);
        make(f, Pure::Convert(Convert::Truncate, t, q))
    };
    // One more below 0.
    make(f, Pure::Binary(Binary::Sub, q, sign))
}

#[test]
fn quotients_are_right() {
    use crate::interp::{divide, run, Outcome, World};
    let all = [
        1u64,
        2,
        3,
        5,
        7,
        10,
        11,
        100,
        125,
        641,
        1000,
        65535,
        65537,
        1_000_000_007,
        6_700_417,
        u64::MAX / 3,
        u64::MAX / 5 * 2,
    ];
    let near = (1..64).flat_map(|n| [(1u64 << n) - 1, 1 << n, (1 << n) + 1]);
    let divisors: Vec<u64> = all.into_iter().chain(near).flat_map(|d| [d, d.wrapping_neg()]).collect();
    for t in [Type::I8, Type::I16, Type::I32, Type::I64] {
        for o in [Division::Unsigned, Division::Signed, Division::RemUnsigned, Division::RemSigned] {
            for d in divisors.iter().map(|d| d & t.mask()) {
                let mut f = Func::default();
                let b = f.block();
                let a = f.parameter(b, t);
                let by = f.number(t, d as i64);
                let Some(q) = by_constant(&mut f, o, a, by) else {
                    continue;
                };
                f.blocks[b].end = End::Return(vec![q]);
                let more = (0..40).map(|i| 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(i * i + 1).rotate_left(i as u32));
                let edges =
                    [0, 1, d, d.wrapping_sub(1), d.wrapping_add(1), t.mask(), t.mask() >> 1, (t.mask() >> 1) + 1];
                let times = [t.mask() / d.max(1) * d, (t.mask() / d.max(1) * d).wrapping_sub(1)];
                for x in edges.into_iter().chain(times).chain(more).map(|x| x & t.mask()) {
                    if let Some(want) = divide(o, t, x, d) {
                        let got = run(&f, &[x], &mut World::default(), 10);
                        assert_eq!(got, Outcome::Returned(vec![want]), "{o:?} {x} by {d}, {t:?}");
                    }
                }
            }
        }
    }
}
