//! What constants ask about the type that a `TypeId` names: `try_as_dyn`, `TypeId::info`. Such an id is the address of
//! the name of the type, see lib/intrins.rs.
use crate::{builtin::La, glob::*, lex::*};

/// What `TypeId::info` and the like ask for that is a number, by the numbers in lib/intrins.rs. `i` and `j` are what
/// comes with them.
pub enum Fact {
    /// `None` if it has none.
    Size,
    /// By the order in `TypeKind`.
    Kind,
    /// How many traits a `dyn` type names, and whether the `i`th is an auto trait.
    Traits,
    IsAuto,
    IsSigned,
    ArrayLen,
    Variants,
    /// `#[non_exhaustive]`: the type, or its variant `i`.
    IsOpen,
    IsOpenVariant,
    /// Is it a reference or pointer through which its target may be changed?
    PointsMutably,
    /// Of the variant `i`.
    Fields,
    /// How many generic arguments it has, and what the `i`th is: 0 a lifetime, 1 a type, 2 a constant.
    Generics,
    GenericKind,
    /// Of a fn pointer.
    IsUnsafe,
    /// 0 Rust's, 1 C's, 2 one with a name.
    Abi,
    Inputs,
    IsVariadic,
    /// Of a type that stands for a field: where that is in the type around it.
    FieldOffset,
}
/// What they ask for that is a type.
pub enum Part {
    /// The `i`th trait of a `dyn` type, as such a type of its own.
    Trait,
    Element,
    Target,
    /// The generic argument `i`; of a constant its type.
    Generic,
    Input,
    Output,
    /// The type that stands for the field `j` of the variant `i`, and the type of such a field.
    Field,
    FieldType,
}
/// What they ask for that is a text.
pub enum Name {
    Variant,
    Field,
    Abi,
}
impl Fact {
    const ALL: [Fact; 18] = {
        use Fact::*;
        [
            Size,
            Kind,
            Traits,
            IsAuto,
            IsSigned,
            ArrayLen,
            Variants,
            IsOpen,
            IsOpenVariant,
            PointsMutably,
            Fields,
            Generics,
            GenericKind,
            IsUnsafe,
            Abi,
            Inputs,
            IsVariadic,
            FieldOffset,
        ]
    };
    pub fn at(n: usize) -> Option<&'static Fact> {
        Self::ALL.get(n)
    }
}
impl Part {
    const ALL: [Part; 8] = {
        use Part::*;
        [Trait, Element, Target, Generic, Input, Output, Field, FieldType]
    };
    pub fn at(n: usize) -> Option<&'static Part> {
        Self::ALL.get(n)
    }
}
impl Name {
    const ALL: [Name; 3] = [Name::Variant, Name::Field, Name::Abi];
    pub fn at(n: usize) -> Option<&'static Name> {
        Self::ALL.get(n)
    }
}
/// It has not as many variants, fields or arguments: how many there are, and which was asked for.
pub struct TooFar(usize, usize);
impl std::fmt::Display for TooFar {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "indexing out of bounds: the len is {} but the index is {}", self.0, self.1)
    }
}
fn nth<T: Clone>(list: &[T], i: usize) -> Result<T, TooFar> {
    list.get(i).cloned().ok_or(TooFar(list.len(), i))
}
/// A field of a type: as `G::field_off` has it, its type, and its name if it is not a number.
#[derive(Clone)]
struct OneField {
    at: u32,
    ty: Ty,
    name: Option<u32>,
}

/// `TypeKind::Int`
const INT: i64 = 9;

impl G {
    /// The type with the name object `o`.
    #[cold]
    pub fn type_named(&self, o: u32) -> Option<Ty> {
        let here = self
            .paths
            .lock()
            .unwrap()
            .iter()
            .find(|(k, x)| **x == o && *k >> 40 == 1)
            .map(|(k, _)| Ty::of_bits(*k as u32));
        here.or_else(|| {
            self.keys_of(crate::pre::PATH)
                .find(|k| k[4] == o && k[1] == 1 << 8)
                .map(|k| Ty::of_bits(k[2]))
        })
    }
    #[cold]
    pub fn fact_of(&self, what: &Fact, t: Ty, i: usize) -> Result<Option<i64>, TooFar> {
        let adt = self.adt(t);
        let signature = || match self.itself(t) {
            Some(Tk::FnPtr(of, _)) => Some(self.ptr_sig(of)),
            _ => None,
        };
        // The marks of its signature, see calls.rs.
        let marks = || signature().map_or(0, |of| of.2 as i64);
        Ok(Some(match what {
            Fact::Size => return Ok((!self.no_size(t)).then(|| self.layout(t).size as i64)),
            Fact::Kind => self.kind_number(t),
            Fact::Traits => self.dyn_parts(t).len() as i64,
            Fact::IsAuto => nth(&self.dyn_parts(t), i)?.1.into(),
            Fact::IsSigned => (self.kind_number(t) == INT && crate::types::is_signed(t)).into(),
            Fact::ArrayLen => match self.itself(t) {
                Some(Tk::Array(_, n)) => {
                    n.number().map_or_else(|| self.number_in(self.len_ty(n)), |n| n as usize) as i64
                }
                _ => 0,
            },
            Fact::Variants => adt.filter(|a| a.is_enum()).map_or(1, |a| a.nvariants as i64),
            Fact::IsOpen => adt.is_some_and(|a| a.der & crate::attr::OPEN != 0).into(),
            Fact::IsOpenVariant => match adt {
                Some(a) if a.is_enum() => self.variants[self.variant_at(a, i)?].open.into(),
                _ => self.fact_of(&Fact::IsOpen, t, 0)?.unwrap_or(0),
            },
            Fact::PointsMutably => (mods(t) != 0 && matches!(self.deref(t).0, MUTREF | MPTR)).into(),
            Fact::Fields => self.fields_at(t, i)?.len() as i64,
            Fact::Generics => self.arguments(t).len() as i64,
            Fact::GenericKind => match nth(&self.arguments(t), i)? {
                None => 0,
                Some(ty) if matches!(self.kind(ty), Tk::Val(..)) => 2,
                Some(_) => 1,
            },
            Fact::IsUnsafe => marks() >> 1 & 1,
            Fact::Abi if marks() & 1 == 0 => 0,
            Fact::Abi => 1 + (marks() >> 3 != 0) as i64,
            Fact::Inputs => signature().map_or(0, |of| of.0.len() as i64),
            Fact::IsVariadic => marks() >> 2 & 1,
            Fact::FieldOffset => {
                let (of, field) = self.field_named(t)?;
                self.field_off(of, field.at) as i64
            }
        }))
    }
    /// By the order in `TypeKind`.
    fn kind_number(&self, t: Ty) -> i64 {
        if mods(t) != 0 {
            return if self.deref(t).0 >= CPTR { 13 } else { 12 };
        }
        match self.tys[t] {
            Tk::Tuple(..) => 0,
            Tk::Array(..) => 1,
            Tk::Slice(_) => 2,
            Tk::Dyn(..) => 3,
            Tk::FnPtr(_, _) => 14,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => {
                let a = &self.adts[a];
                if a.is_enum() {
                    5
                } else if a.repr & crate::attr::UNION != 0 {
                    6
                } else {
                    4
                }
            }
            Tk::Prim => match t {
                t::UNIT => 0,
                t::BOOL => 7,
                t::CHAR => 8,
                t::STR => 11,
                t::NEVER => 15,
                _ if self.layout(t).kind & FL != 0 => 10,
                _ => INT,
            },
            _ => 15,
        }
    }
    /// `None`: there is no such type.
    #[cold]
    pub fn part_of(&self, what: &Part, t: Ty, i: usize, j: usize) -> Result<Option<Ty>, TooFar> {
        let signature = || match self.itself(t) {
            Some(Tk::FnPtr(of, _)) => Some(self.ptr_sig(of)),
            _ => None,
        };
        Ok(match what {
            Part::Trait => Some(nth(&self.dyn_parts(t), i)?.0),
            Part::Element => match self.itself(t) {
                Some(Tk::Array(of, _) | Tk::Slice(of)) => Some(of),
                _ => None,
            },
            Part::Target => (mods(t) != 0).then(|| self.deref(t).1),
            Part::Generic => nth(&self.arguments(t), i)?.map(|of| match self.kind(of) {
                Tk::Val(ty, ..) => ty,
                _ => of,
            }),
            Part::Input => signature().map(|of| nth(of.0, i)).transpose()?,
            Part::Output => signature().map(|of| of.1),
            Part::Field => {
                nth(&self.fields_at(t, i)?, j)?;
                let number = |n: usize| self.intern(Tk::Val(t::U32, n as u32, 0));
                Some(self.intern_app(self.lang_adt(La::FIELD_TYPE), &[t, number(i), number(j)]))
            }
            Part::FieldType => Some(self.field_named(t)?.1.ty),
        })
    }
    #[cold]
    pub fn name_of(&self, what: &Name, t: Ty, i: usize) -> Result<String, TooFar> {
        Ok(match what {
            Name::Variant => match self.adt(t) {
                Some(a) if a.is_enum() => self.name(self.variants[self.variant_at(a, i)?].name).into(),
                Some(a) => self.name(a.name).into(),
                None => return Err(TooFar(0, i)),
            },
            Name::Field => {
                let Some(Tk::App(_, args)) = self.itself(t) else {
                    return Err(TooFar(0, 0));
                };
                let field = self.field_named(t)?.1;
                field
                    .name
                    .map_or_else(|| self.number_in(self.list(args)[2]).to_string(), |name| self.name(name).into())
            }
            Name::Abi => match self.itself(t) {
                Some(Tk::FnPtr(of, _)) => crate::calls::ABIS[self.ptr_sig(of).2 as usize >> 3].into(),
                _ => String::new(),
            },
        })
    }
    fn variant_at(&self, a: &Adt, i: usize) -> Result<VariantId, TooFar> {
        nth(&a.variants.run(a.nvariants).collect::<Vec<_>>(), i)
    }
    /// The fields of variant `i`, or of the one that a struct, union or tuple is.
    fn fields_at(&self, t: Ty, i: usize) -> Result<Vec<OneField>, TooFar> {
        let adt = self.adt(t);
        let Some(a) = adt else {
            let is_tuple = self.kind_number(t) == 0;
            if is_tuple && i > 0 {
                return Err(TooFar(1, i));
            }
            let parts = if is_tuple { self.parts(t, |_| true) } else { vec![] };
            return Ok(parts.into_iter().map(|(_, at, ty)| OneField { at, ty, name: None }).collect());
        };
        let variant = if a.is_enum() {
            Some(self.variant_at(a, i)?)
        } else if i > 0 {
            return Err(TooFar(1, i));
        } else {
            None
        };
        let form = variant.map_or(a.kind, |variant| self.variants[variant].kind);
        let parts = self.parts(t, |_| true).into_iter().filter(|part| part.0 == variant);
        let with_name = |(_, at, ty): (_, u32, _)| OneField {
            at,
            ty,
            name: (form == Form::Named).then(|| self.fields[FieldId::at(at)].name),
        };
        Ok(parts.map(with_name).collect())
    }
    /// The number that a constant argument is.
    fn number_in(&self, t: Ty) -> usize {
        match self.kind(t) {
            Tk::Val(_, low, high) => low as usize | (high as usize) << 32,
            _ => panic!("the number of a field is known where a constant asks for it"),
        }
    }
    /// The field that a `FieldRepresentingType` stands for, and of which type.
    fn field_named(&self, t: Ty) -> Result<(Ty, OneField), TooFar> {
        let args = match self.itself(t) {
            Some(Tk::App(a, args)) if a == self.lang_adt(La::FIELD_TYPE) => self.list(args),
            _ => return Err(TooFar(0, 0)),
        };
        let (variant, field) = (self.number_in(args[1]), self.number_in(args[2]));
        Ok((args[0], nth(&self.fields_at(args[0], variant)?, field)?))
    }
    /// The generic arguments of a struct, enum or union; `None` for a lifetime.
    fn arguments(&self, t: Ty) -> Vec<Option<Ty>> {
        let Some(a) = self.adt(t) else { return vec![] };
        let own: &[Ty] = match self.itself(t) {
            Some(Tk::App(_, args)) => self.list(args),
            _ => &[],
        };
        // Those of the list are its tokens behind `<` or a comma.
        let list = a.lt & !GC;
        let end = if list == 0 { list } else { self.skip_angles(list) };
        let is_declared = |p: &u32| self.tok(*p).kind() == k::LIFE && matches!(self.tok(p - 1), k::LT | k::COMMA);
        let lifetimes = (list..end).filter(is_declared).count();
        (0..lifetimes).map(|_| None).chain(own.iter().map(|ty| Some(*ty))).collect()
    }
    /// The traits that `dyn` type `t` names, each as a `dyn` type of its own; last those that are auto traits.
    #[cold]
    pub fn dyn_parts(&self, t: Ty) -> Vec<(Ty, bool)> {
        let Some(Tk::Dyn(d, l, m)) = self.itself(t) else {
            return vec![];
        };
        let (tr, items, autos) = self.shape(d);
        let main = tr.map(|_| (self.intern(Tk::Dyn(self.mkshape(tr, items, &[]), l, m)), false));
        main.into_iter()
            .chain(
                autos
                    .iter()
                    .map(|a| (self.intern(Tk::Dyn(self.mkshape(None, &[], &[*a]), t::UNIT, t::UNMARKED)), true)),
            )
            .collect()
    }
    /// The vtable of `t` for `dyn` type `d`, if it has these traits whatever its lifetimes are.
    #[cold]
    pub fn vtable_if(&self, t: Ty, d: Ty) -> Option<u32> {
        if self.no_size(t) || !self.is_dyn(d) {
            return None;
        }
        let (_, items, autos) = {
            let Some(Tk::Dyn(d, _, _)) = self.itself(d) else {
                unreachable!()
            };
            self.shape(d)
        };
        if !items.is_empty() || !autos.is_empty() {
            return None;
        }
        let b = self.dyn_ref(d, t)?;
        self.always(b.tr, b.args, 0).then(|| self.vtable(t, d, 0))
    }
    /// Is `args: tr` true for all lifetimes that the types may have? As rustc in its `TypingMode::Reflection`: only by
    /// impls that do not ask about any. It may say no too often.
    fn always(&self, tr: Asks, args: Ty, depth: u32) -> bool {
        if !tr.is_trait() || depth > 64 {
            return false;
        }
        if tr == self.lang_tr(La::TSIZED) {
            return !self.no_size(args);
        }
        // `fn(&u8)` and `fn(&'static u8)` are one type here.
        if self.is_auto(tr) || self.about_fns(args) || !self.holds(tr, args, depth) {
            return false;
        }
        if (tr == COPY || tr == CLONE) && !self.by_hand(tr.expect_trait(), args) {
            if mods(args) != 0 || args.is_prim() {
                return true;
            }
            let Some(Tk::App(_, a)) = self.itself(args) else {
                return self.adt(args).is_some();
            };
            return self
                .list(a)
                .iter()
                .all(|x| matches!(self.kind(*x), Tk::Val(..)) || self.always(tr, *x, depth + 1));
        }
        let Some(s) = self.select(tr.expect_trait(), args, depth) else {
            return false;
        };
        let im = self.timpls[s.im];
        let l = self.tuple_of(s.iargs);
        self.no_lifes(&im)
            && self
                .bounds
                .slice(im.b0, im.nb as usize)
                .iter()
                .all(|b| self.always(b.tr, self.subst(b.args, l), depth + 1))
    }
    /// Is there a fn pointer in `t`?
    fn about_fns(&self, t: Ty) -> bool {
        match self.kind(t) {
            Tk::FnPtr(_, _) => true,
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::Dyn(_, e, _) => self.about_fns(e),
            Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().any(|i| self.about_fns(*i)),
            _ => false,
        }
    }
    /// Does impl `im` hold for all lifetimes? Each parameter may be there once, `'static` nowhere, and bounds only on
    /// parameters or on what has none.
    fn no_lifes(&self, im: &TImpl) -> bool {
        let mut seen = vec![false; im.np as usize];
        if !self.each_once(im.args, &mut seen) {
            return false;
        }
        for b in self.bounds.slice(im.b0, im.nb as usize) {
            if !b.tr.is_trait() {
                return false;
            }
            let l = self.trargs(b.tr.expect_trait(), &b.args);
            let from = matches!(self.kind(l[0]), Tk::Param(_)) as usize * (mods(l[0]) == 0) as usize;
            if l[from..].iter().any(|t| self.hasv(*t)) {
                return false;
            }
        }
        // One by `derive` has a lifetime for each of the type.
        let mut p = im.tok;
        if self.adt(self.trargs(im.tr, &im.args)[0]).is_some_and(|a| a.tok == p) {
            return true;
        }
        while p > 0 && self.tok(p) != kw(s::IMPL) {
            p -= 1;
        }
        // Each lifetime once in the parameters of the impl, where it is declared, and once behind them.
        let own = if self.tok(p + 1) == k::LT {
            self.generics(p + 1, |_, _| ()).1
        } else {
            p + 1
        };
        let mut names = vec![];
        while !matches!(self.tok(p).kind(), k::LC | k::SEMI | k::EOF) {
            let t = self.tok(p);
            if p == own {
                names.clear();
            }
            if t.kind() == k::LIFE {
                if matches!(self.tok(p - 1), k::COLON | k::PLUS)
                    || t.payload() == s::STATIC
                    || t.payload() != s::UNDERSCORE && names.contains(&t)
                {
                    return false;
                }
                names.push(t);
            }
            if t.kind() == k::IDENT && self.hides_life(p, 0) {
                return false;
            }
            p += 1;
        }
        true
    }
    /// Is every parameter in `t` new, and nothing there a type that may have a lifetime that does not show?
    fn each_once(&self, t: Ty, seen: &mut [bool]) -> bool {
        let mut list = |a: List| self.list(a).iter().all(|i| self.each_once(*i, seen));
        match self.kind(t) {
            Tk::Param(i) => !std::mem::replace(&mut seen[i as usize], true),
            Tk::Dyn(..) | Tk::Proj(..) | Tk::FnPtr(_, _) => false,
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.each_once(e, seen),
            Tk::Tuple(a) | Tk::App(_, a) => list(a),
            _ => true,
        }
    }
    /// Is the name at `p` that of an alias of its crate with a lifetime in it? Where it is from is not looked at.
    fn hides_life(&self, p: u32, deep: u32) -> bool {
        let sym = self.tok(p);
        self.all(&self.aliases).any(|i| {
            let mut q = self.aliases[i].tok;
            if !std::ptr::eq(self.crate_at(q), self.crate_at(p)) {
                return false;
            }
            while self.tok(q) != kw(s::TYPE) {
                q -= 1;
            }
            if self.tok(q + 1) != sym {
                return false;
            }
            let mut q = self.aliases[i].tok;
            while !matches!(self.tok(q).kind(), k::SEMI | k::EOF) {
                let t = self.tok(q);
                if t.kind() == k::LIFE || deep > 8 || t.kind() == k::IDENT && t != sym && self.hides_life(q, deep + 1) {
                    return true;
                }
                q += 1;
            }
            false
        })
    }
}
