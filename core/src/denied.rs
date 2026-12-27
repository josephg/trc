//! Lints that rustc denies without being asked, about bodies: found where the construct is read, so that a program
//! without it does not pay. What is not certain is no
//! finding: a false alarm is worse than none. The levels come from lint.rs.
use super::*;
use crate::lint::{close, l, open};

/// In place of an operation in `Fx::sures`, for what is told only once the types are known; see also `lint::NULL`.
const UNDROPPED: u8 = 254;
const NO_ENUM: u8 = 253;
const COUNTED: u8 = 252;
const ZERO: u8 = 251;
const LOCK: u8 = 250;
const TO_MUT: u8 = 249;
const TO_NULL: u8 = 248;
/// A comparison with a number, for those who ask, see `limits`.
const USELESS: u8 = 247;
/// Whether `o` is one of these.
pub fn special(o: u8) -> bool {
    (habits::DOUBLED..=UNDROPPED).contains(&o)
}

/// Notes a finding.
#[cold]
pub fn found(g: &G, q: u32, lint: u8, m: impl Into<String>) {
    g.lint.note(g, q, lint, m.into());
}

/// The first cast of the operand in `a..e`, `x as T as U`: where its type ends.
fn first_cast(g: &G, mut a: u32, mut e: u32) -> Option<u32> {
    while g.tok(a).kind() == k::LP && close(g, a) + 1 == e {
        (a, e) = (a + 1, e - 1);
    }
    let (mut q, mut first, mut end) = (a, 0, 0);
    while q < e {
        let t = g.tok(q);
        match t.kind() {
            _ if t == kw(s::AS) => {
                if first == 0 {
                    first = q;
                } else if end == 0 {
                    end = q;
                }
            }
            k::LP | k::LB | k::NTO => q = close(g, q),
            k::STAR if first != 0 && !matches!(g.tok(q + 1), t if t == kw(s::CONST) || t == kw(s::MUT)) => return None,
            k::STAR | k::AND if first == 0 && q != a => return None,
            k::IDENT | k::KW | k::PATH | k::INT | k::STAR | k::AND => {}
            k::DOT if first == 0 => {}
            k::LT | k::GT if first != 0 => {}
            _ => return None,
        }
        q += 1;
    }
    if first == 0 {
        return None;
    }
    if g.tok(a).kind() == k::LP && close(g, a) + 1 == first {
        if let Some(r) = first_cast(g, a, first) {
            return Some(r);
        }
    }
    Some(if end == 0 { e } else { end })
}
/// Can an operand begin behind `t`, so that a `&` there is no operator with two?
fn before_operand(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC | k::COMMA | k::EQ | k::SEMI | k::FATARROW | k::COLON)
        || t == kw(s::RETURN)
}

impl Fx<'_> {
    pub(super) fn listens(&self, q: u32) -> bool {
        !self.dead && !self.cmode && !self.g.old.making && self.g.mine(q)
    }
    /// Fn `fun` of the library is called, one that a lint is about; its arguments are queued from `base` on.
    #[cold]
    #[inline(never)]
    pub(super) fn looked(&mut self, fun: &Func, base: usize, gv: u32) {
        let (g, end) = (self.g, self.p - 1);
        if g.tok(end).kind() != k::RP || !self.listens(end) {
            return;
        }
        let from = open(g, end);
        let ty = if fun.np == 0 { NONE } else { self.ltl[gv as usize] };
        // The number of pointers that may not be null.
        let ptrs = match g.name(fun.name) {
            "drop" | "drop_in_place" => {
                self.sures.push((from - 1, UNDROPPED, ty, 0, 0));
                0
            }
            "discriminant" => {
                self.sures.push((from - 1, NO_ENUM, ty, 0, 0));
                0
            }
            "variant_count" => {
                self.sures.push((end, COUNTED, ty, 0, 0));
                0
            }
            "null" | "null_mut" => {
                self.nulls.push(end);
                0
            }
            "read" | "read_unaligned" | "replace" | "write" | "write_bytes" | "write_unaligned" | "from_raw_parts"
            | "from_raw_parts_mut" => 1,
            "copy" | "copy_nonoverlapping" | "swap" | "swap_nonoverlapping" => 2,
            "as_chunks"
            | "as_chunks_mut"
            | "as_rchunks"
            | "as_rchunks_mut"
            | "as_chunks_unchecked"
            | "as_chunks_unchecked_mut"
            | "array_chunks"
            | "map_windows" => {
                for i in 0..fun.np as u32 {
                    let t = self.ltl[(gv + i) as usize];
                    self.sures.push((end, ZERO, t, 0, 0));
                }
                0
            }
            _ => {
                if fun.has_self && !self.of_array(fun, base) {
                    self.autoref(from);
                }
                0
            }
        };
        let mut a = from + 1;
        for _ in 0..ptrs {
            let mut z = a;
            while z < end && g.tok(z) != k::COMMA {
                z = if matches!(g.tok(z).kind(), k::LP | k::LB | k::LC | k::NTO) {
                    close(g, z)
                } else {
                    z
                } + 1;
            }
            if self.is_null(a, z) {
                self.sures
                    .push((from - 1, TO_NULL, ty, g.name(fun.name).starts_with("from_raw") as i64, 0));
                break;
            }
            a = z + 1;
        }
    }
    /// Is the argument `a..z` a null pointer: `null()`, or `0`, with casts?
    fn is_null(&self, a: u32, z: u32) -> bool {
        let g = self.g;
        let mut q = a;
        if g.tok(q) == tok(k::INT, 0) {
            q += 1;
        } else {
            while q < z && matches!(g.tok(q).kind(), k::IDENT | k::PATH | k::KW) {
                q += 1;
            }
            if q == a || g.tok(q).kind() != k::LP || !self.nulls.contains(&(q + 1)) {
                return false;
            }
            q += 2;
        }
        q == z
            || g.tok(q) == kw(s::AS) && (q..z).all(|q| matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH | k::STAR))
    }
    /// Is the slice that method `fun` is called for an array? Then its length is a constant, and rustc sees more than a
    /// reference being made.
    fn of_array(&self, fun: &Func, base: usize) -> bool {
        let p = self.g.tylist[fun.params as usize];
        mods(p) != 0
            && matches!(self.g.tys[(p & BASE) as usize], Tk::Slice(_))
            && self
                .args
                .get(base + 1)
                .is_none_or(|n| self.b.cval(n.0).is_some() || rk(n.0) == TMP && self.b.insts[ri(n.0)].op == op::ACONST)
    }
    /// The method whose arguments begin at `from` takes a reference to its receiver, where the program should say so:
    /// `(*p).len()`.
    fn autoref(&self, from: u32) {
        let g = self.g;
        if g.tok(from - 1).kind() != k::IDENT || g.tok(from - 2) != k::DOT {
            return;
        }
        let mut q = from - 3;
        while matches!(g.tok(q).kind(), k::IDENT | k::INT) && g.tok(q - 1) == k::DOT {
            q -= 2;
        }
        if g.tok(q).kind() != k::RP {
            return;
        }
        let a = open(g, q);
        if !before_operand(g.tok(a - 1))
            || !self.stars.contains(&(a + 1))
            || !(a + 2..q).all(|q| matches!(g.tok(q).kind(), k::IDENT | k::INT | k::DOT) || g.tok(q) == kw(s::SELF))
        {
            return;
        }
        found(
            g,
            a,
            l::dangerous_implicit_autorefs,
            "implicit autoref creates a reference to the dereference of a raw pointer",
        );
    }
    /// A raw pointer of type `ty` is dereferenced by the `*` at `q`, with an operand up to the cursor.
    #[cold]
    #[inline(never)]
    pub(super) fn starred(&mut self, q: u32, ty: Ty) {
        let g = self.g;
        if !self.listens(q) {
            return;
        }
        self.stars.push(q);
        if self.refcasts.is_empty() || self.der(ty).0 != CPTR + 1 {
            return;
        }
        let lent = g.tok(q - 1) == kw(s::MUT) && matches!(g.tok(q - 2), k::AND | k::ANDAND);
        if !lent && !(matches!(self.t().kind(), k::EQ..=k::OREQ) && before_operand(g.tok(q - 1))) {
            return;
        }
        let Some(c) = first_cast(g, q + 1, self.p) else { return };
        if let Some(x) = self.refcasts.iter().rev().find(|x| x.0 == c) {
            self.sures.push((q, TO_MUT, x.1, lent as i64, 0));
        }
    }
    /// A reference to `ty` becomes a raw pointer; the cursor is behind the cast.
    #[cold]
    #[inline(never)]
    pub(super) fn ref_cast(&mut self, ty: Ty) {
        if self.listens(self.p - 1) && self.refcasts.last() != Some(&(self.p, ty)) {
            self.refcasts.push((self.p, ty));
        }
    }
    /// `let _ = x`, with `x` of type `ty`.
    #[cold]
    #[inline(never)]
    pub(super) fn dropped_at_once(&mut self, q: u32, ty: Ty) {
        if self.listens(q) {
            self.sures.push((q, LOCK, ty, 0, 0));
        }
    }
    /// The `static mut` whose path ends before the cursor is used: is a reference made to it, or to a field?
    #[cold]
    #[inline(never)]
    pub(super) fn of_static_mut(&mut self) {
        let (g, q) = (self.g, self.p - 1);
        if g.edition_of(q) < "2024" || g.old.making || !g.mine(q) {
            return;
        }
        let (mut a, mut z) = (q, self.p);
        while g.tok(a - 1) == k::PATH && matches!(g.tok(a - 2).kind(), k::IDENT | k::KW) {
            a -= 2;
        }
        while g.tok(z) == k::DOT
            && matches!(g.tok(z + 1).kind(), k::IDENT | k::INT)
            && g.tok(z + 2).kind() != k::LP
            && g.tok(z + 2) != k::PATH
        {
            z += 2;
        }
        if g.tok(z) == k::DOT {
            if g.tok(z + 1).kind() == k::IDENT {
                self.smut = z + 1;
            }
            return;
        }
        while g.tok(a - 1).kind() == k::LP
            && g.tok(z).kind() == k::RP
            && !matches!(g.tok(a - 2).kind(), k::IDENT | k::MACID | k::GT | k::RP | k::RB | k::BANG)
        {
            (a, z) = (a - 1, z + 1);
        }
        if matches!(g.tok(z).kind(), k::LB | k::LP | k::ODD | k::DOT) {
            return;
        }
        let m = g.tok(a - 1) == kw(s::MUT);
        let p = a - 1 - m as u32;
        let lent = matches!(g.tok(p), k::AND | k::ANDAND) && before_operand(g.tok(p - 1));
        let named = !m && g.tok(p) == k::EQ && g.tok(p - 1).kind() == k::IDENT && g.tok(z) == k::SEMI && {
            let r = p - 2 - (g.tok(p - 2) == kw(s::MUT)) as u32;
            g.tok(r) == kw(s::REF) && g.tok(r - 1) == kw(s::LET)
        };
        if lent || named {
            self.static_lent(a, m);
        }
    }
    /// The operands of the comparison `t` at `at`, which began at `st`, were read: one of them may be just a number.
    /// The other may always be more, or less.
    #[cold]
    #[inline(never)]
    pub(super) fn limits(&mut self, t: u32, st: u32, at: u32, ty: Ty) {
        let g = self.g;
        let int = |q: u32| g.tok(q).kind() == k::INT;
        let (v, t) = if self.p == at + 2 && int(at + 1) {
            (g.tok(at + 1), t)
        } else if st + 1 == at && int(st) {
            (
                g.tok(st),
                match t {
                    k::LT => k::GT,
                    k::LE => k::GE,
                    k::GT => k::LT,
                    k::GE => k::LE,
                    t => t,
                },
            )
        } else {
            return;
        };
        self.sures.push((at, USELESS, ty, v.payload() as i64, t as i64));
    }
    #[cold]
    pub(super) fn static_lent(&self, q: u32, m: bool) {
        found(
            self.g,
            q,
            l::static_mut_refs,
            format!("creating a {} reference to mutable static", if m { "mutable" } else { "shared" }),
        );
    }
    /// The types are known now: what `sures` has of the above.
    #[cold]
    pub(crate) fn settle_denied(&mut self, q: u32, o: u8, ty: Ty, x: i64, y: i64) {
        if o < USELESS {
            return self.settle_advice(q, o, ty, x);
        }
        let g = self.g;
        let ty = self.norm(ty, true);
        let says = |lint, m: &str| found(g, q, lint, m);
        match o {
            UNDROPPED => {
                if self.adt_of(ty) == Some(g.lang[La::MANUALLY as usize]) && self.builtin(COPY, ty) == 0 {
                    says(l::undropped_manually_drops, "the inner value of a `ManuallyDrop` is not dropped by this call")
                }
            }
            NO_ENUM | COUNTED => {
                if self.conc(ty)
                    && !g.hasj(ty)
                    && !g.has_opaque(ty, 0)
                    && self.adt_of(ty).is_none_or(|a| !g.adts[a as usize].is_enum())
                {
                    says(
                        l::enum_intrinsics_non_enums,
                        if o == NO_ENUM {
                            "the return value of `mem::discriminant` is unspecified when called with a non-enum type"
                        } else {
                            "the return value of `mem::variant_count` is unspecified when called with a non-enum type"
                        },
                    )
                }
            }
            ZERO => {
                if self.conc(ty) && matches!(g.tys[(ty & BASE) as usize], Tk::Val(t::USIZE, 0, 0)) {
                    says(l::unconditional_panic, "this operation will panic at runtime")
                }
            }
            TO_NULL => {
                if x != 0 || self.conc(ty) && !g.hasj(ty) && !g.no_size(ty) && g.layout(ty).size != 0 {
                    says(
                        l::invalid_null_arguments,
                        "calling this function with a null pointer is undefined behavior, \
                        even if the result of the function is unused",
                    )
                }
            }
            // What is partly in cells is not told: rustc does.
            TO_MUT => {
                if mods(ty) != 0 || self.is_param(ty) || self.conc(ty) && !g.hasj(ty) && !g.cells(ty) {
                    says(
                        l::invalid_reference_casting,
                        if x != 0 {
                            "casting `&T` to `&mut T` is undefined behavior, even if the reference is unused, \
                                consider instead using an `UnsafeCell`"
                        } else {
                            "assigning to `&T` is undefined behavior, consider using an `UnsafeCell`"
                        },
                    )
                }
            }
            USELESS => {
                let (min, max) = match ty {
                    t::U8 => (0, u8::MAX as i64),
                    t::U16 => (0, u16::MAX as i64),
                    t::U32 | t::U64 | t::USIZE | t::U128 => (0, i64::MAX),
                    t::I8 => (i8::MIN as i64, i8::MAX as i64),
                    t::I16 => (i16::MIN as i64, i16::MAX as i64),
                    _ => return,
                };
                let told = match y as u32 {
                    k::LT => x > min && x <= max,
                    k::LE => x >= min && x < max,
                    k::GT => x >= min && x < max,
                    k::GE => x > min && x <= max,
                    _ => x >= min && x <= max,
                };
                if !told {
                    says(l::unused_comparisons, "comparison is useless due to type limits");
                }
            }
            _ => {
                if ty & LOCAL != 0 {
                    fail(q, "type annotations needed");
                }
                if g.lint.wants(l::let_underscore_drop) && self.nd(ty) {
                    says(l::let_underscore_drop, "non-binding let on a type that has a destructor");
                }
                let Some(mut a) = self.adt_of(ty) else { return };
                let whole = a != g.lang[La::RESULT as usize];
                if !whole {
                    let Lt::App(_, s, _) = self.lk_any(ty) else { return };
                    let Some(x) = self.adt_of(self.telem(ty, s, 0)) else {
                        return;
                    };
                    a = x;
                }
                let a = &g.adts[a as usize];
                let of_std = || {
                    g.crate_at(a.tok).name == "std" && {
                        let m = &g.modules[a.module as usize];
                        g.name(g.modules[m.parent as usize].name) == "poison"
                    }
                };
                if matches!(g.name(a.name), "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard") && of_std() {
                    says(l::let_underscore_lock, "non-binding let on a synchronization lock");
                }
                if g.name(a.name) == "DropGuard"
                    && whole
                    && g.in_core(a.module)
                    && g.name(g.modules[g.modules[a.module as usize].parent as usize].name) == "mem"
                {
                    says(l::let_underscore_drop_guard, "non-binding let on a `DropGuard`");
                }
            }
        }
    }
}
