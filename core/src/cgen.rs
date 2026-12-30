//! Const generics: `const N: T` in parameter lists, constants as generic arguments, lengths of arrays that depend on
//! them. A constant argument is the type `Tk::Val`, so that it is inferred, substituted and compared as types are; a
//! parameter is `Tk::Param` as others are. Only an array type looks into them: see `Len`.
use super::*;
use crate::ceval::{Around, TypeParam, Unnamed};

/// In place of the type of a const parameter: not known here.
const ANYT: Ty = t::NEVER;
/// In place of the type of a const parameter, in `Fx::psc` and `cpars`: this one stands for a type.
pub(super) const NO_CONST: Ty = t::UNIT;
/// The same where it is only known whether it is one.
pub(super) fn said_const(is_const: bool) -> Ty {
    if is_const {
        ANYT
    } else {
        NO_CONST
    }
}

/// The generic parameters of an item: the `<` before them, with `GC`, and the module in which they are read.
struct ParamList {
    gt: u32,
    module: ModId,
}

/// `error` is about generic argument `index`: with a note about the parameter in the list at `gt` that it is for.
#[cold]
fn asked_by_param(g: &G, gt: u32, index: usize, mut error: CompileError) -> CompileError {
    if let Some(more) = &mut error.more {
        // Nothing beside it says why it should be of that type: the `<` before it compares nothing.
        more.wanted = None;
    }
    let list = gt & !GC;
    if list == 0 || !g.own(list) {
        return error;
    }
    let params = crate::spans::list(g, list + 1, g.skip_angles(list) - 1);
    let mut params = params.iter().filter(|q| g.tok(**q).kind() != k::LIFE);
    let Some(param) = params.nth(index) else {
        return error;
    };
    let place = Labelled { tok: *param, extent: crate::marks::Extent::Parameter, label: String::new() };
    let text = "expected because of the type of the const parameter".into();
    error.remark(Remark { level: "note", text, places: vec![place], ..Remark::default() })
}

impl Fx<'_> {
    #[inline]
    pub(super) fn ln_open(n: Len) -> bool {
        n.ty().is_some_and(|t| t.is_local())
    }
    /// What const parameter `sym` stands for, and its type.
    #[inline]
    pub(super) fn cpar(&self, sym: u32) -> Option<(Ty, Ty)> {
        if self.psc.is_empty() {
            None
        } else {
            self.psc
                .iter()
                .rev()
                .find(|x| x.0 == sym)
                .filter(|x| x.2 != NO_CONST)
                .map(|x| (x.1, x.2))
        }
    }
    /// `seen`: the structs and enums around, one may refer to itself.
    fn in_tree(&self, ty: Ty, refs: bool, seen: &mut Vec<Ty>) -> bool {
        let g = self.g;
        if mods(ty) != 0 {
            let (k, to) = g.deref(ty);
            return k == REF
                && refs
                && (to == t::STR
                    || self.in_tree(
                        match g.kind(to) {
                            Tk::Slice(e) if mods(to) == 0 => e,
                            _ => to,
                        },
                        refs,
                        seen,
                    ));
        }
        if ty == t::UNIT || (t::BOOL..t::STR).contains(&ty) {
            return true;
        }
        match g.tys[ty] {
            Tk::Array(e, _) => self.in_tree(e, refs, seen),
            Tk::Tuple(..) => g.all_fields(ty).iter().all(|f| self.in_tree(f.2, refs, seen)),
            _ if seen.contains(&ty) => true,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => {
                !g.is_union(ty)
                    && g.adts[a].drop.is_none()
                    && g.adts[a].der & 1 << DERIVES.iter().position(|d| d.1 == La::EQ).unwrap() != 0
                    && {
                        seen.push(ty);
                        g.all_fields(ty)
                    }
                    .iter()
                    .all(|f| self.in_tree(f.2, refs, seen))
            }
            _ => false,
        }
    }
    /// A constant without a name is read, in the scope of what is around it.
    pub fn enter_around(&mut self, around: &Around) {
        (self.self_ty, self.own, self.owna) = (around.self_ty, around.own, around.owna);
        self.name_types(around.params);
        self.env.extend(around.bounds);
        self.used |= !around.bounds.is_empty();
    }
    fn name_types(&mut self, params: &[TypeParam]) {
        self.psc.extend(params.iter().map(|x| (x.name, x.ty, NO_CONST)));
    }
    /// The constant from `p` on names a lifetime from outside, or a `Self` with one?
    #[cold]
    fn no_generics(&self, p: u32) {
        let g = self.g;
        if self.of_lib()
            || !g.own(p)
            || ["generic_const_exprs", "min_generic_const_args", "generic_const_args"]
                .iter()
                .any(|n| g.feature(n))
        {
            return;
        }
        if (p..self.p).any(|q| {
            matches!(g.tok(q), t
            if [s::FOR, s::FN, s::IMPL, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE].iter().any(|x| t == kw(*x)))
        }) {
            return;
        }
        for q in p..self.p {
            let t = g.tok(q);
            if t.kind() == k::LIFE
                && t.payload() != s::STATIC
                && t.payload() != s::UNDERSCORE
                && g.tok(q + 1) != k::COLON
                && !matches!(g.tok(q - 1), t if t == kw(s::BREAK) || t == kw(s::CONTINUE))
            {
                fail(q, "generic parameters may not be used in const operations");
            }
            if t == kw(s::SELFTY) {
                let mut l = vec![];
                if self.self_ty != Ty::NONE {
                    g.params_in(self.self_ty, &mut l);
                }
                let open = || {
                    let default_of = (1..p)
                        .rev()
                        .take_while(|q| g.tok(*q).kind() != k::SEMI)
                        .find(|q| g.tok(*q) == kw(s::CONST));
                    let of_generic = |q: u32| matches!(g.tok(q - 1), k::LT | k::COMMA);
                    if g.tok(p - 1) == k::EQ && default_of.is_some_and(of_generic) {
                        fail(q, "generic parameters cannot use `Self` in their defaults")
                    }
                    if !l.is_empty() {
                        fail(q, "generic `Self` types are currently not permitted in anonymous constants")
                    }
                };
                let e = crate::attrform::around(g, p);
                let mut a = e;
                while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF | k::RB) {
                    a -= 1;
                }
                // The type alone: a trait before it may have lifetimes that it does not.
                while a < e && g.tok(a) != kw(s::IMPL) {
                    a += 1;
                }
                if a >= e {
                    // The `Self` of a trait is a parameter of it.
                    let mut a = e;
                    while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
                        a -= 1;
                    }
                    if (a..e).any(|i| g.tok(i) == kw(s::TRAIT)) {
                        fail(q, "generic parameters may not be used in const operations");
                    }
                    open();
                    // Of a type, whose own parameters count.
                    let mut a = e;
                    while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF | k::RB) {
                        a -= 1;
                    }
                    if let Some(i) = (a..e).find(|i| g.tok(*i) == k::LT) {
                        if (a..i).any(|i| g.tok(i) == kw(s::STRUCT) || g.tok(i) == kw(s::ENUM)) {
                            fail(q, "generic `Self` types are currently not permitted in anonymous constants");
                        }
                    }
                    continue;
                }
                open();
                a = if g.tok(a + 1) == k::LT {
                    g.skip_angles(a + 1)
                } else {
                    a + 1
                };
                let to = (a..e).find(|i| g.tok(*i) == kw(s::WHERE)).unwrap_or(e);
                if let Some(i) = (a..to).find(|i| g.tok(*i) == kw(s::FOR) && g.tok(*i + 1) != k::LT) {
                    a = i + 1;
                }
                if (a..to).any(|i| g.tok(i).kind() == k::LIFE && g.tok(i).payload() != s::STATIC) {
                    fail(q, "generic `Self` types are currently not permitted in anonymous constants");
                }
            }
        }
    }
    /// Is there only a `_` in the parentheses at the cursor?
    #[cold]
    fn shut_hole(&self) -> bool {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        self.g.tok(q) == kw(s::UNDERSCORE) && self.g.tok(q + 1).kind() == k::RP
    }
    /// Argument `index` for the parameters in the list at `gt` is a constant of type `is`, and not one of type `due`.
    /// `tk`: where the path begins that has the arguments.
    #[cold]
    fn wrong_constant(&self, gt: u32, index: usize, tk: u32, due: Ty, is: Ty) -> ! {
        let g = self.g;
        let found = if is == t::NEVER {
            "integer".into()
        } else {
            format!("`{}`", g.tyname(is))
        };
        let given = crate::spans::generic_argument(g, tk, index);
        let label = format!("expected `{}`, found {found}", g.tyname(due));
        let error = CompileError::new(given.unwrap_or(tk), "mismatched types").label(label);
        asked_by_param(g, gt, index, error).raise()
    }
}
