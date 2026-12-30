//! Checks that builds for debugging have, as those of rustc
//! (`compiler/rustc_mir_transform/src/check_{alignment,null,enums}.rs`): is a raw pointer that is read, written or
//! borrowed through null or not aligned, and does `transmute` give a value that the enum has? Not in the library, and
//! nothing for code without raw pointers and `transmute`. A check that fails ends the program: `pn::NULL` and what
//! follows it.
use super::*;
use crate::pre::{CHECKED, NOCHK};
use derust_lower::Tags;

impl Fx<'_> {
    /// The checks of a fn of another crate, as in rustc: those for raw pointers are where that crate has them, and
    /// those for overflow too; but if it is generic or `#[inline]`, this one has to have them as well. Returns the bits
    /// of `Body::lib`.
    #[cold]
    #[inline(never)]
    pub(super) fn checks(&mut self, fun: &Func) -> u8 {
        let g = self.g;
        if self.theirs.0 != Some(fun.module) {
            let r = g.crate_of(fun.module);
            let has = |n: &str| g.crates.iter().any(|c| c.root == r && c.has(n));
            self.theirs = (Some(fun.module), has("overflow_checks"), has("ub_checks"));
        }
        self.ub = self.theirs.2;
        if !self.theirs.1 {
            if self.unmarked(fun.sig) {
                NOCHK
            } else {
                0
            }
        } else if fun.np != 0 || !g.opt.has(crate::opt::WRAP) || self.inline(fun.sig) {
            0
        } else {
            CHECKED
        }
    }
    /// The same for a fn of a library of a project, whose crates have different checks for overflow: the crate itself
    /// reads it, for all others.
    #[cold]
    #[inline(never)]
    pub(super) fn checks_for_others(&mut self, fun: &Func) -> u8 {
        let has_checks = !self.g.opt.has(crate::opt::WRAP);
        if !has_checks {
            if self.unmarked(fun.sig) {
                NOCHK
            } else {
                0
            }
        } else if fun.np != 0 || self.inline(fun.sig) {
            0
        } else {
            CHECKED
        }
    }
    fn inline(&self, sig: u32) -> bool {
        let Some(n) = self.g.syms.find("inline") else {
            return false;
        };
        let (g, mut q) = (self.g, sig - 1);
        // The first one counts.
        let mut r = false;
        loop {
            q -= 1;
            let t = g.tok(q);
            match t.kind() {
                k::SEMI | k::LC | k::RC => return r,
                k::IDENT if t.payload() == n => {
                    r = g.tok(q + 1).kind() != k::LP || g.name(g.tok(q + 2).payload()) != "never"
                }
                _ => {}
            }
        }
    }
    /// What tells the variants of the enum `to`, if it can be told here, when a value of type `from` becomes one.
    pub(super) fn valid_tags(&self, from: Ty, to: Ty) -> Tags {
        let g = self.g;
        if !self.conc(to) || mods(to) != 0 || self.adt_of(to).is_none_or(|a| !g.adts[a].is_enum()) {
            return Tags::Any;
        }
        let lx = g.lx(to);
        if lx.un {
            // Another check tells of a value that nobody can have.
            let is_told = self.conc(from) && g.lx(from).un;
            return if is_told { Tags::Any } else { Tags::None };
        }
        let enc = lx.enc;
        if enc.one != NONE || enc.kind & MIXW != 0 || g.layout(to).size == 0 {
            return Tags::Any;
        }
        let lg = enc.kind & 3;
        // The runs of values that it may have.
        let all = u64::MAX >> (64 - (8 << lg));
        let runs: Vec<(u64, u64)> = if enc.big == NONE {
            let a = &g.adts[self.adt_of(to).unwrap()];
            let mut l: Vec<u64> = a.variants.run(a.nvariants).map(|v| g.disc(v) as u64 & all).collect();
            l.sort_unstable();
            let mut r: Vec<(u64, u64)> = vec![];
            for v in l {
                match r.last_mut() {
                    Some(x) if x.1.wrapping_add(1) == v => x.1 = v,
                    _ => r.push((v, v)),
                }
            }
            if r.len() > 1 && r[0].0 == 0 && r[r.len() - 1].1 == all {
                r[0].0 = r.pop().unwrap().0;
            }
            r
        } else {
            match lx.niche {
                Some(n) if n.off == enc.off && n.lg == lg as u32 => vec![(n.lo, n.hi)],
                _ => return Tags::Any,
            }
        };
        if runs.iter().any(|r| r.1.wrapping_sub(r.0) & all == all) {
            return Tags::Any;
        }
        Tags::Runs { at: enc.off, kind: lg, runs }
    }
}
