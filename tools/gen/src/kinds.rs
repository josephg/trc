//! Expression node kinds and their target frequencies (SPEC §13.3).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum K {
    Path, MPath, Method, Call, Ctor, Field, Lit, Block, Ref, If, IfLet, Cmp, Assign, OpAssign, Arith, Match, Return,
    SLit, Tuple, Index, Deref, Cast, Logic, Bit, For, While, Loop, Other,
}
pub const NK: usize = K::Other as usize + 1;

pub const TARGET: [(&str, f64); NK] = [
    ("local/one-segment path", 355.0), ("multi-segment path", 60.0), ("method call", 135.0), ("call of a fn", 60.0),
    ("call of a constructor", 30.0), ("field access", 80.0), ("literal", 65.0), ("block", 22.0), ("& / &mut", 24.0),
    ("if", 18.0), ("if let", 6.0), ("comparison", 15.0), ("=", 12.0), ("op=", 4.0), ("+ - * / %", 12.0),
    ("match", 20.0), ("return", 16.0), ("struct literal", 10.0), ("tuple", 7.0), ("index", 14.0), ("unary *", 8.0),
    ("cast", 8.0), ("&& ||", 6.0), ("bit operators, shifts", 6.0), ("for", 5.0), ("while", 1.5), ("loop", 0.5),
    ("other", 0.0),
];

/// Targets of profile `real`, in the order of `TARGET`: the measured column of §13.3, with `?` as `match` and `return`.
pub const TARGET_REAL: [f64; NK] = [
    345.0, 64.0, 165.0, 45.0, 33.0, 78.0, 45.0, 23.0, 21.0, 17.0, 5.0, 12.0, 10.0, 2.5, 7.0, 20.0, 16.0, 9.0, 8.0, 8.0, 6.0, 5.8, 5.0, 4.4,
    3.4, 0.8, 0.5, 0.0,
];
