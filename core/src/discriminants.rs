//! The discriminants of enums. The text gives some, others are one more than the one before.
use crate::{
    ceval::{wide_of, Around, Unnamed},
    fx::wide::is_wide,
    glob::*,
    lex::*,
};

/// See `G::disc`. Serial, like `fields`: later on all are known.
#[cold]
pub fn need(g: &G, v: VariantId) -> i64 {
    if g.variants[v].state.peek() == DiscIs::KnownWide {
        return mixed(wide_of(g, Ty::of_bits(g.variants[v].disc.peek() as u32)) as i128);
    }
    let a = g.adts[g.variants[v].adt];
    let ty = a.int_type().unwrap_or(t::ISIZE);
    let is_wide = is_wide(ty);
    let give = |v: VariantId, value: i128| {
        let x = &g.variants[v];
        let (disc, state) = if is_wide {
            (g.val128(ty, value as u128).bits() as i64, DiscIs::KnownWide)
        } else {
            (value as i64, DiscIs::Known)
        };
        x.disc.set(disc);
        x.state.set(state);
    };
    // The last one at or before `v` that is known or written.
    let mut before = a.variants.run(v.behind(a.variants) + 1).rev();
    let is_told = |i: &VariantId| g.variants[*i].state.peek().is_known() || g.variants[*i].tok != 0;
    let first = before.find(is_told).unwrap_or(a.variants);
    let x = &g.variants[first];
    if x.state.peek() == DiscIs::Evaluating {
        let names = format!("{}::{}", g.name(a.name), g.name(x.name));
        crate::fail::cycle(x.tok.max(a.tok), format!("evaluating the discriminant of `{names}`"));
    }
    if x.state.peek() == DiscIs::Unknown && x.tok != 0 {
        x.state.set(DiscIs::Evaluating);
        let around = Around::of_type(a.ty);
        let text = Unnamed { p: x.tok, module: a.module, around, ty, is_operand: false };
        let (value, p) = crate::fail::guard(|| text.number(g)).unwrap_or_else(|error| {
            // Whoever asks again hears the same.
            x.state.set(DiscIs::Unknown);
            error.raise()
        });
        if g.tok(p) != k::COMMA && g.tok(p).kind() != k::RC {
            crate::fail::syntax(p, "expected one of `,` or `}`");
        }
        give(first, value);
    }
    if !x.state.peek().is_known() {
        give(first, 0);
    }
    let (mut value, largest) = (g.disc128(first), largest(g, ty));
    for next in first.nth(1).run(v.behind(first)) {
        if value == largest {
            fail(crate::attr::variant_at(g, &a, next.behind(a.variants)), "enum discriminant overflowed");
        }
        value = value.wrapping_add(1);
        if !is_wide {
            value = value as i64 as i128;
        }
        give(next, value);
    }
    if is_wide {
        mixed(value)
    } else {
        value as i64
    }
}

/// The largest discriminant of type `ty`, as `G::disc128` has it: one of 64 bits always has a sign, and so has a
/// `u128`.
fn largest(g: &G, ty: Ty) -> i128 {
    match ty {
        t::I128 => i128::MAX,
        t::U128 => -1,
        _ => {
            let kind = g.layout(ty).kind;
            let unused = 64 - (8 << (kind & 3));
            let largest = if kind & 4 != 0 {
                i64::MAX >> unused
            } else {
                (u64::MAX >> unused) as i64
            };
            largest as i128
        }
    }
}
