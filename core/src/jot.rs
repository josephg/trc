//! What the main pass notes for the borrow checker while it reads a body: which variable a name is, what a method takes, where the
//! expansion of a macro is. `reread.rs` reads the tokens once more with these notes and decides none of that again.
use super::*;

/// `k` says something about the token `tk`.
#[derive(Clone, Copy)]
pub struct Jot { pub tk: u32, pub k: u32, pub a: u32, pub b: u32 }
impl Jot {
    /// In the order of the tokens.
    #[inline]
    pub fn key(&self) -> u64 { (self.tk as u64) << 32 | self.k as u64 }
}
/// The name is that of the variable bound at token `a`.
pub const USE: u32 = 0;
/// The name is bound here, to a value of type `a` in the way `b`: 0, `REF` or `MUTREF`.
pub const BINDS: u32 = 1;
/// The path that starts here is `a`; in a pattern it ends before `b`.
pub const PATH: u32 = 2;
/// The braces that open here are those of a value of `a`.
pub const LIT: u32 = 3;
/// The operand that ends here has type `a`.
pub const TYPE: u32 = 4;
/// This name is that of field `a`, of type `b`; `PART | i` of a tuple.
pub const FIELD: u32 = 5;
pub const PART: u32 = 1 << 31;
/// What was read up to here was followed by `Deref::deref`, to a place of type `a`.
pub const OVER: u32 = 6;
/// `Index::index` with the `]` here gave a place of type `a`.
pub const INDEX: u32 = 7;
/// The method takes its receiver, a place of type `b`, by value or in the way `a`.
pub const METHOD: u32 = 8;
/// The value called at this `(` has type `b` and is `FnOnce` (1), `FnMut` (2), `Fn` (3) or a pointer (0).
pub const CALLEE: u32 = 9;
/// The call that ends here gives a value of type `a`, which may be one without values.
pub const ENDS: u32 = 10;
/// The argument that ends here is for a parameter of a type not known yet: a `&mut` moves.
pub const MOVED: u32 = 11;
/// The macro called here gave the tokens `a..b`.
pub const MACRO: u32 = 12;
/// The text in the list that ends here names an argument: the tokens `a..b`.
pub const WORD: u32 = 13;
/// The assignment operator is that of a trait.
pub const OP: u32 = 14;
/// The `&mut` that ends here becomes a `&` or a raw pointer.
pub const SHARED: u32 = 15;
/// A value of type `a`, one that may move, was taken out of a place: so far `a` in the notes of the main pass is the only witness of a move.
pub const TAKEN: u32 = 16;

#[derive(Default)]
pub struct Jots {
    pub on: bool,
    pub l: Vec<Jot>,
    /// Where the next variable is bound.
    pub at: u32,
    /// Where each of `Fx::vars` was.
    pub vars: Vec<u32>,
    /// Types of which it is known whether they have values, as seen from the module `from`.
    pub none: std::collections::HashMap<Ty, bool, Bh>,
    pub from: u32,
    /// The type of the last note `TAKEN`.
    pub took: Ty,
    /// Where the value of a constant starts.
    pub start: u32,
}
impl Jots {
    pub fn clear(&mut self) {
        self.l.clear();
        self.took = 0;
        self.vars.clear();
    }
}

impl Fx<'_> {
    #[cold]
    #[inline(never)]
    pub(super) fn jot(&mut self, k: u32, tk: u32, a: u32, b: u32) { self.bk.l.push(Jot { tk, k, a, b }); }
    /// The type of the operand before the cursor.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_type(&mut self, e: E) { self.jot(TYPE, self.p - 1, e.ty(), 0); }
    #[cold]
    #[inline(never)]
    pub(super) fn jot_use(&mut self, tk: u32, i: u32) {
        let at = self.bk.vars.get(i as usize).copied().unwrap_or(NONE);
        self.jot(USE, tk, at, 0);
    }
    /// A call was made that gives `ret`.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_result(&mut self, ret: Ty) { if ret == t::NEVER || ret >= t::NPRIM && mods(ret) == 0 { self.jot(ENDS, self.p - 1, ret, 0); } }
    /// Of the arguments of a call of `f`, whose notes are from `from` on: a bound such as `I: Tr<T>` may have told what `T` is before the argument
    /// for it was read, which then is borrowed again. rustc looks whether only one impl fits; here that is not known, and a `&mut` does not move.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_told(&mut self, f: usize, gv: u32, from: usize) {
        let g = self.g;
        let fun = &g.fns[f];
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        let mut l = self.bk.l.split_off(from);
        l.retain(|n| {
            if n.k != MOVED { return true; }
            let Some(i) = (0..fun.np as u32).find(|i| self.ltl[(gv + i) as usize] == n.a) else { return true };
            !bounds.iter().any(|b| b.args != t::PARAM0 + i && g.occurs(b.args, i))
        });
        self.bk.l.extend(l);
    }
    /// The last variable is new.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_var(&mut self, ty: Ty) {
        let i = self.vars.len() - 1;
        self.bk.vars.resize(i, NONE);
        self.bk.vars.push(self.bk.at);
        self.jot(BINDS, self.bk.at, ty, 0);
    }
    /// The place `e` is used by value.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_taken(&mut self, e: E) {
        let t = e.ty();
        if t < t::NPRIM || !matches!(e.v(), V::Var(_) | V::L(..)) || mods(t) != 0 && self.der(t).0 != MUTREF { return; }
        if self.bk.took != t { self.bk.took = t; self.jot(TAKEN, self.p, t, 0); }
    }
    /// A pattern binds the name at `tk`.
    #[cold]
    #[inline(never)]
    pub(super) fn jot_binding(&mut self, tk: u32, ty: Ty, mode: u32) {
        self.bk.at = tk;
        let ty = if mode == 0 { ty } else { let t = self.sh(ty); self.ptr_to(t, mode) };
        self.jot(BINDS, tk, ty, mode);
    }
    #[cold]
    #[inline(never)]
    pub(super) fn jot_def(&mut self, tk: u32, def: Def) { self.jot(PATH, tk, def, self.p); }
}
