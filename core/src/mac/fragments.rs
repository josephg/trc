//! The kinds of fragments, `$x:expr` and so on.
use super::*;

/// Kinds of fragments: `sym - FR_BLOCK`.
pub mod fr {
    pub const BLOCK: u32 = 0;
    pub const EXPR: u32 = 1;
    pub const EXPR21: u32 = 2;
    pub const IDENT: u32 = 3;
    pub const ITEM: u32 = 4;
    pub const LIFETIME: u32 = 5;
    pub const LITERAL: u32 = 6;
    pub const META: u32 = 7;
    pub const PAT: u32 = 8;
    pub const PATP: u32 = 9;
    pub const PATH: u32 = 10;
    pub const STMT: u32 = 11;
    pub const TT: u32 = 12;
    pub const TY: u32 = 13;
    pub const VIS: u32 = 14;
}
/// Whether a matched fragment (row) that is passed on can be matched as another kind (column): yes, no, `e`: it is
/// tried and fails, `?`: depends on what is in it. From rustc 1.100, by experiment.
pub(super) const FITS: [&[u8; 15]; 15] = [
    b"yyynennnnnnyynn",
    b"eyynen?eyyeyynn",
    b"eyynen?eyyeyynn",
    b"nnnnnnnnnnnnnnn",
    b"nnnnynnnnnnyynn",
    b"nnnnnnnnnnnnnnn",
    b"eyynenyeyyeyynn",
    b"nnnnennyeeeeynn",
    b"nnnnenneyyeeynn",
    b"nnnnenneyyeeynn",
    b"nyynenn?yyyyyyn",
    b"ennnennenneyynn",
    b"nnnnnnnnnnnnnnn",
    b"nnnnenn?ee?eyyn",
    b"nnnnynnnnnnyyny",
];

impl G {
    /// An `expr` of a program before 2024 is what `expr_2021` is later.
    pub fn frag_name(&self, kind: u32) -> &'static str {
        let k = if kind == fr::EXPR21 && self.crates.last().is_some_and(|c| c.edition.as_str() < "2024") {
            fr::EXPR
        } else {
            kind
        };
        PRE[(s::FR_BLOCK + k) as usize]
    }
}
