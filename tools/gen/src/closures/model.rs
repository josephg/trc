//! Types, fns, closures and the text ropes that bodies consist of.
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    Unit,
    I64,
    U32,
    U8,
    Usize,
    Bool,
    Adt(usize),
    Opt(Box<Ty>),
    Arr(Box<Ty>, usize),
    /// `&T` or, if true, `&mut T`.
    Ref(Box<Ty>, bool),
    Slice(Box<Ty>, bool),
    FnPtr(Vec<Ty>, Box<Ty>),
    /// Type parameter of the enclosing fn (those of its impl come first).
    Param(usize),
    /// The type of a closure, for the given arguments of the parameters of the fn that it is in.
    Clo(Rc<Closure>, Vec<Ty>),
    /// The type of a fn item.
    Item(usize),
    /// A generic struct with a callable field.
    Holder(usize, Box<Ty>),
}
use Ty::*;

pub fn rf(t: Ty) -> Ty {
    Ref(Box::new(t), false)
}
pub fn slice(t: Ty) -> Ty {
    Slice(Box::new(t), false)
}
pub fn opt(t: Ty) -> Ty {
    Opt(Box::new(t))
}

impl Ty {
    pub fn subst(&self, s: &[Ty]) -> Ty {
        let b = |t: &Ty| Box::new(t.subst(s));
        match self {
            Param(i) => s[*i].clone(),
            Opt(t) => Opt(b(t)),
            Arr(t, n) => Arr(b(t), *n),
            // A reference to a fn item has nothing to refer to in the hand-written form.
            Ref(t, m) => match *b(t) {
                Item(f) => Item(f),
                t => Ref(Box::new(t), *m),
            },
            Slice(t, m) => Slice(b(t), *m),
            FnPtr(a, r) => FnPtr(a.iter().map(|t| t.subst(s)).collect(), b(r)),
            Clo(c, a) => Clo(c.clone(), a.iter().map(|t| t.subst(s)).collect()),
            Holder(h, t) => Holder(*h, b(t)),
            t => t.clone(),
        }
    }
    pub fn is_ref(&self) -> bool {
        matches!(self, Ref(..) | Slice(..))
    }
}

/// How a variable is used at one place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Use {
    Read,
    Mut,
    Move,
}

/// A piece of a body.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum P {
    S(String),
    /// Use of a local variable or parameter. Their names are unique in a fn.
    V(String, Ty, Use),
    /// The name of a variable where it is bound.
    Bind(String),
    /// `Some` or `None`, with the type argument.
    Opt(bool, Ty),
    Clo(Rc<Closure>),
    /// Fn, type arguments, arguments; a receiver is the first argument.
    Call(usize, Vec<Ty>, Vec<R>),
    /// Call of a value of the given type.
    Value(R, Ty, Vec<R>),
    /// A fn as a value, or its path.
    Name(usize),
    Adt(usize),
}
pub type R = Vec<P>;

pub trait Piece {
    fn add(self, r: &mut R);
}
impl Piece for P {
    fn add(self, r: &mut R) {
        r.push(self);
    }
}
impl Piece for &str {
    fn add(self, r: &mut R) {
        if let Some(P::S(l)) = r.last_mut() { l.push_str(self) } else { r.push(P::S(self.into())) }
    }
}
impl Piece for String {
    fn add(self, r: &mut R) {
        self.as_str().add(r)
    }
}
impl Piece for R {
    fn add(self, r: &mut R) {
        for p in self {
            if let P::S(s) = p { s.add(r) } else { r.push(p) }
        }
    }
}
impl Piece for &R {
    fn add(self, r: &mut R) {
        self.clone().add(r)
    }
}
macro_rules! rope {
    ($($e:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut r: R = vec![];
        $( Piece::add($e, &mut r); )*
        r
    }};
}
pub(crate) use rope;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Fn,
    Mut,
    Once,
}

#[derive(Debug)]
pub struct CloParam {
    pub pat: R,
    pub ty: Ty,
    pub annotated: bool,
}
/// Compared by `id`.
#[derive(Debug)]
pub struct Closure {
    pub id: usize,
    pub params: Vec<CloParam>,
    pub ret: Ty,
    pub show_ret: bool,
    /// An expression, or a block with its braces.
    pub body: R,
    pub by_move: bool,
    /// Becomes a fn pointer.
    pub pointer: bool,
}
impl PartialEq for Closure {
    fn eq(&self, o: &Closure) -> bool {
        self.id == o.id
    }
}
impl Eq for Closure {}
impl std::hash::Hash for Closure {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.id.hash(h)
    }
}
impl Closure {
    /// The captured variables, with their types and strongest uses.
    pub fn captures(&self) -> BTreeMap<String, (Ty, Use)> {
        let mut m = BTreeMap::new();
        uses(&self.body, &mut m);
        let mut own = vec![];
        for p in &self.params { binds(&p.pat, &mut own); }
        binds(&self.body, &mut own);
        for b in own { m.remove(&b); }
        m
    }
    pub fn kind(&self) -> Kind {
        match self.captures().values().map(|c| c.1).max() {
            Some(Use::Move) => Kind::Once,
            Some(Use::Mut) => Kind::Mut,
            _ => Kind::Fn,
        }
    }
}
/// The variables that are used in `r`, but in closures only those that they capture.
pub fn uses(r: &R, m: &mut BTreeMap<String, (Ty, Use)>) {
    let mut note = |n: &String, t: &Ty, u: Use| {
        let e = m.entry(n.clone()).or_insert((t.clone(), u));
        e.1 = e.1.max(u);
    };
    for p in r {
        match p {
            P::V(n, t, u) => note(n, t, *u),
            P::Clo(c) => {
                for (n, (t, u)) in c.captures() {
                    // What an inner `move` closure changes is its own copy.
                    note(&n, &t, if c.by_move && u == Use::Mut { Use::Read } else { u });
                }
            }
            _ => {}
        }
    }
    for p in r {
        match p {
            P::Call(_, _, a) => a.iter().for_each(|a| uses(a, m)),
            P::Value(f, _, a) => {
                uses(f, m);
                a.iter().for_each(|a| uses(a, m));
            }
            _ => {}
        }
    }
}
fn binds(r: &R, v: &mut Vec<String>) {
    for p in r {
        match p {
            P::Bind(n) => v.push(n.clone()),
            P::Call(_, _, a) => a.iter().for_each(|a| binds(a, v)),
            P::Value(f, _, a) => {
                binds(f, v);
                a.iter().for_each(|a| binds(a, v));
            }
            _ => {}
        }
    }
}

pub enum Bound {
    None,
    Copy,
    /// Kind, parameters, result, and whether `Copy` is asked for too.
    Call(Kind, Vec<Ty>, Ty, bool),
}
pub struct TParam {
    pub name: &'static str,
    pub bound: Bound,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Owner {
    None,
    Adt(usize),
    /// `Opt<T>`; `T` is the first type parameter of its methods.
    Opt,
    /// As for `Opt`, with the type of the callable field.
    Holder(usize),
}
pub struct Func {
    pub name: String,
    pub module: usize,
    pub owner: Owner,
    pub doc: String,
    pub tparams: Vec<TParam>,
    /// With the receiver, named `self`.
    pub params: Vec<(String, Ty, bool)>,
    pub ret: Ty,
    /// Lines between the braces.
    pub body: R,
    /// Bounds in a where-clause.
    pub wher: bool,
    pub cost: u64,
}
pub struct AdtDef {
    pub name: String,
    pub module: usize,
    pub fields: Vec<(String, Ty)>,
    pub copy: bool,
}
pub struct HolderDef {
    pub name: String,
    pub module: usize,
    pub field: String,
    pub limit: String,
    pub bias: String,
}
#[derive(Default)]
pub struct World {
    pub mods: Vec<String>,
    pub adts: Vec<AdtDef>,
    pub funcs: Vec<Func>,
    pub holders: Vec<HolderDef>,
}
