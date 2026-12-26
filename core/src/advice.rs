//! Lints about bodies that rustc only warns of: they are looked for if the program or the command line asks for lints,
//! so `Fx::lnt` is there. What depends on types is noted in `Fx::sures` and told by `settle_advice` once these are
//! known.
use super::*;
use crate::{
    lint::{assigns, begins, close, extent, l, open, regions},
    X0,
};

/// In place of an operation in `Fx::sures`, below those of denied.rs. An argument is dropped or forgotten, a `for` loop
/// iterates, a closure for `map` gives nothing.
pub const GIVEN: u8 = 246;
pub const ITERATED: u8 = 245;
pub const MAPPED: u8 = 244;
/// A method was called for a value that nothing holds, which gives a pointer into it.
pub const POINTED: u8 = 243;
/// `x as T`.
pub const CASTED: u8 = 242;

/// Where the path of the call begins whose arguments begin at `from`.
fn callee(g: &G, from: u32) -> u32 {
    let mut q = from - 1;
    while g.tok(q - 1) == k::PATH && matches!(g.tok(q - 2) & 63, k::IDENT | k::KW) {
        q -= 2;
    }
    q
}
/// Is the call at `q`, which ends at `end`, all that an arm of a `match` does, with an argument that does something?
fn is_arm(g: &G, q: u32, from: u32, end: u32) -> bool {
    let acts = (from + 1..end).any(|q| matches!(g.tok(q) & 63, k::LP | k::LC | k::MACID | k::EQ..=k::OREQ));
    acts && g.tok(q - 1) == k::FATARROW && matches!(g.tok(end + 1) & 63, k::COMMA | k::RC)
}
/// Is the version of Rust in `#[deprecated(since = "..")]` still to come?
fn to_come(since: &str) -> bool {
    let mut l = since.split('.').map(|n| n.parse::<u32>());
    match (l.next(), l.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) > (1, 100),
        _ => since == "TBD",
    }
}
/// The items of the program with `#[deprecated]`: where the attribute is, what is in its brackets, and where the item
/// ends.
fn deprecated_items(g: &G) -> Vec<(u32, u32, u32)> {
    let mut items = vec![];
    for (a, b) in regions(g, false) {
        for q in a..b {
            if g.tok(q) == k::HASH && g.tok(q + 1) & 63 == k::LB && g.name_at(q + 2) == Some("deprecated") {
                items.push((q, close(g, q + 1), extent(g, q, b)));
            }
        }
    }
    items.sort_unstable();
    items
}
/// Does the expression that ends at `z` give a new value? Not a variable, a field, an element or a literal.
fn is_temporary(g: &G, z: u32) -> bool {
    let a = match g.tok(z) & 63 {
        k::RP | k::RB | k::RC => open(g, z),
        _ => return false,
    };
    match g.tok(z) & 63 {
        k::RP => {
            let called = matches!(g.tok(a - 1) & 63, k::IDENT | k::GT | k::SHR | k::BANG);
            if called {
                return true;
            }
            // In parentheses: an operator with two operands, or what is the last thing in it.
            let first = g.tok(a + 1);
            if matches!(first & 63, k::AND | k::ANDAND | k::STAR | k::BANG | k::MINUS) {
                return false;
            }
            let mut q = a + 1;
            while q < z {
                if g.tok(q) == k::PLUS {
                    return true;
                }
                q = if matches!(g.tok(q) & 63, k::LP | k::LB | k::LC) {
                    close(g, q)
                } else {
                    q
                } + 1;
            }
            is_temporary(g, z - 1)
        }
        // `vec![..]`, but no array and no element.
        k::RB => g.tok(a - 1) == k::BANG && g.name(g.tok(a - 2) >> 6) == "vec",
        _ => g.tok(a - 1) != kw(s::CONST),
    }
}
/// Is what is at `q` in the argument of a call, so that values without a name live as long as the call takes?
fn in_argument(g: &G, mut q: u32) -> bool {
    loop {
        q -= 1;
        match g.tok(q) & 63 {
            k::RP | k::RB | k::RC => q = open(g, q),
            k::LP if matches!(g.tok(q - 1) & 63, k::IDENT | k::GT | k::SHR | k::RP) => return true,
            // Only the last expression of a block belongs to what is around it.
            k::LC => {
                let e = close(g, q);
                let mut p = q + 1;
                while p < e {
                    if g.tok(p) == k::SEMI {
                        return false;
                    }
                    p = if matches!(g.tok(p) & 63, k::LP | k::LB | k::LC) {
                        close(g, p)
                    } else {
                        p
                    } + 1;
                }
            }
            k::EOF | k::GAP => return false,
            _ => {}
        }
        if q == 0 {
            return false;
        }
    }
}
impl G {
    /// The identifier at `q`.
    pub fn name_at(&self, q: u32) -> Option<&str> {
        let t = self.tok(q);
        (t & 63 == k::IDENT).then(|| self.name(t >> 6))
    }
    /// The attribute that makes what is at `q` deprecated: that of the innermost item around it which has one.
    fn deprecated_by(&self, q: u32) -> Option<(u32, u32)> {
        let items = self.lint.deprecated.get_or_init(|| deprecated_items(self));
        if items.is_empty() {
            return None;
        }
        let q = self.written(q);
        items.iter().rev().find(|x| x.0 <= q && q < x.2).map(|x| (x.0 + 2, x.1))
    }
}

/// What the attribute `deprecated` says, `own` of an item or `by_item` of one around it, if that is a reason to warn at
/// `q`. `lib`: the item is of the library.
fn note_of(g: &G, own: Option<(u32, u32)>, by_item: Option<(u32, u32)>, lib: bool, q: u32) -> Option<String> {
    let (a, b) = own.or(by_item)?;
    let text = |name: &str| {
        (a..b)
            .find(|q| g.name_at(*q) == Some(name) && g.tok(q + 1) == k::EQ && g.tok(q + 2) & 63 == k::STR)
            .map(|q| g.lit_str(q + 2).trim_matches('"').to_string())
    };
    if lib && text("since").is_some_and(|s| to_come(&s)) || by_item.is_some() && by_item == g.deprecated_by(q) {
        return None;
    }
    Some(text("note").map_or(String::new(), |n| format!(": {n}")))
}
/// The same for item `x`, which is named at `q`.
pub fn old_note(g: &G, x: crate::glob::Def, q: u32) -> Option<String> {
    let at = crate::collect::def_at(g, x)?;
    let by_item = if g.mine(at) { g.deprecated_by(at) } else { None };
    note_of(g, crate::collect::item_attr(g, at, "deprecated"), by_item, !g.mine(at), q)
}

impl Fx<'_> {
    /// Constant or static `x` was named before the cursor, maybe by what a macro was given: olds.rs only reads the text.
    #[cold]
    #[inline(never)]
    pub(super) fn advise_constant(&self, x: crate::glob::Def) {
        let (g, q) = (self.g, self.p - 1);
        if self.dead || g.old.making || !g.mine(q) || g.tok(q) & 63 != k::IDENT {
            return;
        }
        crate::dead::olds::told(g, x, q);
    }
    /// Fn `f` is called, with the arguments of its parameters from `gv` on. The cursor is behind the call.
    #[cold]
    #[inline(never)]
    pub(super) fn advise_call(&mut self, f: usize, fun: &Func, gv: u32) {
        if self.cmode {
            return self.advise_const_call(f, fun);
        }
        let (g, end) = (self.g, self.p - 1);
        if g.tok(end) & 63 != k::RP || !self.listens(end) {
            return;
        }
        let from = open(g, end);
        if fun.has_self && g.tok(from - 2) == k::DOT && fun.tr & crate::glob::IMPLF == 0 {
            if let Some(l) = &mut self.lnt {
                l.methods.push((from - 1, fun.of_trait().unwrap_or(NONE)));
            }
        }
        if fun.has_self && fun.nparams != 0 {
            self.boxed_in_vain(fun, from, gv);
            let receiver = g.tylist[fun.params as usize];
            if mods(receiver) != 0 {
                let receiver = self.inst(receiver, gv);
                self.advise_copied(from - 1, self.der(receiver).1);
            }
        }
        if f >= g.base.fns as usize {
            self.in_later_prelude(fun, from, gv);
            return self.deprecated(f, fun, from);
        }
        let module = g.name(g.modules[fun.module as usize].name);
        match g.name(fun.name) {
            name @ ("drop" | "forget") if module == "mem" && fun.tr == 0 && !fun.has_self => {
                let q = callee(g, from);
                if !is_arm(g, q, from, end) {
                    self.sures.push((q, GIVEN, self.ltl[gv as usize], (name == "forget") as i64, 0));
                }
            }
            "map" if fun.tr != 0 && fun.np >= 3 && module == "iterator" && g.tok(end + 1) == k::SEMI => {
                let q = begins(g, end);
                if g.tok(q) != kw(s::LET) && g.tok(q) != kw(s::RETURN) && !assigns(g, q, end) {
                    self.sures.push((q, MAPPED, self.ltl[gv as usize + 1], 0, 0));
                }
            }
            _ => {}
        }
        self.deprecated(f, fun, from);
    }
    /// Fn `f` is called for the value of a constant. The cursor is behind the call.
    #[cold]
    #[inline(never)]
    pub(super) fn advise_const_call(&mut self, f: usize, fun: &Func) {
        let (g, end) = (self.g, self.p - 1);
        if g.tok(end) & 63 == k::RP && !self.dead && !g.old.making && g.mine(end) {
            self.deprecated(f, fun, open(g, end));
        }
    }
    /// The prelude of 2024 has two traits more, with `poll` and `into_future`, which other traits may also have.
    fn in_later_prelude(&mut self, fun: &Func, from: u32, gv: u32) {
        let g = self.g;
        if fun.of_trait().is_none() || !g.lint.wants(l::rust_2024_prelude_collisions) || g.edition_of(from) >= "2024" {
            return;
        }
        let name = g.name(fun.name);
        let q = callee(g, from);
        if g.tok(q - 1) != k::DOT || !(name == "into_future" || name == "poll" && self.pinned_mut(gv)) {
            return;
        }
        let mut start = begins(g, q - 2);
        if let Some(at) = (start..q).find(|i| g.tok(*i) == k::EQ && g.tok(start) == kw(s::LET)) {
            start = at + 1;
        }
        g.lint.note(
            start,
            l::rust_2024_prelude_collisions,
            format!("trait method `{name}` will become ambiguous in Rust 2024"),
        );
    }
    /// Is the type at `gv` a `Pin<&mut _>`?
    fn pinned_mut(&self, gv: u32) -> bool {
        let Some(t) = self.ltl.get(gv as usize).map(|t| self.sh(*t)) else {
            return false;
        };
        match self.lk_any(t) {
            Lt::App(d, a, _) if d == self.lang(La::PIN) => {
                let x = self.telem(t, a, 0);
                mods(self.sh(x)) == MUTREF
            }
            _ => false,
        }
    }
    /// Fn `f` of the library, just called outside of `unsafe`, needs that since 2024.
    #[cold]
    pub(super) fn safe_before(&self, fun: &Func) {
        let g = self.g;
        let end = self.p - 1;
        if !g.lint.wants(l::deprecated_safe_2024) || !g.mine(end) {
            return;
        }
        let of = fun
            .of_trait()
            .map_or(String::new(), |t| format!("{}::", g.name(g.traits[t as usize].name)));
        g.lint.note(
            end,
            l::deprecated_safe_2024,
            format!(
                "call to deprecated safe function `{}::{of}{}` is unsafe and requires unsafe block",
                g.module_path(fun.module),
                g.name(fun.name)
            ),
        );
    }
    /// `Box::new(x).len()`: a reference to `x` does.
    fn boxed_in_vain(&mut self, fun: &Func, from: u32, gv: u32) {
        let g = self.g;
        if g.tok(from - 2) != k::DOT || g.tok(from - 3) & 63 != k::RP {
            return;
        }
        let a = open(g, from - 3);
        if g.name_at(a - 1) != Some("new") || g.tok(a - 2) != k::PATH || g.name_at(a - 3) != Some("Box") {
            return;
        }
        let me = g.tylist[fun.params as usize];
        let me = if fun.np != 0 { self.inst(me, gv) } else { me };
        let me = self.norm(me, true);
        if mods(me) == 0 {
            return;
        }
        let (outer, inner) = self.der(me);
        // One that takes the `Box` itself needs it.
        let inner = self.sh(inner);
        if !matches!(outer, REF | MUTREF) || inner & LOCAL == 0 && g.is_box(inner) {
            return;
        }
        denied::found(g, a - 3, l::unused_allocation, "unnecessary allocation, use `&` instead");
    }
    fn deprecated(&mut self, f: usize, fun: &Func, from: u32) {
        let g = self.g;
        // `let f = old; f()`: told where it is named.
        if g.tok(from - 1) & 63 == k::IDENT
            && !matches!(g.tok(from - 2), k::PATH | k::DOT)
            && self.var_at(from - 1, g.tok(from - 1) >> 6) != 0
        {
            return;
        }
        let own = crate::collect::fn_attr(g, f as u32, "deprecated");
        let by_item = if g.mine(fun.sig) {
            g.deprecated_by(fun.sig)
        } else {
            None
        };
        let Some(note) = note_of(g, own, by_item, g.in_lib(fun.module), from) else {
            return;
        };
        let what = if fun.has_self {
            "method"
        } else if fun.tr != 0 || fun.self_ty != NONE {
            "associated function"
        } else {
            "function"
        };
        denied::found(g, from - 1, l::deprecated, format!("use of deprecated {what} `{}`{note}", g.name(fun.name)));
    }
    /// The method whose name is at `q` was called for a value of type `ty`; the cursor is behind the call.
    #[cold]
    pub(super) fn advise_pointer(&mut self, q: u32, ty: Ty) {
        let g = self.g;
        if !matches!(g.name_at(q), Some("as_ptr" | "as_mut_ptr" | "as_non_null" | "get" | "as_bytes_ptr"))
            || !self.listens(q)
        {
            return;
        }
        if is_temporary(g, q - 2) && !in_argument(g, q) {
            self.sures.push((q, POINTED, ty, 0, 0));
        }
    }
    /// Does a value of type `ty` own the memory that its pointers go to?
    fn owns(&self, ty: Ty) -> bool {
        let g = self.g;
        if ty & LOCAL != 0 {
            return false;
        }
        if g.is_box(ty) {
            let inner = g.boxed(ty);
            let unsized_ = mods(inner) == 0 && (inner == t::STR || matches!(g.tys[inner as usize], Tk::Slice(_)));
            return unsized_
                || self.adt_of(inner).is_some_and(|a| g.name(g.adts[a as usize].name) == "CStr")
                || self.owns(inner);
        }
        if mods(ty) == 0 && matches!(g.tys[ty as usize], Tk::Array(..)) {
            return true;
        }
        let Some(a) = self.adt_of(ty) else { return false };
        let a = &g.adts[a as usize];
        !g.mine(a.tok)
            && matches!(
                g.name(a.name),
                "String" | "Vec" | "CString" | "MaybeUninit" | "Cell" | "UnsafeCell" | "SyncUnsafeCell"
            )
    }
    /// The `for` loop at `keyword` has something of type `ty` to iterate on, at `q`. What a macro of another crate
    /// loops over is its own affair.
    #[cold]
    pub(super) fn advise_for(&mut self, keyword: u32, q: u32, ty: Ty) {
        if self.listens(q) && self.g.mine(self.g.written(keyword)) {
            self.sures.push((q, ITERATED, ty, 0, 0));
        }
    }
    /// A fn item was cast to an integer; the cursor is behind the type.
    #[cold]
    pub(super) fn advise_cast(&self) {
        if self.listens(self.p - 1) {
            let mut q = self.p - 1;
            while self.g.tok(q) != kw(s::AS) {
                q -= 1;
            }
            denied::found(
                self.g,
                q,
                l::function_casts_as_integer,
                "direct cast of function item into an integer",
            );
        }
    }
    /// The `as` at `at` casts from one type to the other. `from` is only known later.
    #[cold]
    pub(super) fn advise_as(&mut self, at: u32, from: Ty, to: Ty) {
        let g = self.g;
        if !(g.lint.wants(l::trivial_casts) || g.lint.wants(l::trivial_numeric_casts)) || g.old.making || !g.mine(at) {
            return;
        }
        self.sures.push((at, CASTED, from, to as i64, 0));
    }
    fn is_object(&self, ty: Ty) -> bool {
        mods(ty) == 0
            && if ty & LOCAL != 0 {
                matches!(self.lk(ty), Lt::Dyn(..))
            } else {
                matches!(self.g.tys[ty as usize], Tk::Dyn(..))
            }
    }
    /// Would the value at `at` become a `to` by itself, also without the cast?
    fn settle_cast(&mut self, at: u32, from: Ty, to: Ty) {
        let g = self.g;
        let (from, to) = (self.norm(from, true), self.norm(to, true));
        if from == t::NEVER {
            return;
        }
        let pointer = |ty: Ty| mods(ty) != 0;
        let trivial = if pointer(from) && pointer(to) {
            let ((from, old), (to, new)) = (self.der(from), self.der(to));
            // `(&x as &dyn A).f()` may say which `f` is meant.
            let upcast = to <= MUTREF && old != new && self.is_object(old) && self.is_object(new);
            if upcast {
                let end = g.skip_ty(at + 1);
                if g.tok(end) & 63 == k::RP && g.tok(end + 1) == k::DOT {
                    return;
                }
            }
            let unsized_ = self.is_object(new)
                || matches!(self.lk_any(new), Lt::Slice(_))
                || new & LOCAL == 0 && mods(new) == 0 && matches!(g.tys[new as usize], Tk::Slice(_));
            from <= MUTREF && (to <= MUTREF || old == new || unsized_)
        } else if pointer(from) || pointer(to) {
            false
        } else {
            // What is no number and no fn pointer cannot be cast to anything else than what it is.
            from == to || !(is_int(to) || is_float(to) || to == t::CHAR || to == t::BOOL)
        };
        if !trivial {
            return;
        }
        let number = |ty: Ty| is_int(ty) || is_float(ty);
        let numeric = number(from) && number(to);
        let (lint, what) = if numeric {
            (l::trivial_numeric_casts, "trivial numeric cast")
        } else {
            (l::trivial_casts, "trivial cast")
        };
        denied::found(g, begins(g, at - 1), lint, format!("{what}: `{}` as `{}`", self.tn(from), self.tn(to)));
    }
    /// The field name at the cursor is that of a pattern with `:`, which may be a variable of the same name.
    #[cold]
    pub(super) fn advise_field(&mut self) {
        let (g, q) = (self.g, self.p);
        let mut p = q + 2;
        while g.tok(p) == kw(s::REF) || g.tok(p) == kw(s::MUT) {
            p += 1;
        }
        let same = g.tok(p) == g.tok(q) && g.tok(q) & 63 == k::IDENT && matches!(g.tok(p + 1) & 63, k::COMMA | k::RC);
        // Without `ref` or `mut` it may be a constant.
        let binds = || {
            let n = g.tok(q) >> 6;
            p > q + 2
                || g.patsym.raw_get(n) & 1 == 0
                || !matches!(dk(self.scoped(self.module, n, 1)), d::CONST | d::CTOR | d::VARIANT)
        };
        if same && q < X0 && binds() && self.listens(q) {
            denied::found(
                g,
                q,
                l::non_shorthand_field_patterns,
                format!("the `{}:` in this pattern is redundant", g.name(g.tok(q) >> 6)),
            );
        }
    }
    /// The types are known now.
    #[cold]
    pub(super) fn settle_advice(&mut self, q: u32, o: u8, ty: Ty, x: i64) {
        let g = self.g;
        let ty = self.norm(ty, true);
        let (outer, inner) = if mods(ty) != 0 { self.der(ty) } else { (0, ty) };
        let is_ref = matches!(outer, REF | MUTREF);
        match o {
            POINTED => {
                if self.owns(ty) {
                    denied::found(
                        g,
                        q,
                        l::dangling_pointers_from_temporaries,
                        format!(
                            "this creates a dangling pointer because temporary `{}` is dropped at end of statement",
                            self.tn(ty)
                        ),
                    );
                }
            }
            GIVEN => {
                let (name, lint) = match (x == 0, is_ref) {
                    (true, true) => ("drop", l::dropping_references),
                    (true, false) => ("drop", l::dropping_copy_types),
                    (false, true) => ("forget", l::forgetting_references),
                    (false, false) => ("forget", l::forgetting_copy_types),
                };
                if !is_ref && (ty & LOCAL != 0 || self.builtin(COPY, ty) == 0) {
                    return;
                }
                let what = if is_ref {
                    "a reference instead of an owned value"
                } else {
                    "a value that implements `Copy`"
                };
                denied::found(g, q, lint, format!("calls to `std::mem::{name}` with {what} does nothing"));
            }
            ITERATED => {
                let Some(a) = self.adt_of(if is_ref { inner } else { ty }) else {
                    return;
                };
                let what = if a == g.lang[La::OPTION as usize] {
                    "an `Option`"
                } else if a == g.lang[La::RESULT as usize] {
                    "a `Result`"
                } else {
                    return;
                };
                denied::found(
                    g,
                    q,
                    l::for_loops_over_fallibles,
                    format!("for loop over {what}. This is more readably written as an `if let` statement"),
                );
            }
            CASTED => self.settle_cast(q, ty, x as Ty),
            habits::DOUBLED => self.settle_double(q, ty, x as Ty),
            _ => {
                if ty == t::UNIT {
                    denied::found(g, q, l::map_unit_fn, "`Iterator::map` call that discard the iterator's values");
                }
            }
        }
    }
}
