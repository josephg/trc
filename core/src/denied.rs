//! Lints that rustc denies without being asked, about bodies: found where the construct is read, so that a program
//! without it does not pay. What is not certain is no
//! finding: a false alarm is worse than none. The levels come from lint.rs.
use super::*;
use crate::lint::{l, Doubt};

/// Notes a finding.
#[cold]
pub fn found(g: &G, q: u32, lint: u8, m: impl Into<String>) {
    g.lint.note(g, q, lint, m.into());
}

/// Can an operand begin behind `t`, so that a `&` there is no operator with two?
fn before_operand(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC | k::COMMA | k::EQ | k::SEMI | k::FATARROW | k::COLON)
        || t == kw(s::RETURN)
}

impl Fx<'_> {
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
    pub(crate) fn settle_denied(&mut self, q: u32, o: Doubt, ty: Ty, x: i64, y: i64) {
        if o.is_advice() {
            return self.settle_advice(q, o, ty, x);
        }
        let g = self.g;
        let ty = self.norm(ty, true);
        let says = |lint, m: &str| found(g, q, lint, m);
        match o {
            Doubt::Undropped => {
                if self.adt_of(ty).is_some_and(|a| g.is_lang(a, La::MANUALLY)) && self.builtin(COPY, ty) == Answer::No {
                    says(l::undropped_manually_drops, "the inner value of a `ManuallyDrop` is not dropped by this call")
                }
            }
            Doubt::NoEnum | Doubt::Counted => {
                if self.conc(ty)
                    && !g.hasj(ty)
                    && !g.has_opaque(ty, 0)
                    && self.adt_of(ty).is_none_or(|a| !g.adts[a].is_enum())
                {
                    says(
                        l::enum_intrinsics_non_enums,
                        if o == Doubt::NoEnum {
                            "the return value of `mem::discriminant` is unspecified when called with a non-enum type"
                        } else {
                            "the return value of `mem::variant_count` is unspecified when called with a non-enum type"
                        },
                    )
                }
            }
            Doubt::Zero => {
                if self.conc(ty) && matches!(g.kind(ty), Tk::Val(t::USIZE, 0, 0)) {
                    says(l::unconditional_panic, "this operation will panic at runtime")
                }
            }
            Doubt::ToNull => {
                if x != 0 || self.conc(ty) && !g.hasj(ty) && !g.no_size(ty) && g.layout(ty).size != 0 {
                    says(
                        l::invalid_null_arguments,
                        "calling this function with a null pointer is undefined behavior, \
                        even if the result of the function is unused",
                    )
                }
            }
            // What is partly in cells is not told: rustc does.
            Doubt::ToMut => {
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
            Doubt::Useless => {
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
            Doubt::Lock => {
                if ty.is_local() {
                    fail(q, "type annotations needed");
                }
                if g.lint.wants(l::let_underscore_drop) && self.nd(ty) {
                    says(l::let_underscore_drop, "non-binding let on a type that has a destructor");
                }
                let Some(mut a) = self.adt_of(ty) else { return };
                let whole = !g.is_lang(a, La::RESULT);
                if !whole {
                    let Lt::App(_, s) = self.lk_any(ty) else { return };
                    let Some(x) = self.adt_of(self.telem(s, 0)) else {
                        return;
                    };
                    a = x;
                }
                let a = &g.adts[a];
                let of_std = || {
                    g.crate_at(a.tok).name == "std" && {
                        let m = &g.modules[a.module];
                        g.name(g.modules[m.parent].name) == "poison"
                    }
                };
                if matches!(g.name(a.name), "MutexGuard" | "RwLockReadGuard" | "RwLockWriteGuard") && of_std() {
                    says(l::let_underscore_lock, "non-binding let on a synchronization lock");
                }
                if g.name(a.name) == "DropGuard"
                    && whole
                    && g.in_core(a.module)
                    && g.name(g.modules[g.modules[a.module].parent].name) == "mem"
                {
                    says(l::let_underscore_drop_guard, "non-binding let on a `DropGuard`");
                }
            }
            _ => unreachable!("{o:?} is told elsewhere"),
        }
    }
}
