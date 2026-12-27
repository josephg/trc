//! Names of types in messages, also of those that are not known whole, and what rustc says beside an error of two types
//! that are not the same. Only for errors.
use super::*;
use crate::marks::Extent;

const ARRAY_SIZES: &str = "expected an array with a size of";

/// "s" if there is not exactly one.
fn plural(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn expected_found(want: &str, is: &str) -> String {
    let different = if want == is { "a different " } else { "" };
    format!("expected {want}, found {different}{is}")
}

/// Kind and name of a type that was wanted, and of what is there instead.
fn both_types(want: (&str, &str), is: (&str, &str)) -> String {
    let (first, second) = (format!("expected {}", want.0), format!("found {}", is.0));
    let width = first.len().max(second.len());
    format!("{first:>width$} `{}`\n{second:>width$} `{}`", want.1, is.1)
}

/// A type as far as two of them are compared.
enum Shape {
    Ref(u32, Ty),
    Adt(AdtId, Vec<Ty>),
    Tuple(Vec<Ty>),
    /// An array or slice.
    List(Ty),
    Prim,
    Other,
}

impl G {
    /// The type of fn `f` with the arguments that have these names: `fn(u8) -> T {path::<T>}`.
    #[cold]
    pub fn name_of_fn(&self, f: FnId, args: &[String]) -> String {
        let f = &self.fns[f];
        let named = |ty: Ty| {
            let given = |i: usize| args.get(i).cloned().unwrap_or("_".into());
            crate::wording::replace_params(&self.tyname(ty), given)
        };
        let params = self.list(f.params);
        let params: Vec<String> = params.iter().map(|ty| named(*ty)).collect();
        let unsafety = if f.unsaf { "unsafe " } else { "" };
        let abi = if f.cabi {
            format!("extern \"{}\" ", crate::calls::ABIS[f.abi as usize])
        } else {
            String::new()
        };
        let result = (f.ret != t::UNIT).then(|| named(f.ret));
        let path = self.path_of_fn(f, args, &named);
        let (lifetimes, signature) = self.signature(params, "", result, f.has_self);
        format!("{lifetimes}{unsafety}{abi}{signature} {{{path}}}")
    }
    /// What the type of the fn `f` itself is.
    fn kind_of_item(&self, f: FnId) -> &'static str {
        let f = &self.fns[f];
        match f.constructs().map(dk) {
            None => "fn item",
            Some(d::VARIANT) => "enum constructor",
            _ => "struct constructor",
        }
    }
    /// The opaque types, closures and `async` blocks in type `ty`, each with the token that it begins at.
    fn unnamed_types(&self, ty: Ty, found: &mut Vec<(u32, &'static str, Extent)>) {
        if ty == Ty::NONE {
            return;
        }
        if is_ptr(ty) {
            return self.unnamed_types(self.deref(ty).1, found);
        }
        if ty.is_local() {
            return;
        }
        let mut add = |tok: u32, kind, extent| {
            if self.own(tok) && !found.iter().any(|x| x.0 == tok) {
                found.push((tok, kind, extent));
            }
        };
        match self.tys[ty] {
            Tk::Proj(item, _) if self.opaque(item) => {
                let tok = self.atys[item].tok;
                // An `async fn` has none in its text.
                if self.tok(tok) == kw(s::IMPL) {
                    add(tok, "opaque type", Extent::Type);
                }
            }
            Tk::Closure(c, _) => {
                let of = &self.clos[c];
                match of.kind.peek() {
                    CloKind::Unread => add(of.tok, "closure", Extent::Closure),
                    CloKind::Async if !of.asy => add(of.tok, "`async` block", Extent::Scrutinee),
                    _ => {}
                }
            }
            Tk::App(_, first) | Tk::Tuple(first) => {
                for of in self.list(first) {
                    self.unnamed_types(*of, found);
                }
            }
            Tk::Array(of, _) | Tk::Slice(of) => self.unnamed_types(of, found),
            _ => {}
        }
    }
    /// Is it the type of what an `async fn` gives?
    fn is_future(&self, ty: Ty) -> bool {
        !is_ptr(ty) && !ty.is_local() && ty != Ty::NONE && {
            let Some(Tk::Proj(item, _)) = self.itself(ty) else {
                return false;
            };
            self.opaque(item) && self.kind_of_type(ty) == "future"
        }
    }
    /// The shape of a type that is no pointer.
    fn outline(&self, ty: Ty) -> Shape {
        if ty == Ty::NONE {
            return Shape::Other;
        }
        let types = |first: List| self.list(first).to_vec();
        match self.tys[ty] {
            Tk::Prim if ty == t::UNIT => Shape::Tuple(vec![]),
            Tk::Prim => Shape::Prim,
            Tk::Tuple(first) => Shape::Tuple(types(first)),
            Tk::Struct(adt) | Tk::Enum(adt) => Shape::Adt(adt, vec![]),
            Tk::App(adt, first) => Shape::Adt(adt, types(first)),
            Tk::Array(of, _) | Tk::Slice(of) => Shape::List(of),
            _ => Shape::Other,
        }
    }
    fn prefix(&self, ty: Ty) -> &'static str {
        if ty == Ty::NONE {
            return "type";
        }
        match self.tys[ty] {
            Tk::Prim if ty == t::UNIT => "unit type",
            Tk::Tuple(..) => "tuple",
            Tk::Array(..) => "array",
            Tk::Slice(..) => "slice",
            Tk::Struct(adt) | Tk::Enum(adt) | Tk::App(adt, ..) => crate::wording::adt_kind(&self.adts[adt]),
            Tk::Param(_) => "type parameter",
            Tk::Proj(item, _) if self.opaque(item) => "opaque type",
            Tk::Proj(..) => "associated type",
            Tk::FnDef(f, _) => self.kind_of_item(f),
            Tk::FnPtr(..) => "fn pointer",
            Tk::Dyn(..) => "trait object",
            Tk::Closure(c, _) => match self.clos[c].kind.peek() {
                CloKind::Async => "`async` block",
                CloKind::Gen => "`gen` block",
                CloKind::AsyncGen => "`async gen` block",
                CloKind::Coroutine | CloKind::StaticCoroutine => "coroutine",
                _ => "closure",
            },
            _ => "type",
        }
    }
    /// How rustc calls a type where it says what kind of type it is, and not each detail.
    #[cold]
    pub fn kind_of_type(&self, ty: Ty) -> String {
        let quoted = || format!("`{}`", self.tyname(ty));
        if is_ptr(ty) || ty.is_local() {
            return quoted();
        }
        match self.tys[ty] {
            Tk::FnDef(f, _) => self.kind_of_item(f).into(),
            Tk::FnPtr(..) => "fn pointer".into(),
            Tk::Closure(c, _) => match self.clos[c].kind.peek() {
                CloKind::Async => "`async` block",
                CloKind::Gen => "`gen` block",
                CloKind::AsyncGen => "`async gen` block",
                CloKind::Coroutine | CloKind::StaticCoroutine => "coroutine",
                _ => "closure",
            }
            .into(),
            Tk::Param(_) => format!("type parameter {}", quoted()),
            Tk::Proj(item, _) if !self.opaque(item) => "associated type".into(),
            Tk::Proj(item, _) => {
                let item = &self.atys[item];
                let bounds = self.bounds.slice(item.b0 as usize, item.nb as usize);
                let is_future = bounds.iter().any(|b| b.tr == self.lang_tr(La::FUTURE));
                if is_future { "future" } else { "opaque type" }.into()
            }
            Tk::Dyn(..) => {
                let name = self.dyn_name(ty);
                let end = name.find(['<', '+']).unwrap_or(name.len());
                format!("`{}`", name[..end].trim_end())
            }
            _ => format!("`{}`", crate::typenames::for_label(self, || self.tyname(ty))),
        }
    }
    /// What is said beside an error of a value that is an `is` and should be a `want`.
    #[cold]
    pub fn mismatch_label(&self, want: Ty, is: Ty) -> String {
        let inner = self.unlike_within(want, is);
        inner.unwrap_or_else(|| expected_found(&self.kind_of_type(want), &self.kind_of_type(is)))
    }
    /// What differs below the same pointers and in the same types, if that has words of its own.
    fn unlike_within(&self, want: Ty, is: Ty) -> Option<String> {
        if want == Ty::NONE || is == Ty::NONE {
            return None;
        }
        if is_ptr(want) && is_ptr(is) {
            let ((kind, want), (other, is)) = (self.deref(want), self.deref(is));
            let is_ref = |kind: u32| kind <= MUTREF;
            return if kind == other {
                self.unlike_within(want, is)
            } else if is_ref(kind) == is_ref(other) {
                Some("types differ in mutability".into())
            } else {
                None
            };
        }
        if is_ptr(want) || is_ptr(is) || Ty::any_local([want, is]) {
            return None;
        }
        match (self.tys[want], self.tys[is]) {
            (Tk::Array(a, n), Tk::Array(b, m)) if a == b => {
                let size = |n: Len| n.said(|n| self.tyname(n));
                Some(format!("{ARRAY_SIZES} {}, found one with a size of {}", size(n), size(m)))
            }
            (Tk::Dyn(..), Tk::Dyn(..)) => {
                let name = |ty: Ty| format!("trait `{}`", self.dyn_name(ty).trim_start_matches("dyn "));
                Some(expected_found(&name(want), &name(is)))
            }
            (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) => {
                let ((params, _, a), (others, _, b)) = (self.ptr_sig(a), self.ptr_sig(b));
                let abi = |marks: u8| match crate::calls::abi_text(marks) {
                    text if text.is_empty() => "\"Rust\"".into(),
                    text => text["extern ".len()..].trim_end().to_string(),
                };
                let safety = |marks: u8| if marks & 2 != 0 { "unsafe" } else { "safe" };
                if (a ^ b) & 2 != 0 {
                    Some(format!("expected {} fn, found {} fn", safety(a), safety(b)))
                } else if abi(a) != abi(b) {
                    Some(format!("expected {} fn, found {} fn", abi(a), abi(b)))
                } else if params.len() != others.len() {
                    Some("incorrect number of function parameters".into())
                } else {
                    None
                }
            }
            (Tk::App(a, args), Tk::App(b, others)) if (a, args.len()) == (b, others.len()) => {
                let args = self.list(args);
                let others = self.list(others);
                let (want, is) = args.iter().zip(others).find(|(a, b)| a != b)?;
                self.unlike_within(*want, *is)
            }
            (Tk::Val(a, ..), Tk::Val(b, ..)) if a == b => {
                Some(format!("expected `{}`, found `{}`", self.tyname(want), self.tyname(is)))
            }
            (Tk::Tuple(a), Tk::Tuple(b)) if a.len() != b.len() => {
                let (n, m) = (a.len(), b.len());
                Some(format!("expected a tuple with {n} element{}, found one with {m} element{}", plural(n), plural(m)))
            }
            _ => None,
        }
    }
}

impl Fx<'_> {
    /// The name of a type. What is not known of it is `_`.
    #[cold]
    pub fn tn(&self, ty: Ty) -> String {
        let ty = self.norm(ty, false);
        if !ty.is_local() || ty == Ty::NONE {
            return self.g.tyname(ty);
        }
        if is_ptr(ty) {
            let (kind, below) = self.der(ty);
            return format!("{}{}", POINTERS[kind as usize], self.tn(below));
        }
        let names = |l: Elems| self.telems(l).map(|x| self.tn(x)).collect::<Vec<_>>().join(", ");
        if !crate::typenames::has_room() {
            return "_".into();
        }
        match self.lt.at(ty.local_number() as usize) {
            Lt::IntVar => "{integer}".into(),
            Lt::FloatVar => "{float}".into(),
            Lt::Tuple(l) if l.len() == 1 => format!("({},)", names(l)),
            Lt::Tuple(first) => format!("({})", names(first)),
            Lt::Array(of, n) => {
                let n = self.ln(n);
                let size = n.said(|_| "_".into());
                format!("[{}; {size}]", self.tn(of))
            }
            Lt::Slice(of) => format!("[{}]", self.tn(of)),
            Lt::App(adt, first) => {
                let args: Vec<Ty> = self.telems(first).map(|x| self.norm(x, false)).collect();
                let by_default = self.g.by_default(adt, &args) as u32;
                let shown = self.telems(first).take((first.len() - by_default) as usize);
                self.g.name_of_adt(adt, &shown.map(|x| self.tn(x)).collect::<Vec<_>>())
            }
            Lt::FnDef(f, args) => {
                let args = match self.outline(args) {
                    Shape::Tuple(args) => args.iter().map(|x| self.tn(*x)).collect(),
                    _ => vec![],
                };
                self.g.name_of_fn(f, &args)
            }
            Lt::Opq(item, args) => {
                let args = match self.outline(args) {
                    Shape::Tuple(args) => args.iter().map(|x| self.tn(*x)).collect(),
                    _ => vec![],
                };
                let own = self.g.name_of_opaque(item, t::UNIT);
                crate::wording::replace_params(&own, |i| args.get(i).cloned().unwrap_or("_".into()))
            }
            _ => "_".into(),
        }
    }
    /// The `;` that keeps the block that has just ended from giving a `want`.
    fn given_up_for(&self, want: Ty, is: Ty) -> Option<u32> {
        if is != t::UNIT {
            return None;
        }
        let ends_here = |x: &&(u32, Ty)| x.0 + 1 == self.p || x.0 + 2 == self.p;
        let (semicolon, ty) = *self.given_up.iter().rev().find(ends_here)?;
        let ty = self.norm(ty, false);
        let fits = ty == want
            || match self.lk(ty) {
                Lt::IntVar => is_int(want),
                Lt::FloatVar => is_float(want),
                _ => false,
            };
        fits.then_some(semicolon)
    }
    /// The error of a value at `at` that is an `is` and should be a `want`.
    #[cold]
    pub(super) fn unlike(&self, at: u32, want: Ty, is: Ty) -> CompileError {
        let (want, is) = (self.norm(want, false), self.norm(is, false));
        let e = CompileError::new(at, "mismatched types")
            .label(self.mismatch_label(want, is))
            .wanting(self.tn(want));
        let e = match self.given_up_for(want, is) {
            Some(semicolon) => e.beside(semicolon, Extent::Token, "help: remove this semicolon to return this value"),
            None => e,
        };
        let e = self.with_cloned_reference(want, is, e);
        let below_same =
            matches!((self.outline(want), self.outline(is)), (Shape::Ref(a, _), Shape::Ref(b, _)) if a == b);
        if self.is_simple(want) && self.is_simple(is) && !below_same {
            return e;
        }
        let mut e = e;
        // What is a part of the marked expression has no mark of its own.
        let within = crate::attr::start_of(self.g, self.p)..self.p;
        for (role, ty) in [("expected", want), ("found", is)] {
            let mut all = vec![];
            self.g.unnamed_types(ty, &mut all);
            for (tok, kind, extent) in &all {
                let several = all.iter().filter(|x| x.1 == *kind).count() > 1;
                let (one, s) = if several { ("one of the", "s") } else { ("the", "") };
                if !within.contains(tok) {
                    e = e.beside(*tok, *extent, format!("{one} {role} {kind}{s}"));
                }
            }
        }
        if self.g.is_future(is) {
            return e;
        }
        let (wanted, found) = self.names_of_unlike(want, is);
        let e = e.note(both_types((self.prefix(want), &wanted), (self.prefix(is), &found)));
        let help = self.constraining(want, is).or_else(|| self.constraining(is, want));
        match help {
            Some(help) => e.remark(help),
            None => e,
        }
    }
    /// How `of`, if it is an associated type of a type parameter, would be the same as `to`.
    fn constraining(&self, of: Ty, to: Ty) -> Option<Remark> {
        if of.is_local() || mods(of) != 0 {
            return None;
        }
        let Tk::Proj(item, args) = self.g.tys[of.base()] else {
            return None;
        };
        if self.g.opaque(item) {
            return None;
        }
        let me = self.g.trargs(self.g.trait_of(item), &args)[0];
        let (param, name, to) = (self.tn(me), self.tn(of), self.tn(to));
        // It would be a type within itself.
        if !self.is_type_param(me) || to.contains(&name) {
            return None;
        }
        let constrained = crate::other_type::Constrained { item, param: &param, name: &name, to: &to };
        unless_wrong(|| constrained.help(self.g, self.p)).flatten()
    }
    /// The error of a pattern at `at` for a value of type `want`. It is of a type like `(_, _)`, which rustc calls a
    /// `kind`.
    #[cold]
    pub(super) fn unlike_pattern(&self, at: u32, want: Ty, kind: &str, name: &str) -> CompileError {
        let want = self.norm(want, false);
        let wanted = self.tn(want);
        CompileError::new(at, "mismatched types")
            .label(format!("expected {}, found `{name}`", self.kind_of_type(want)))
            .note(both_types((self.prefix(want), &wanted), (kind, name)))
            .wanting(wanted)
    }
    /// Does the label say all of it?
    fn is_simple(&self, ty: Ty) -> bool {
        match self.outline(ty) {
            Shape::Ref(_, below) => self.is_simple(below),
            Shape::Adt(_, args) => args.is_empty(),
            Shape::Tuple(parts) => parts.is_empty(),
            Shape::List(of) => self.is_simple_part(of),
            Shape::Prim => ty != t::NEVER,
            Shape::Other => false,
        }
    }
    /// The same of what is in an array or slice.
    fn is_simple_part(&self, ty: Ty) -> bool {
        !matches!(self.outline(ty), Shape::Adt(..)) && self.is_simple(ty)
    }
    fn outline(&self, ty: Ty) -> Shape {
        let ty = self.norm(ty, false);
        if is_ptr(ty) {
            let (kind, below) = self.der(ty);
            return if kind <= MUTREF {
                Shape::Ref(kind, below)
            } else {
                Shape::Other
            };
        }
        if !ty.is_local() || ty == Ty::NONE {
            return self.g.outline(ty);
        }
        let types = |l: Elems| self.telems(l).collect();
        match self.lt.at(ty.local_number() as usize) {
            Lt::IntVar | Lt::FloatVar => Shape::Prim,
            Lt::Tuple(first) => Shape::Tuple(types(first)),
            Lt::App(adt, first) => Shape::Adt(adt, types(first)),
            Lt::Array(of, _) | Lt::Slice(of) => Shape::List(of),
            _ => Shape::Other,
        }
    }
    /// What rustc puts before the name of a type.
    pub(super) fn prefix(&self, ty: Ty) -> &'static str {
        if is_ptr(ty) {
            return ["reference", "mutable reference", "raw pointer", "raw pointer"][self.der(ty).0 as usize - 1];
        }
        if !ty.is_local() || ty == Ty::NONE {
            return self.g.prefix(ty);
        }
        match self.lt.at(ty.local_number() as usize) {
            Lt::Tuple(l) if l.is_empty() => "unit type",
            Lt::Tuple(..) => "tuple",
            Lt::Array(..) => "array",
            Lt::Slice(..) => "slice",
            Lt::App(adt, ..) => crate::wording::adt_kind(&self.g.adts[adt]),
            Lt::FnDef(f, _) => self.g.kind_of_item(f),
            Lt::FnPtr(..) => "fn pointer",
            Lt::Opq(..) => "opaque type",
            Lt::Dyn(..) => "trait object",
            _ => "type",
        }
    }
    /// The names of both types, with `_` for what is the same in both.
    fn names_of_unlike(&self, want: Ty, is: Ty) -> (String, String) {
        let (want, is) = (self.norm(want, false), self.norm(is, false));
        let both = |open: &str, close: &str, parts: Vec<(String, String)>| {
            let (want, is): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
            let named = |parts: Vec<String>| format!("{open}{}{close}", parts.join(", "));
            (named(want), named(is))
        };
        match (self.outline(want), self.outline(is)) {
            (Shape::Ref(a, want), Shape::Ref(b, is)) => {
                let (want, is) = self.names_of_unlike(want, is);
                (POINTERS[a as usize].to_string() + &want, POINTERS[b as usize].to_string() + &is)
            }
            (Shape::Ref(a, want), _) => {
                let (want, is) = self.names_of_unlike(want, is);
                (POINTERS[a as usize].to_string() + &want, is)
            }
            (_, Shape::Ref(b, is)) => {
                let (want, is) = self.names_of_unlike(want, is);
                (want, POINTERS[b as usize].to_string() + &is)
            }
            (Shape::Tuple(a), Shape::Tuple(b)) if a.len() == b.len() && !a.is_empty() => {
                let close = if a.len() == 1 { ",)" } else { ")" };
                both("(", close, a.iter().zip(&b).map(|(a, b)| self.names_of_unlike(*a, *b)).collect())
            }
            (Shape::Adt(a, args), Shape::Adt(b, others)) if a == b => {
                if args.is_empty() {
                    let name = self.g.name_of_adt(a, &[]);
                    return (name.clone(), name);
                }
                let shown = args.len() - self.same_defaults(a, &args, &others);
                let part = |(a, b): (&Ty, &Ty)| {
                    if self.norm(*a, false) == self.norm(*b, false) {
                        ("_".into(), "_".into())
                    } else {
                        self.names_of_unlike(*a, *b)
                    }
                };
                let (want, is): (Vec<_>, Vec<_>) = args.iter().zip(&others).take(shown).map(part).unzip();
                (self.g.name_of_adt(a, &want), self.g.name_of_adt(a, &is))
            }
            (Shape::Adt(..), Shape::Adt(..)) => {
                let around = self.around_same(want, is).or_else(|| {
                    let (is, want) = self.around_same(is, want)?;
                    Some((want, is))
                });
                around.unwrap_or_else(|| (self.tn(want), self.tn(is)))
            }
            _ if want == is => ("_".into(), "_".into()),
            _ => (self.tn(want), self.tn(is)),
        }
    }
    /// How many of the last arguments of `adt` are the same in both and what its parameters have by default.
    fn same_defaults(&self, adt: AdtId, args: &[Ty], others: &[Ty]) -> usize {
        let args: Vec<Ty> = args.iter().map(|x| self.norm(*x, false)).collect();
        let others: Vec<Ty> = others.iter().map(|x| self.norm(*x, false)).collect();
        let defaults = self.g.by_default(adt, &args).min(self.g.by_default(adt, &others));
        let same = args.iter().rev().zip(others.iter().rev()).take_while(|(a, b)| a == b);
        same.count().min(defaults)
    }
    /// The names if `inner`, or one of the same struct, is an argument of `outer`: the others are not told.
    fn around_same(&self, outer: Ty, inner: Ty) -> Option<(String, String)> {
        let (Shape::Adt(adt, args), Shape::Adt(wanted, _)) = (self.outline(outer), self.outline(inner)) else {
            return None;
        };
        let args: Vec<Ty> = args.iter().map(|x| self.norm(*x, false)).collect();
        let args = &args[..args.len() - self.g.by_default(adt, &args)];
        let is_it = |x: &Ty| *x == inner || matches!(self.outline(*x), Shape::Adt(a, _) if a == wanted);
        let at = args.iter().position(is_it)?;
        let named: Vec<String> = (0..args.len())
            .map(|i| if i == at { self.tn(inner) } else { "_".into() })
            .collect();
        Some((self.g.name_of_adt(adt, &named), self.tn(inner)))
    }
    /// `G::mismatch_label` for types that may not be known whole.
    #[cold]
    pub(super) fn mismatch_label(&self, want: Ty, is: Ty) -> String {
        let (want, is) = (self.norm(want, false), self.norm(is, false));
        let inner = self.g.unlike_within(want, is);
        inner.unwrap_or_else(|| expected_found(&self.kind_of_type(want), &self.kind_of_type(is)))
    }
    fn kind_of_type(&self, ty: Ty) -> String {
        if !ty.is_local() || ty == Ty::NONE {
            return self.g.kind_of_type(ty);
        }
        if !is_ptr(ty) {
            match self.lt.at(ty.local_number() as usize) {
                Lt::IntVar => return "integer".into(),
                Lt::FloatVar => return "floating-point number".into(),
                Lt::FnDef(f, _) => return self.g.kind_of_item(f).into(),
                Lt::FnPtr(..) => return "fn pointer".into(),
                Lt::Opq(..) => return "opaque type".into(),
                _ => {}
            }
        }
        format!("`{}`", crate::typenames::for_label(self.g, || self.tn(ty)))
    }
}
