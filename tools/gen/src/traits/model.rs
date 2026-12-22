//! Types, items and trait selection.
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Ty {
    Unit,
    Prim(&'static str),
    Param(u8),
    Adt(usize, Vec<Ty>),
    Tup(Vec<Ty>),
    Arr(Box<Ty>, usize),
    /// The flag is for `&'static`, the only references used as type arguments.
    Ref(Box<Ty>, bool),
    Mut(Box<Ty>),
    Ptr(Box<Ty>),
    /// `<self as trait>::assoc`
    Proj(Box<Ty>, usize, usize),
}
pub const U64: Ty = Ty::Prim("u64");
pub const U32: Ty = Ty::Prim("u32");
pub const USIZE: Ty = Ty::Prim("usize");
pub const BOOL: Ty = Ty::Prim("bool");

// Type parameters. `T` and `U` stand for pool types, `S` for implementors of a local trait, `X` is the parameter of a
// trait and `V` that of a method.
pub const T: u8 = 0;
pub const U: u8 = 1;
pub const S: u8 = 2;
pub const X: u8 = 3;
pub const V: u8 = 4;
pub const SELF: u8 = 5;
pub const PARAMS: [&str; 6] = ["T", "U", "S", "X", "V", "Self"];
pub type Subst = [Option<Ty>; 6];
pub const NONE: Subst = [const { None }; 6];

pub fn rf(t: &Ty) -> Ty {
    Ty::Ref(Box::new(t.clone()), false)
}
pub fn mt(t: &Ty) -> Ty {
    Ty::Mut(Box::new(t.clone()))
}
pub fn sub(pairs: &[(u8, Ty)]) -> Subst {
    let mut s = NONE;
    for (p, t) in pairs {
        s[*p as usize] = Some(t.clone());
    }
    s
}

impl Ty {
    pub fn map(&self, f: &mut impl FnMut(&Ty) -> Option<Ty>) -> Ty {
        if let Some(t) = f(self) {
            return t;
        }
        match self {
            Ty::Adt(a, v) => Ty::Adt(*a, v.iter().map(|t| t.map(f)).collect()),
            Ty::Tup(v) => Ty::Tup(v.iter().map(|t| t.map(f)).collect()),
            Ty::Arr(t, n) => Ty::Arr(Box::new(t.map(f)), *n),
            Ty::Ref(t, s) => Ty::Ref(Box::new(t.map(f)), *s),
            Ty::Mut(t) => Ty::Mut(Box::new(t.map(f))),
            Ty::Ptr(t) => Ty::Ptr(Box::new(t.map(f))),
            Ty::Proj(t, r, a) => Ty::Proj(Box::new(t.map(f)), *r, *a),
            t => t.clone(),
        }
    }
    pub fn subst(&self, s: &Subst) -> Ty {
        self.map(&mut |t| match t {
            Ty::Param(p) => s[*p as usize].clone(),
            _ => None,
        })
    }
    pub fn any(&self, f: &mut impl FnMut(&Ty) -> bool) -> bool {
        f(self)
            || match self {
                Ty::Adt(_, v) | Ty::Tup(v) => v.iter().any(|t| t.any(f)),
                Ty::Arr(t, _) | Ty::Ref(t, _) | Ty::Mut(t) | Ty::Ptr(t) | Ty::Proj(t, ..) => t.any(f),
                _ => false,
            }
    }
    pub fn mentions(&self, p: u8) -> bool {
        self.any(&mut |t| *t == Ty::Param(p))
    }
    /// Would an argument of this type fix the parameter?
    pub fn fixes(&self, p: u8) -> bool {
        match self {
            Ty::Param(q) => *q == p,
            Ty::Adt(_, v) | Ty::Tup(v) => v.iter().any(|t| t.fixes(p)),
            Ty::Arr(t, _) | Ty::Ref(t, _) | Ty::Mut(t) | Ty::Ptr(t) => t.fixes(p),
            _ => false,
        }
    }
    pub fn is_prim(&self) -> bool {
        matches!(self, Ty::Prim(_))
    }
    pub fn is_adt(&self) -> bool {
        matches!(self, Ty::Adt(..))
    }
    pub fn depth(&self) -> usize {
        match self {
            Ty::Adt(_, v) | Ty::Tup(v) => 1 + v.iter().map(|t| t.depth()).max().unwrap_or(0),
            Ty::Arr(t, _) | Ty::Ref(t, _) | Ty::Mut(t) | Ty::Ptr(t) | Ty::Proj(t, ..) => t.depth(),
            _ => 0,
        }
    }
}

/// `ty: trait<args>`
#[derive(Clone, PartialEq, Debug)]
pub struct Pred {
    pub ty: Ty,
    pub tr: usize,
    pub args: Vec<Ty>,
}
pub fn pred(p: u8, tr: usize) -> Pred {
    Pred { ty: Ty::Param(p), tr, args: vec![] }
}
#[derive(Clone, Default, Debug)]
pub struct Gens {
    pub params: Vec<u8>,
    pub preds: Vec<Pred>,
    /// Written as a where-clause.
    pub wher: bool,
}

/// Text with symbolic types and calls.
pub type R = Vec<P>;
#[derive(Clone, Debug)]
pub enum P {
    Str(String),
    Ty(Ty),
    /// `self`, or `this` in a plain fn.
    This,
    Call(Box<Call>),
    /// Associated const: self type, trait, index.
    Const(Ty, usize, usize),
    /// Struct or variant path of a type; whether its arguments are left out.
    Ctor(Ty, Option<String>, bool),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Dot,
    /// `T::m`
    Path,
    /// `Tr::m`, also used where the self type is found by inference.
    Trait,
    /// `<T as Tr>::m`
    Qual,
}
/// What the text of a receiver is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pk {
    Value,
    Ref,
    Mut,
}
#[derive(Clone, Debug)]
pub enum Callee {
    Method { tr: usize, args: Vec<Ty>, me: Ty, m: usize, v: Option<Ty> },
    Func(usize, Subst),
    Clone(Ty),
}
#[derive(Clone, Debug)]
pub struct Call {
    pub f: Callee,
    pub style: Style,
    /// Leave out type arguments that inference finds.
    pub infer: bool,
    pub recv: Option<(R, Pk)>,
    pub args: Vec<R>,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Recv {
    None,
    Ref,
    Mut,
    Val,
}
#[derive(Clone, Debug)]
pub struct Sig {
    pub name: String,
    pub recv: Recv,
    /// Own parameters; those of the impl or trait are separate.
    pub gens: Gens,
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
    /// All references have one named lifetime.
    pub life: bool,
    pub cost: u64,
    pub level: u32,
}
pub struct Method {
    pub sig: Sig,
    pub body: Option<R>,
    pub doc: String,
}
pub struct Trait {
    pub name: String,
    pub module: usize,
    /// Has the parameter `X`?
    pub gens: Gens,
    pub supers: Vec<usize>,
    pub assoc: Vec<(String, Vec<usize>)>,
    pub consts: Vec<(String, Ty, Option<R>)>,
    pub methods: Vec<Method>,
    pub level: u32,
    /// Implemented by a blanket impl only.
    pub blanket: bool,
    pub doc: String,
}
pub struct Impl {
    pub tr: usize,
    pub args: Vec<Ty>,
    pub me: Ty,
    pub gens: Gens,
    pub assoc: Vec<Ty>,
    pub consts: Vec<Option<R>>,
    pub bodies: Vec<Option<R>>,
    pub module: usize,
    /// Write `Self::Out` in signatures rather than the type.
    pub projs: bool,
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Shape {
    Unit,
    Tuple,
    Named,
}
pub struct Variant {
    pub name: String,
    pub shape: Shape,
    pub fields: Vec<(String, Ty)>,
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Kind {
    Struct,
    Enum,
    /// A struct whose fields only its own fixed code uses.
    Opaque,
}
pub struct Adt {
    pub name: String,
    pub module: usize,
    pub arity: usize,
    pub kind: Kind,
    pub variants: Vec<Variant>,
    pub clone: bool,
    pub copy: bool,
    /// Bounds of the inherent impl.
    pub inh: Gens,
    pub doc: String,
}
pub struct Func {
    pub sig: Sig,
    pub adt: Option<usize>,
    pub module: usize,
    pub body: R,
    pub doc: String,
    pub called: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum Item {
    Adt(usize),
    Trait(usize),
    Impl(usize),
    /// All inherent methods of a type.
    Inherent(usize),
    Fn(usize),
}
pub struct Mod {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Head {
    Any,
    Adt(usize),
    Prim(&'static str),
    Unit,
    Tup(usize),
    Arr,
    Ref,
    Other,
}
fn head(t: &Ty) -> Head {
    match t {
        Ty::Param(_) => Head::Any,
        Ty::Adt(a, _) => Head::Adt(*a),
        Ty::Prim(p) => Head::Prim(p),
        Ty::Unit => Head::Unit,
        Ty::Tup(v) => Head::Tup(v.len()),
        Ty::Arr(..) => Head::Arr,
        Ty::Ref(..) => Head::Ref,
        _ => Head::Other,
    }
}

pub enum How {
    Impl(usize, Subst),
    Bound,
    Builtin,
}

/// The builtin traits.
pub const CLONE: usize = 0;
pub const COPY: usize = 1;

#[derive(Default)]
pub struct World {
    pub mods: Vec<Mod>,
    pub adts: Vec<Adt>,
    pub traits: Vec<Trait>,
    pub impls: Vec<Impl>,
    pub funcs: Vec<Func>,
    index: HashMap<(usize, Head), Vec<usize>>,
    /// Method names that need the trait to be named in calls.
    pub clash: HashSet<String>,
}

pub fn matches(pat: &Ty, t: &Ty, s: &mut Subst) -> bool {
    match (pat, t) {
        (Ty::Param(p), _) if *p != SELF => match &s[*p as usize] {
            Some(b) => b == t,
            None => {
                s[*p as usize] = Some(t.clone());
                true
            }
        },
        (Ty::Adt(a, v), Ty::Adt(b, w)) => a == b && v.iter().zip(w).all(|(p, t)| matches(p, t, s)),
        (Ty::Tup(v), Ty::Tup(w)) => v.len() == w.len() && v.iter().zip(w).all(|(p, t)| matches(p, t, s)),
        (Ty::Arr(p, n), Ty::Arr(t, m)) => n == m && matches(p, t, s),
        (Ty::Ref(p, _), Ty::Ref(t, _)) | (Ty::Mut(p), Ty::Mut(t)) | (Ty::Ptr(p), Ty::Ptr(t)) => matches(p, t, s),
        // Opaque projections: the same one, of types that match. Comparing them would confuse the parameters of the
        // pattern with those of `t`, which have the same names.
        (Ty::Proj(p, r, a), Ty::Proj(t, q, b)) => r == q && a == b && matches(p, t, s),
        _ => pat == t,
    }
}

impl World {
    pub fn add_impl(&mut self, i: Impl) -> usize {
        let id = self.impls.len();
        self.index.entry((i.tr, head(&i.me))).or_default().push(id);
        self.impls.push(i);
        id
    }
    /// Supertraits, transitively, with the trait itself first.
    pub fn closure(&self, tr: usize) -> Vec<usize> {
        let mut v = vec![tr];
        let mut i = 0;
        while i < v.len() {
            for &s in &self.traits[v[i]].supers {
                if !v.contains(&s) {
                    v.push(s);
                }
            }
            i += 1;
        }
        v
    }
    /// Adds the supertraits of all bounds.
    pub fn elaborate(&self, preds: &[Pred]) -> Vec<Pred> {
        let mut r: Vec<Pred> = vec![];
        for p in preds {
            for (i, tr) in self.closure(p.tr).into_iter().enumerate() {
                let q = Pred { ty: p.ty.clone(), tr, args: if i == 0 { p.args.clone() } else { vec![] } };
                if !r.contains(&q) {
                    r.push(q);
                }
            }
        }
        r
    }
    /// Impls that could be for this type, by the head of their self type.
    pub fn candidates(&self, tr: usize, t: &Ty) -> impl Iterator<Item = usize> + '_ {
        let one = self.index.get(&(tr, head(t))).into_iter();
        let any = if head(t) == Head::Any { None } else { self.index.get(&(tr, Head::Any)) };
        one.chain(any).flatten().copied()
    }
    pub fn applies(&self, i: usize, env: &[Pred], t: &Ty, args: Option<&[Ty]>) -> Option<Subst> {
        let im = &self.impls[i];
        let mut s = NONE;
        if !matches(&im.me, t, &mut s) {
            return None;
        }
        if let Some(args) = args {
            if !im.args.iter().zip(args).all(|(p, t)| matches(p, t, &mut s)) {
                return None;
            }
        }
        im.gens.preds.iter().all(|p| self.holds(env, p, &s)).then_some(s)
    }
    pub fn holds(&self, env: &[Pred], p: &Pred, s: &Subst) -> bool {
        let t = self.norm(env, &p.ty.subst(s));
        let args: Vec<Ty> = p.args.iter().map(|a| self.norm(env, &a.subst(s))).collect();
        self.prove(env, &t, p.tr, &args).is_some()
    }
    /// Selects a proof of `t: tr<args>`; the bounds in `env` must be elaborated and the types normalised.
    pub fn prove(&self, env: &[Pred], t: &Ty, tr: usize, args: &[Ty]) -> Option<How> {
        if env.iter().any(|p| p.tr == tr && p.ty == *t && p.args == args) {
            return Some(How::Bound);
        }
        if let Ty::Proj(_, r, a) = t {
            if self.traits[*r].assoc[*a].1.iter().any(|b| self.closure(*b).contains(&tr)) {
                return Some(How::Bound);
            }
        }
        if tr <= COPY {
            let ok = match t {
                Ty::Unit | Ty::Prim(_) | Ty::Ref(..) | Ty::Ptr(_) => true,
                Ty::Tup(v) => v.iter().all(|t| self.prove(env, t, tr, &[]).is_some()),
                Ty::Arr(t, _) => self.prove(env, t, tr, &[]).is_some(),
                Ty::Adt(a, v) => (if tr == CLONE { self.adts[*a].clone } else { self.adts[*a].copy }) && v.iter().all(|t| self.prove(env, t, tr, &[]).is_some()),
                Ty::Param(_) | Ty::Mut(_) | Ty::Proj(..) => false,
            };
            return ok.then_some(How::Builtin);
        }
        let mut found = None;
        for i in self.candidates(tr, t) {
            if let Some(s) = self.applies(i, env, t, Some(args)) {
                assert!(found.is_none(), "overlapping impls of {} for {t:?}", self.traits[tr].name);
                found = Some(How::Impl(i, s));
            }
        }
        found
    }
    pub fn norm(&self, env: &[Pred], t: &Ty) -> Ty {
        t.map(&mut |t| {
            let Ty::Proj(me, tr, a) = t else { return None };
            let me = self.norm(env, me);
            Some(match self.prove(env, &me, *tr, &[]) {
                Some(How::Impl(i, s)) => self.norm(env, &self.impls[i].assoc[*a].subst(&s)),
                _ => Ty::Proj(Box::new(me), *tr, *a),
            })
        })
    }
    pub fn method(&self, tr: usize, name: &str) -> usize {
        self.traits[tr].methods.iter().position(|m| m.sig.name == name).unwrap()
    }
}

// ---- ropes

pub trait Piece {
    fn add(self, r: &mut R);
}
impl Piece for &str {
    fn add(self, r: &mut R) {
        match r.last_mut() {
            Some(P::Str(s)) => s.push_str(self),
            _ => r.push(P::Str(self.to_string())),
        }
    }
}
impl Piece for String {
    fn add(self, r: &mut R) {
        self.as_str().add(r)
    }
}
impl Piece for &String {
    fn add(self, r: &mut R) {
        self.as_str().add(r)
    }
}
impl Piece for P {
    fn add(self, r: &mut R) {
        match self {
            P::Str(s) => s.add(r),
            p => r.push(p),
        }
    }
}
impl Piece for R {
    fn add(self, r: &mut R) {
        for p in self {
            p.add(r);
        }
    }
}
impl Piece for &R {
    fn add(self, r: &mut R) {
        self.clone().add(r)
    }
}
impl Piece for &Ty {
    fn add(self, r: &mut R) {
        r.push(P::Ty(self.clone()))
    }
}
macro_rules! rp {
    ($($e:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut r: crate::traits::model::R = vec![];
        $( crate::traits::model::Piece::add($e, &mut r); )*
        r
    }};
}
pub(crate) use rp;

/// Text with `$0`..`$9` standing for pieces and `$s` for `self`.
pub fn fill(text: &str, with: &[R]) -> R {
    let mut r = vec![];
    let mut parts = text.split('$');
    parts.next().unwrap().add(&mut r);
    for p in parts {
        let (c, rest) = p.split_at(1);
        match c {
            "s" => r.push(P::This),
            d => (&with[d.parse::<usize>().unwrap()]).add(&mut r),
        }
        rest.add(&mut r);
    }
    r
}
pub fn join(v: Vec<R>, sep: &str) -> R {
    let mut r = vec![];
    for (i, x) in v.into_iter().enumerate() {
        if i > 0 {
            sep.add(&mut r);
        }
        x.add(&mut r);
    }
    r
}
/// The text, if there is nothing else in it.
pub fn plain(r: &R) -> Option<&str> {
    match r.as_slice() {
        [P::Str(s)] => Some(s),
        _ => None,
    }
}
pub fn newlines(r: &R) -> usize {
    r.iter().map(|p| if let P::Str(s) = p { s.matches('\n').count() } else { 0 }).sum()
}
