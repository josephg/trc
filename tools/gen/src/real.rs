//! Profile `real`: the mix of `normal` with traits and generics at the rates of real code (docs/SPEC.md §13.4).
//!
//! The plan of `normal` is extended rather than replaced. A type parameter, the `Self` of a trait and a projection
//! are *stand-in* types without fields, whose methods are those of their bounds. An instance of a generic type or fn
//! is a *view*: another table entry with concrete types, printed as a use of its master and never as an item. Bodies
//! of generic items are generated once, on stand-ins, and calls pick views like any other fn.

use crate::ast::{leak, S};
use crate::body::Gen;
use crate::names;
use crate::rng::Rng;
use crate::world::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub type TraitId = u32;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Kind {
    #[default]
    Item,
    /// Type parameter, `Self` of a trait, or projection.
    Stand,
    View,
}
/// What this profile adds to a type.
#[derive(Clone, Default)]
pub struct Gx {
    pub kind: Kind,
    /// Stand-ins for the parameters of a generic type.
    pub params: Vec<AdtId>,
    /// Of a view: the generic type and its arguments.
    pub of: AdtId,
    pub args: Vec<Ty>,
    /// Of a stand-in.
    pub bounds: Vec<TraitId>,
    pub items: Vec<(TraitId, AdtId)>,
    /// Values are only made from variants.
    pub no_ctor: bool,
    traits: Vec<TraitId>,
    synced: bool,
}
/// What this profile adds to a fn.
#[derive(Clone, Default)]
pub struct Fx {
    /// Of a view: the fn it instantiates.
    pub master: Option<FnId>,
    /// Calls need this trait in scope.
    pub tr: Option<TraitId>,
    pub own: Vec<AdtId>,
    pub where_: bool,
    /// Declared in a trait without a body.
    pub abs: bool,
    /// Arguments decide the instance, so literals among them need a type.
    pub loose: bool,
    /// Path needs its type arguments.
    explicit: bool,
    /// Views to call at least once.
    pub plan: Vec<FnId>,
    /// Types worth making values of in the body.
    pub near: Vec<Ty>,
    /// Generic fns called with this one's own parameters.
    pub calls: Vec<FnId>,
    /// Associated type of the impl, printed as a projection in the result.
    pub item: Option<(S, Ty)>,
}
pub struct Trait {
    pub name: S,
    pub module: ModId,
    this: AdtId,
    /// Stand-in for the trait's type parameter.
    arg: Option<AdtId>,
    item: Option<(S, AdtId)>,
    konst: Option<(S, Ty)>,
    supers: Vec<TraitId>,
    copy: bool,
    pub fns: Vec<FnId>,
    impls: Vec<(AdtId, Option<Ty>)>,
    items: HashMap<AdtId, Ty>,
    /// Fns to declare: only for local traits.
    methods: usize,
    provided: usize,
}
pub struct TraitImpl {
    pub adt: AdtId,
    tr: TraitId,
    arg: Option<Ty>,
    item: Option<Ty>,
    konst: Option<ConstId>,
    pub fns: Vec<FnId>,
    where_: bool,
}
#[derive(Default)]
pub struct Plan {
    pub traits: Vec<Trait>,
    views: HashMap<(AdtId, String), AdtId>,
    /// Instances of each generic type that the program should have.
    inst: HashMap<AdtId, Vec<AdtId>>,
    names: HashSet<S>,
    /// The trait that a const of an impl belongs to.
    pub consts: HashMap<ConstId, TraitId>,
}

const OPT: AdtId = 0;
const RES: AdtId = 1;
const SINK_ERROR: AdtId = 2;
const SINK: AdtId = 3;

/// Distinct type arguments per generic item, from the instances rustc makes for three applications.
const INSTANCES: &[(f64, f64)] = &[(0.0, 1.0), (0.56, 1.0), (0.75, 2.0), (0.9, 4.5), (0.95, 8.0), (0.99, 20.0), (1.0, 40.0)];
const IMPLS: &[(f64, f64)] = &[(0.0, 1.0), (0.4, 1.6), (0.5, 2.4), (0.75, 5.0), (0.9, 9.4), (0.95, 16.0), (0.99, 42.0), (1.0, 120.0)];
const IMPL_FN_LINES: &[(f64, f64)] = &[(0.0, 3.0), (0.5, 3.0), (0.75, 7.0), (0.9, 15.0), (0.95, 26.0), (0.99, 72.0), (1.0, 300.0)];

/// Stand-ins for the traits of `std` and of other crates, with impls per 1000 lines.
const STD: &[(S, f64)] = &[
    ("Convert", 1.65), ("Display", 1.45), ("Inspect", 1.0), ("Initial", 0.65), ("Advance", 0.95), ("Same", 0.5), ("Failure", 0.2),
    ("Settled", 1.1), ("Encode", 1.45), ("Decode", 0.6), ("Shown", 0.0),
];
const DISPLAY: TraitId = 1;
const INSPECT: TraitId = 2;
const FAILURE: TraitId = 6;
const SHOWN: TraitId = 10;
/// Impls of these work for types with a lifetime as they are.
const PLAIN_TRAITS: &[TraitId] = &[DISPLAY, INSPECT, FAILURE, 7];

pub const PRELUDE: &str = r#"
/// Stands for `Option`.
#[derive(Clone, Copy)]
pub enum Opt<T> {
    None,
    Some(T),
}

impl<T> Opt<T>
where
    T: Copy,
{
    #[inline]
    pub fn is_some(&self) -> bool {
        match self {
            Opt::Some(_) => true,
            Opt::None => false,
        }
    }

    #[inline]
    pub fn is_none(&self) -> bool {
        !self.is_some()
    }

    pub fn unwrap_or(self, other: T) -> T {
        match self {
            Opt::Some(x) => x,
            Opt::None => other,
        }
    }

    pub fn or(self, other: Opt<T>) -> Opt<T> {
        match self {
            Opt::Some(_) => self,
            Opt::None => other,
        }
    }

    pub fn take(&mut self) -> Opt<T> {
        let old = *self;
        *self = Opt::None;
        old
    }

    pub fn replace(&mut self, value: T) -> Opt<T> {
        let old = *self;
        *self = Opt::Some(value);
        old
    }
}

/// Stands for `Result`.
#[derive(Clone, Copy)]
pub enum Res<T, E> {
    Ok(T),
    Err(E),
}

impl<T, E> Res<T, E>
where
    T: Copy,
    E: Copy,
{
    #[inline]
    pub fn is_ok(&self) -> bool {
        match self {
            Res::Ok(_) => true,
            Res::Err(_) => false,
        }
    }

    #[inline]
    pub fn is_err(&self) -> bool {
        !self.is_ok()
    }

    pub fn ok(self) -> Opt<T> {
        match self {
            Res::Ok(x) => Opt::Some(x),
            Res::Err(_) => Opt::None,
        }
    }

    pub fn err(self) -> Opt<E> {
        match self {
            Res::Ok(_) => Opt::None,
            Res::Err(e) => Opt::Some(e),
        }
    }
}

#[derive(Clone, Copy)]
pub enum SinkError {
    Closed,
    Full,
}

/// Where text goes.
#[derive(Clone, Copy)]
pub struct Sink {
    sum: u64,
    len: usize,
}

impl Sink {
    pub fn new() -> Sink {
        Sink { sum: 0, len: 0 }
    }

    pub fn write_u64(&mut self, value: u64) -> Res<(), SinkError> {
        if self.len >= 1 << 40 {
            return Res::Err(SinkError::Full);
        }
        self.sum = mix(self.sum, value);
        self.len += 1;
        Res::Ok(())
    }

    pub fn write_char(&mut self, value: char) -> Res<(), SinkError> {
        self.write_u64(value as u64)
    }

    pub fn write_str(&mut self, text: &str) -> Res<(), SinkError> {
        self.write_u64(text.len() as u64)
    }

    pub fn finish(&self) -> u64 {
        self.sum
    }
}

/// Stands for `From`.
pub trait Convert<S> {
    fn convert(source: S) -> Self;
}

pub trait Display {
    fn display(&self, out: &mut Sink) -> Res<(), SinkError>;
}

/// Stands for `Debug`.
pub trait Inspect {
    fn inspect(&self, out: &mut Sink) -> Res<(), SinkError>;
}

/// Stands for `Default`.
pub trait Initial {
    fn initial() -> Self;
}

/// Stands for `Iterator`.
pub(crate) trait Advance {
    type Item: Copy;

    fn advance(&mut self) -> Opt<Self::Item>;

    fn remaining(&self) -> usize;
}

/// Stands for `PartialEq`.
pub trait Same {
    fn same(&self, other: &Self) -> bool;

    fn differs(&self, other: &Self) -> bool {
        !self.same(other)
    }
}

/// Stands for `Error`.
pub trait Failure: Inspect + Display {}

/// Stands for marker traits.
pub trait Settled {}

/// Stands for `Serialize`.
pub(crate) trait Encode {
    type Error: Copy;

    fn encode(&self, out: &mut Sink) -> Res<(), Self::Error>;

    fn encoded_len(&self) -> usize;
}

/// Stands for `Deserialize`.
pub trait Decode: Copy {
    fn decode(source: &mut Sink) -> Res<Self, SinkError>;
}

/// Stands for `ToString`.
pub trait Shown {
    fn shown(&self) -> u64;
}

impl<T: Display> Shown for T {
    fn shown(&self) -> u64 {
        let mut out = Sink::new();
        match self.display(&mut out) {
            Res::Ok(_) => out.finish(),
            Res::Err(_) => 0,
        }
    }
}
"#;

fn stand(name: S, bounds: Vec<TraitId>) -> Adt {
    Adt {
        name, module: 0, is_enum: false, variants: vec![Variant { name: "", shape: Shape::Unit, fields: vec![], disc: None }],
        lifetime: false, size: 8, methods: vec![], ctor: 0, consts: vec![],
        g: Gx { kind: Kind::Stand, bounds, no_ctor: true, ..Default::default() },
    }
}
fn variant(name: S, tys: &[Ty]) -> Variant {
    let fields: Vec<Field> = tys.iter().enumerate().map(|(i, &ty)| Field { name: leak(i.to_string()), ty, private: false }).collect();
    Variant { name, shape: if tys.is_empty() { Shape::Unit } else { Shape::Tuple }, fields, disc: None }
}
fn shuffle<T>(rng: &mut Rng, v: &mut [T]) {
    for i in (1..v.len()).rev() {
        v.swap(i, rng.below(i + 1));
    }
}
type Map = Vec<(AdtId, Ty)>;

impl World {
    pub fn real(&self) -> bool {
        self.cfg.profile == "real"
    }

    fn instances(&self, rng: &mut Rng) -> usize {
        ((rng.quantile(INSTANCES) * self.cfg.instances).round() as usize).max(1)
    }

    // ---- questions ----

    /// The table entry that holds cost and body of a fn.
    pub fn slot(&self, mut f: FnId) -> usize {
        while let Some(m) = self.func(f).x.master {
            f = m;
        }
        f as usize
    }
    /// Position in the order in which types may contain each other by value.
    pub fn rank(&self, a: AdtId) -> AdtId {
        let g = &self.adt(a).g;
        match g.kind {
            Kind::Item => a,
            Kind::Stand => 0,
            Kind::View => g.args.iter().map(|&t| self.ty_rank(t)).max().unwrap_or(0).max(g.of),
        }
    }
    fn ty_rank(&self, t: Ty) -> AdtId {
        match t {
            Ty::Adt(a) => self.rank(a),
            _ => 0,
        }
    }
    /// The item that a view is printed as.
    pub fn canon(&self, it: Item) -> Item {
        let of = |a: AdtId| if self.adt(a).g.kind == Kind::View { self.adt(a).g.of } else { a };
        match it {
            Item::Adt(a) => Item::Adt(of(a)),
            Item::Variant(a, i) => Item::Variant(of(a), i),
            Item::Fn(f) => Item::Fn(self.slot(f) as u32),
            it => it,
        }
    }
    /// Whether the type mentions a stand-in.
    pub fn open(&self, t: Ty) -> bool {
        match t {
            Ty::Adt(a) => {
                let g = &self.adt(a).g;
                g.kind == Kind::Stand || !g.params.is_empty() || g.args.iter().any(|&t| self.open(t))
            }
            Ty::Ref(t) | Ty::Mut(t) | Ty::Slice(t) | Ty::SliceMut(t) | Ty::Arr(t, _) => self.open(*t),
            Ty::Tup(v) => v.iter().any(|&t| self.open(t)),
            _ => false,
        }
    }
    fn mentions(&self, t: Ty, p: AdtId) -> bool {
        match t {
            Ty::Adt(a) => a == p || self.adt(a).g.args.iter().any(|&t| self.mentions(t, p)),
            Ty::Ref(t) | Ty::Mut(t) | Ty::Slice(t) | Ty::SliceMut(t) | Ty::Arr(t, _) => self.mentions(*t, p),
            Ty::Tup(v) => v.iter().any(|&t| self.mentions(t, p)),
            _ => false,
        }
    }
    /// The generic type behind an instance (or itself) and the arguments.
    pub fn generic(&self, a: AdtId) -> Option<(AdtId, Vec<Ty>)> {
        let g = &self.adt(a).g;
        match g.kind {
            Kind::View => Some((g.of, g.args.clone())),
            Kind::Item if !g.params.is_empty() => Some((a, g.params.iter().map(|&p| Ty::Adt(p)).collect())),
            _ => None,
        }
    }
    /// Whether field `i` of the variant has a type that depends on the type's parameters.
    pub fn dependent(&self, of: AdtId, vi: usize, i: usize) -> bool {
        self.open(self.adt(of).variants[vi].fields[i].ty)
    }
    /// Whether the fields of a variant fix all type arguments.
    pub fn determined(&self, of: AdtId, vi: usize) -> bool {
        let v = &self.adt(of).variants[vi];
        self.adt(of).g.params.iter().all(|&p| v.fields.iter().any(|f| self.mentions(f.ty, p)))
    }
    fn implied_copy(&self, t: TraitId) -> bool {
        let t = &self.r.traits[t as usize];
        t.copy || t.supers.iter().any(|&s| self.implied_copy(s))
    }
    /// A trait and its supertraits.
    fn closure(&self, t: TraitId) -> Vec<TraitId> {
        let mut v = vec![t];
        let mut i = 0;
        while i < v.len() {
            for &s in &self.r.traits[v[i] as usize].supers {
                if !v.contains(&s) {
                    v.push(s);
                }
            }
            i += 1;
        }
        v
    }
    /// Fns of impls of traits and provided fns: bodies of the module beyond those in inherent impls.
    pub fn extra(&self, m: usize) -> Vec<FnId> {
        let md = &self.mods[m];
        let provided = md.traits.iter().flat_map(|&t| &self.r.traits[t as usize].fns).filter(|&&f| !self.func(f).x.abs);
        md.timpls.iter().flat_map(|b| &b.fns).chain(provided).copied().collect()
    }
    /// What the driver calls for a fn: the fn itself, or instances of it.
    pub fn targets(&self, f: FnId) -> Vec<FnId> {
        let fu = self.func(f);
        let open = !fu.x.own.is_empty() || fu.of.is_some_and(|a| self.open(Ty::Adt(a)));
        if open { fu.x.plan.clone() } else { vec![f] }
    }

    // ---- substitution ----

    fn subst(&mut self, t: Ty, map: &Map) -> Ty {
        match t {
            Ty::Adt(a) => {
                if let Some(x) = map.iter().find(|x| x.0 == a) {
                    return x.1;
                }
                let Some((of, args)) = self.generic(a) else { return t };
                let new: Vec<Ty> = args.iter().map(|&x| self.subst(x, map)).collect();
                Ty::Adt(self.view(of, new))
            }
            Ty::Ref(x) => Ty::Ref(lt(self.subst(*x, map))),
            Ty::Mut(x) => Ty::Mut(lt(self.subst(*x, map))),
            Ty::Slice(x) => Ty::Slice(lt(self.subst(*x, map))),
            Ty::Arr(x, n) => Ty::Arr(lt(self.subst(*x, map)), n),
            Ty::Tup(v) => {
                let v: Vec<Ty> = v.iter().map(|&x| self.subst(x, map)).collect();
                Ty::Tup(Box::leak(v.into_boxed_slice()))
            }
            t => t,
        }
    }
    /// The instance of a generic type.
    fn view(&mut self, of: AdtId, args: Vec<Ty>) -> AdtId {
        let params = self.adt(of).g.params.clone();
        if args.iter().zip(&params).all(|(&a, &p)| a == Ty::Adt(p)) {
            return of;
        }
        let key = (of, format!("{args:?}"));
        if let Some(&v) = self.r.views.get(&key) {
            return v;
        }
        let map: Map = params.iter().copied().zip(args.iter().copied()).collect();
        let shape: Vec<(S, Shape, Vec<(S, Ty, bool)>)> =
            self.adt(of).variants.iter().map(|v| (v.name, v.shape, v.fields.iter().map(|f| (f.name, f.ty, f.private)).collect())).collect();
        let variants: Vec<Variant> = shape
            .into_iter()
            .map(|(name, shape, fs)| {
                let fields = fs.into_iter().map(|(name, ty, private)| Field { name, ty: self.subst(ty, &map), private }).collect();
                Variant { name, shape, fields, disc: None }
            })
            .collect();
        let size = variants.iter().map(|v| v.fields.iter().map(|f| self.size(f.ty) + 7 & !7).sum::<u32>()).max().unwrap_or(0) + 8;
        let m = self.adt(of);
        let new = Adt {
            name: m.name, module: m.module, is_enum: m.is_enum, variants, lifetime: false, size, methods: vec![], ctor: 0, consts: vec![],
            g: Gx { kind: Kind::View, of, args, no_ctor: m.g.no_ctor, ..Default::default() },
        };
        self.adts.push(new);
        let id = self.adts.len() as u32 - 1;
        self.r.views.insert(key, id);
        id
    }
    fn opt(&mut self, t: Ty) -> Ty {
        Ty::Adt(self.view(OPT, vec![t]))
    }
    fn res(&mut self, t: Ty, e: Ty) -> Ty {
        Ty::Adt(self.view(RES, vec![t, e]))
    }
    /// The associated type of `t` under a trait.
    fn item_of(&mut self, t: Ty, tr: TraitId) -> Ty {
        let Ty::Adt(a) = t else { unreachable!("associated type of {t:?}") };
        let g = self.adt(a).g.clone();
        match g.kind {
            Kind::Stand => match g.items.iter().find(|x| x.0 == tr) {
                Some(x) => Ty::Adt(x.1),
                None => {
                    let name = leak(format!("{}::{}", self.adt(a).name, self.r.traits[tr as usize].item.unwrap().0));
                    self.adts.push(stand(name, vec![]));
                    let id = self.adts.len() as u32 - 1;
                    self.adts[a as usize].g.items.push((tr, id));
                    Ty::Adt(id)
                }
            },
            Kind::View => {
                let map = self.type_map(a);
                let t = self.r.traits[tr as usize].items[&g.of];
                self.subst(t, &map)
            }
            Kind::Item => self.r.traits[tr as usize].items[&a],
        }
    }
    /// Adds what `p` stands for, and what its projections stand for.
    fn bind(&mut self, map: &mut Map, p: AdtId, t: Ty) {
        map.push((p, t));
        for (tr, id) in self.adt(p).g.items.clone() {
            let x = self.item_of(t, tr);
            map.push((id, x));
        }
    }
    fn type_map(&mut self, view: AdtId) -> Map {
        let g = self.adt(view).g.clone();
        let mut map = vec![];
        for (p, t) in self.adt(g.of).g.params.clone().into_iter().zip(g.args) {
            self.bind(&mut map, p, t);
        }
        map
    }
    /// From a trait's declaration to `me`.
    fn trait_map(&mut self, tr: TraitId, me: Ty, arg: Option<Ty>) -> Map {
        let t = &self.r.traits[tr as usize];
        let (this, item, x) = (t.this, t.item, t.arg);
        let mut map = vec![(this, me)];
        if let Some((_, id)) = item {
            map.push((id, self.item_of(me, tr)));
        }
        if let (Some(x), Some(a)) = (x, arg) {
            map.push((x, a));
        }
        map
    }
    /// A table entry for `f` with other types.
    fn view_fn(&mut self, f: FnId, of: Option<AdtId>, map: &Map) -> FnId {
        let fu = self.func(f);
        let (name, module, recv, level, vis, ctor) = (fu.name, fu.module, fu.recv, fu.level, fu.vis, fu.ctor);
        let (ret, x) = (fu.ret, fu.x.clone());
        let ps: Vec<(S, Ty)> = fu.params.iter().map(|p| (p.name, p.ty)).collect();
        let mut own_shown = x.own.is_empty();
        if let Some(a) = of {
            if let Some((g, _)) = self.generic(a) {
                own_shown = self.adt(g).g.params.iter().all(|&p| ps.iter().any(|t| self.mentions(t.1, p)));
            }
        }
        let params = ps.into_iter().map(|(name, ty)| Param { name, ty: self.subst(ty, map) }).collect();
        let ret = self.subst(ret, map);
        let loose = x.loose || recv == Recv::None || !x.own.is_empty();
        self.fns.push(Func {
            name, module, of, recv, params, ret, level, lines: 0, vis, ctor, tick_a: false, unsafe_: false,
            x: Fx { master: Some(f), tr: x.tr, loose, explicit: !own_shown, ..Default::default() },
        });
        self.fns.len() as u32 - 1
    }

    // ---- types ----

    fn add_fn(&mut self, of: AdtId, name: S, recv: Recv, params: &[(S, Ty)], ret: Ty, level: u8) -> FnId {
        self.fns.push(Func {
            name, module: self.adt(of).module, of: Some(of), recv, params: params.iter().map(|&(name, ty)| Param { name, ty }).collect(),
            ret, level, lines: 0, vis: "pub ", ctor: false, tick_a: false, unsafe_: false, x: Fx::default(),
        });
        let f = self.fns.len() as u32 - 1;
        self.adts[of as usize].methods.push(f);
        f
    }
    /// The types of `PRELUDE`; they come before all others.
    pub fn real_prelude(&mut self) {
        let item = |name: S, is_enum: bool, variants: Vec<Variant>, params: Vec<AdtId>, no_ctor: bool| Adt {
            name, module: 0, is_enum, variants, lifetime: false, size: 16, methods: vec![], ctor: 0, consts: vec![],
            g: Gx { params, no_ctor, ..Default::default() },
        };
        let t = Ty::Adt;
        self.adts.push(item("Opt", true, vec![variant("None", &[]), variant("Some", &[t(4)])], vec![4], true));
        self.adts.push(item("Res", true, vec![variant("Ok", &[t(5)]), variant("Err", &[t(6)])], vec![5, 6], true));
        self.adts.push(item("SinkError", true, vec![variant("Closed", &[]), variant("Full", &[])], vec![], true));
        let mut v = variant("", &[Ty::P(P::U64), Ty::P(P::Usize)]);
        v.shape = Shape::Named;
        for (f, n) in v.fields.iter_mut().zip(["sum", "len"]) {
            (f.name, f.private) = (n, true);
        }
        self.adts.push(item("Sink", false, vec![v], vec![], false));
        for n in ["T", "T", "E"] {
            self.adts.push(stand(n, vec![]));
        }
        let done = self.res(Ty::Unit, t(SINK_ERROR));
        let some = self.view(OPT, vec![t(5)]);
        let none = self.view(OPT, vec![t(6)]);
        let (b, o, r) = (Ty::P(P::Bool), t(OPT), t(5));
        use Recv::*;
        self.add_fn(OPT, "is_some", Ref, &[], b, 0);
        self.add_fn(OPT, "is_none", Ref, &[], b, 0);
        self.add_fn(OPT, "unwrap_or", Val, &[("other", t(4))], t(4), 0);
        self.add_fn(OPT, "or", Val, &[("other", o)], o, 0);
        self.add_fn(OPT, "take", Mut, &[], o, 0);
        self.add_fn(OPT, "replace", Mut, &[("value", t(4))], o, 0);
        let _ = r;
        self.add_fn(RES, "is_ok", Ref, &[], b, 0);
        self.add_fn(RES, "is_err", Ref, &[], b, 0);
        self.add_fn(RES, "ok", Val, &[], t(some), 0);
        self.add_fn(RES, "err", Val, &[], t(none), 0);
        let new = self.add_fn(SINK, "new", None, &[], t(SINK), 0);
        self.fns[new as usize].ctor = true;
        self.adts[SINK as usize].ctor = new;
        self.add_fn(SINK, "write_u64", Mut, &[("value", Ty::P(P::U64))], done, 0);
        self.add_fn(SINK, "write_char", Mut, &[("value", Ty::P(P::Char))], done, 0);
        self.add_fn(SINK, "write_str", Mut, &[("text", Ty::Str)], done, 0);
        self.add_fn(SINK, "finish", Ref, &[], Ty::P(P::U64), 0);
    }

    fn add_trait(&mut self, name: S, module: ModId) -> TraitId {
        self.adts.push(stand("Self", vec![]));
        let this = self.adts.len() as u32 - 1;
        self.adts[this as usize].module = module;
        self.r.traits.push(Trait {
            name, module, this, arg: None, item: None, konst: None, supers: vec![], copy: false, fns: vec![], impls: vec![],
            items: HashMap::new(), methods: 0, provided: 0,
        });
        self.r.traits.len() as u32 - 1
    }
    fn new_stand(&mut self, name: S, bounds: Vec<TraitId>) -> AdtId {
        self.adts.push(stand(name, bounds));
        self.adts.len() as u32 - 1
    }
    /// Records that `a` implements `t`, and its supertraits as well.
    fn implement(&mut self, a: AdtId, t: TraitId) {
        for t in self.closure(t) {
            if !self.r.traits[t as usize].impls.iter().any(|x| x.0 == a) {
                self.r.traits[t as usize].impls.push((a, None));
                self.adts[a as usize].g.traits.push(t);
            }
        }
    }

    /// Which types are generic, which traits exist and what implements them. Runs before fields are made.
    pub fn real_shells(&mut self, rng: &mut Rng) {
        let lines = self.cfg.lines as f64 / 1000.0;
        let own: Vec<AdtId> = (0..self.adts.len() as u32).filter(|&a| self.adt(a).module > 0).collect();
        for &(name, _) in STD {
            self.r.names.insert(name);
            self.add_trait(name, 0);
        }
        for n in ["convert", "display", "inspect", "initial", "advance", "same", "differs", "encode", "decode", "shown", "remaining", "encoded_len", "take", "replace", "or", "ok", "err"] {
            self.r.names.insert(n);
        }
        self.r.traits[0].arg = Some(self.new_stand("S", vec![]));
        let item = self.new_stand("Self::Item", vec![]);
        self.r.traits[4].item = Some(("Item", item));
        self.r.traits[6].supers = vec![INSPECT, DISPLAY];
        let error = self.new_stand("Self::Error", vec![]);
        self.r.traits[8].item = Some(("Error", error));
        self.r.traits[9].copy = true;
        for m in 1..self.mods.len() {
            let mut taken = self.taken(m);
            for _ in 0..Self::count(rng, 0.9, self.mods[m].lines) {
                let name = Self::fresh(&mut taken, || names::type_name(rng));
                let t = self.add_trait(name, m as u32);
                self.mods[m].traits.push(t);
                self.mods[m].scope.insert(Item::Trait(t), name);
                let n = if rng.pct(11) { 0 } else { rng.quantile(&[(0.0, 1.0), (0.3, 1.0), (0.55, 2.0), (0.8, 3.0), (0.93, 6.0), (1.0, 25.0)]).round() as usize };
                // A quarter has provided fns, and those have many.
                let provided = if n > 0 && rng.pct(27) { rng.quantile(&[(0.0, 1.0), (0.5, 3.0), (0.9, 12.0), (1.0, 40.0)]).round() as usize } else { 0 };
                let n = n + provided;
                (self.r.traits[t as usize].methods, self.r.traits[t as usize].provided) = (n, provided);
                self.r.traits[t as usize].copy = provided > 0 || rng.pct(25);
                if n > provided && rng.pct(18) {
                    let id = self.new_stand("X", vec![]);
                    self.r.traits[t as usize].arg = Some(id);
                } else if n > provided && rng.pct(28) {
                    let n = rng.pick(&["Output", "Item", "Key", "State", "Target"]);
                    let id = self.new_stand(leak(format!("Self::{n}")), vec![]);
                    self.r.traits[t as usize].item = Some((n, id));
                }
                if rng.pct(5) {
                    let s = leak(format!("{}_{}", names::const_name(rng), t));
                    self.r.traits[t as usize].konst = Some((s, Ty::P(rng.pick(&[P::U32, P::Usize, P::Bool]))));
                }
                for _ in 0..rng.pick(&[0, 0, 0, 0, 1, 1, 2]) {
                    let s = if rng.pct(60) { rng.pick(&[INSPECT, INSPECT, DISPLAY, 7]) } else { STD.len() as u32 + rng.below((t as usize - STD.len()).max(1)) as u32 };
                    let x = &self.r.traits[s as usize];
                    if s < t && x.item.is_none() && x.arg.is_none() && !self.closure(t).contains(&s) {
                        self.r.traits[t as usize].supers.push(s);
                    }
                }
            }
        }
        if own.is_empty() {
            return;
        }
        for &a in &own {
            let enums = self.adt(a).is_enum;
            if rng.pct(if enums { 6 } else { 20 }) {
                let names = rng.pick(&[&["T"][..], &["T"], &["T"], &["T"], &["T"], &["I"], &["S"], &["K", "V"], &["T", "U"], &["A", "B", "C"]]);
                let params = names.iter().map(|n| self.new_stand(n, vec![])).collect();
                self.adts[a as usize].g.params = params;
            }
        }
        for t in STD.len()..self.r.traits.len() {
            if rng.pct(9) {
                continue;
            }
            let n = rng.quantile(IMPLS).round() as usize;
            let m = self.r.traits[t].module as usize;
            let mut near = self.mods[m].adts.clone();
            shuffle(rng, &mut near);
            let around = own.partition_point(|&a| self.adt(a).module < m as u32);
            for i in 0..n {
                // Types of the module first, then of its surroundings, then any.
                let a = match near.get(i) {
                    Some(&a) if i < 6 => a,
                    _ if rng.pct(70) => own[(around + rng.below(n + 12)).min(own.len() - 1)],
                    _ => rng.pick(&own),
                };
                self.implement(a, t as u32);
            }
        }
        let generic: Vec<AdtId> = own.iter().copied().filter(|&a| !self.adt(a).g.params.is_empty()).collect();
        for (t, &(_, rate)) in STD.iter().enumerate() {
            let have = self.r.traits[t].impls.len() as f64;
            let n = (rate * lines - have).max(0.0);
            let goal = self.r.traits[t].impls.len() + n as usize + (rng.f() < n.fract()) as usize;
            for _ in 0..n as usize * 3 + 3 {
                if self.r.traits[t].impls.len() >= goal {
                    break;
                }
                let a = if !generic.is_empty() && rng.pct(22) { rng.pick(&generic) } else { rng.pick(&own) };
                // These make values from nothing, which type parameters do not offer.
                if [0, 3, 9].contains(&t) && self.adt(a).g.params.len() > (t == 0) as usize {
                    continue;
                }
                if t == 0 {
                    // Several sources for one type.
                    self.r.traits[0].impls.push((a, None));
                    self.adts[a as usize].g.traits.push(0);
                } else {
                    self.implement(a, t as u32);
                }
            }
        }
        for &a in &own {
            for p in self.adt(a).g.params.clone() {
                if rng.pct(50) {
                    let k = self.instances(rng).min(8);
                    let b = self.bound(rng, k, a).or_else(|| self.bound(rng, 1, a));
                    self.adts[p as usize].g.bounds = b.into_iter().collect();
                }
            }
        }
    }
    /// A trait to require of a type parameter, with at least `k` types to choose from that come before `before`.
    fn bound(&self, rng: &mut Rng, k: usize, before: AdtId) -> Option<TraitId> {
        for _ in 0..12 {
            let n = self.r.traits.len();
            // Traits of std are 55% of bounds.
            let t = if rng.pct(55) || n == STD.len() { rng.pick(&[1, 1, 2, 2, 3, 4, 4, 5, 8, 8, 9]) } else { STD.len() + rng.below(n - STD.len()) };
            let t = t as u32;
            if self.r.traits[t as usize].arg.is_none() && self.choices(&[t], before).len() >= k {
                return Some(t);
            }
        }
        None
    }
    fn choices(&self, bounds: &[TraitId], before: AdtId) -> Vec<AdtId> {
        let Some(&b) = bounds.first() else { return vec![] };
        let all = &self.r.traits[b as usize].impls;
        let ok = |a: AdtId| a < before && !self.adt(a).lifetime && self.adt(a).g.params.is_empty();
        all.iter().map(|x| x.0).filter(|&a| ok(a) && bounds[1..].iter().all(|&b| self.r.traits[b as usize].impls.iter().any(|x| x.0 == a))).collect()
    }
    /// Whether a type may have a lifetime parameter.
    pub fn may_borrow(&self, a: AdtId) -> bool {
        self.adt(a).g.params.is_empty() && self.adt(a).g.traits.iter().all(|t| PLAIN_TRAITS.contains(t))
    }
    /// An argument for a type parameter.
    fn argument(&mut self, rng: &mut Rng, m: usize, bounds: &[TraitId], before: AdtId) -> Option<Ty> {
        if bounds.is_empty() {
            let near: Vec<AdtId> = self.mods[m].adts_near.iter().copied().filter(|&a| self.rank(a) < before && !self.adt(a).lifetime && !self.open(Ty::Adt(a))).collect();
            if near.is_empty() || rng.pct(35) {
                return Some(Ty::P(rng.pick(&[P::U32, P::U32, P::Usize, P::U8, P::U64, P::I32])));
            }
            return Some(Ty::Adt(near[rng.zipf(near.len())]));
        }
        let v = self.choices(bounds, before);
        if v.is_empty() {
            return None;
        }
        let home: Vec<AdtId> = v.iter().copied().filter(|&a| self.mods[m].adts_near.contains(&a)).collect();
        Some(Ty::Adt(if !home.is_empty() && rng.pct(60) { rng.pick(&home) } else { rng.pick(&v) }))
    }
    fn instance(&mut self, rng: &mut Rng, m: usize, of: AdtId, before: AdtId) -> Option<AdtId> {
        let mut args = vec![];
        for p in self.adt(of).g.params.clone() {
            let b = self.adt(p).g.bounds.clone();
            args.push(self.argument(rng, m, &b, before)?);
        }
        Some(self.view(of, args))
    }

    /// Adjusts the fields of a type under construction: instances of generic types, options, own parameters.
    pub fn real_fields(&mut self, rng: &mut Rng, id: AdtId, variants: &mut [Variant], size: &mut u32) {
        let m = self.adt(id).module as usize;
        let params = self.adt(id).g.params.clone();
        for v in variants.iter_mut() {
            for f in &mut v.fields {
                if let Ty::Adt(a) = f.ty {
                    if !self.adt(a).g.params.is_empty() {
                        f.ty = self.instance(rng, m, a, id).map_or(Ty::P(P::U32), Ty::Adt);
                    }
                }
                if !params.is_empty() && !f.ty.is_ref() && rng.pct(40) {
                    f.ty = Ty::Adt(rng.pick(&params));
                }
                if !self.has_lt(f.ty) && rng.pct(17) && self.size(f.ty) < 64 {
                    f.ty = self.opt(f.ty);
                    *size += 8;
                }
            }
        }
        // Every parameter must occur.
        for (i, &p) in params.iter().enumerate() {
            if variants.iter().any(|v| v.fields.iter().any(|f| self.mentions(f.ty, p))) {
                continue;
            }
            let n = variants.len();
            let v = &mut variants[i % n];
            if v.shape == Shape::Unit {
                v.shape = Shape::Tuple;
            }
            let k = v.fields.len();
            let name = if v.shape == Shape::Tuple { leak(k.to_string()) } else { leak(format!("{}_{k}", ["value", "inner", "extra"][i % 3])) };
            v.fields.push(Field { name, ty: Ty::Adt(p), private: rng.pct(45) && self.adt(id).g.params.len() > 0 && !name.starts_with('9') });
            *size += 8;
        }
        if self.adt(id).is_enum {
            for v in variants.iter_mut() {
                v.disc = None;
                v.fields.iter_mut().for_each(|f| f.private = false);
            }
        }
    }

    /// Fixes the instances each generic type has, and replaces generic types by them where values are made.
    pub fn real_views(&mut self, rng: &mut Rng) {
        let last = self.adts.len() as u32;
        let masters: Vec<AdtId> = (4..last).filter(|&a| self.adt(a).g.kind == Kind::Item && !self.adt(a).g.params.is_empty()).collect();
        for a in masters {
            // Methods draw from these for themselves.
            let k = self.instances(rng).max(self.instances(rng));
            let m = self.adt(a).module as usize;
            let mut v: Vec<AdtId> = vec![];
            for _ in 0..k * 3 {
                if v.len() < k {
                    // The first argument need not come earlier: the instance is not part of any type yet.
                    v.extend(self.instance(rng, m, a, last).filter(|x| !v.contains(x)));
                }
            }
            self.r.inst.insert(a, v);
        }
        let errors: Vec<AdtId> = (4..last).filter(|&a| self.adt(a).is_enum && self.adt(a).g.kind == Kind::Item && self.adt(a).g.params.is_empty() && !self.adt(a).lifetime).collect();
        for m in 1..self.mods.len() {
            let old = std::mem::take(&mut self.mods[m].adts_near);
            let mut near = vec![];
            for a in old {
                if self.adt(a).g.params.is_empty() {
                    near.push(a);
                } else {
                    let v = self.r.inst[&a].clone();
                    for _ in 0..2 {
                        if !v.is_empty() {
                            let x = rng.pick(&v);
                            if !near.contains(&x) {
                                near.push(x);
                            }
                        }
                    }
                }
            }
            self.mods[m].adts_near = near;
            // One error type for most of a module.
            let own = self.mods[m].adts_near.iter().copied().find(|&a| errors.contains(&a));
            let e = match own {
                Some(a) if rng.pct(50) => a,
                _ if errors.is_empty() || rng.pct(10) => SINK_ERROR,
                _ => errors[rng.zipf(errors.len())],
            };
            self.mods[m].error = e;
        }
    }

    // ---- signatures ----

    fn some_ty(&mut self, rng: &mut Rng, m: usize) -> Ty {
        let near = &self.mods[m].adts_near;
        if !near.is_empty() && rng.pct(55) {
            let a = near[rng.zipf(near.len())];
            if !self.adt(a).lifetime {
                return Ty::Adt(a);
            }
        }
        Ty::P(self.prim(rng, m as u32))
    }
    /// Results as in real code: options, results and `Self` are frequent.
    fn real_ret(&mut self, rng: &mut Rng, m: usize, of: Option<AdtId>, old: Ty, near: &[Ty], all: &[Ty]) -> Ty {
        let t = if !near.is_empty() && rng.pct(45) { rng.pick(near) } else { self.some_ty(rng, m) };
        match rng.below(100) {
            0..=9 if !all.is_empty() && rng.pct(45) => self.opt(rng.pick(all)),
            0..=9 => self.opt(t),
            10..=33 => {
                let e = Ty::Adt(self.mods[m].error);
                let t = if rng.pct(38) { Ty::Unit } else { t };
                self.res(t, e)
            }
            34..=43 if of.is_some_and(|a| !self.adt(a).lifetime) => Ty::Adt(of.unwrap()),
            44..=55 if !near.is_empty() => t,
            _ => old,
        }
    }
    /// Whether a value of type `t` can be read from a field.
    fn reaches(&self, a: AdtId, t: Ty, m: usize) -> bool {
        self.adt(a).fields().iter().any(|f| f.ty == t && (!f.private || self.adt(a).module == m as u32))
    }
    /// Parameters and result of an inherent or free fn.
    pub fn real_sig(&mut self, rng: &mut Rng, m: usize, of: Option<AdtId>, recv: Recv, params: &mut [Param], ret: &mut Ty) {
        let near: Vec<Ty> = of.map_or(vec![], |a| self.adt(a).g.params.iter().map(|&p| Ty::Adt(p)).collect());
        for p in params.iter_mut() {
            if !p.ty.is_ref() && !self.has_lt(p.ty) {
                if !near.is_empty() && rng.pct(35) {
                    p.ty = rng.pick(&near);
                }
                if rng.pct(13) {
                    p.ty = self.opt(p.ty);
                }
            }
        }
        if *ret != Ty::Unit {
            // Values of a parameter's type have to come from somewhere.
            let have: Vec<Ty> = near.iter().copied().filter(|&t| params.iter().any(|p| p.ty == t) || recv != Recv::None && self.reaches(of.unwrap(), t, m)).collect();
            let of = of.filter(|&a| recv != Recv::None || self.adt(a).g.params.is_empty());
            *ret = self.real_ret(rng, m, of, *ret, &have, &near);
        }
    }

    /// The fns of all traits and impls.
    pub fn real_traits(&mut self, rng: &mut Rng) {
        use Recv::*;
        let t = Ty::Adt;
        let b = Ty::P(P::Bool);
        let done = self.res(Ty::Unit, t(SINK_ERROR));
        let sink = Ty::Mut(lt(t(SINK)));
        let this = |w: &World, i: usize| w.r.traits[i].this;
        let decl = |w: &mut World, i: usize, name: S, recv: Recv, ps: &[(S, Ty)], ret: Ty, abs: bool| {
            let me = this(w, i);
            let f = w.add_fn(me, name, recv, ps, ret, if abs { 1 } else { 2 });
            w.fns[f as usize].x.abs = abs;
            w.fns[f as usize].x.loose = w.r.traits[i].arg.is_some();
            w.r.traits[i].fns.push(f);
        };
        let s = self.r.traits[0].arg.unwrap();
        let me = this(self, 0);
        decl(self, 0, "convert", None, &[("source", t(s))], t(me), true);
        decl(self, 1, "display", Ref, &[("out", sink)], done, true);
        decl(self, 2, "inspect", Ref, &[("out", sink)], done, true);
        let me = this(self, 3);
        decl(self, 3, "initial", None, &[], t(me), true);
        let x = self.opt(t(self.r.traits[4].item.unwrap().1));
        decl(self, 4, "advance", Mut, &[], x, true);
        decl(self, 4, "remaining", Ref, &[], Ty::P(P::Usize), true);
        let me = Ty::Ref(lt(t(this(self, 5))));
        decl(self, 5, "same", Ref, &[("other", me)], b, true);
        decl(self, 5, "differs", Ref, &[("other", me)], b, false);
        let e = t(self.r.traits[8].item.unwrap().1);
        let x = self.res(Ty::Unit, e);
        decl(self, 8, "encode", Ref, &[("out", sink)], x, true);
        decl(self, 8, "encoded_len", Ref, &[], Ty::P(P::Usize), true);
        let me = this(self, 9);
        let x = self.res(t(me), t(SINK_ERROR));
        decl(self, 9, "decode", None, &[("source", sink)], x, true);
        decl(self, SHOWN as usize, "shown", Ref, &[], Ty::P(P::U64), false);
        for i in STD.len()..self.r.traits.len() {
            self.local_trait(rng, i);
        }
        for i in 0..self.r.traits.len() {
            for k in 0..self.r.traits[i].impls.len() {
                self.real_impl(rng, i, k);
            }
        }
    }
    fn local_trait(&mut self, rng: &mut Rng, i: usize) {
        use Recv::*;
        let t = &self.r.traits[i];
        let (m, n, provided, this, copy) = (t.module as usize, t.methods, t.provided, t.this, t.copy);
        let (arg, item, konst) = (t.arg, t.item, t.konst);
        let mixed = t.impls.iter().any(|x| !self.adt(x.0).g.params.is_empty());
        for k in 0..n {
            let abs = k >= provided;
            let name = loop {
                let s = if rng.pct(50) { self.vocab[rng.zipf(self.vocab.len())] } else { leak(names::fn_name(rng)) };
                let s = if self.r.names.contains(s) { leak(names::fn_name(rng)) } else { s };
                if !["new", "create", "from_raw", "with_defaults"].contains(&s) && self.r.names.insert(s) {
                    break s;
                }
            };
            let recv = match rng.below(100) {
                0..=52 => Ref,
                53..=77 => Mut,
                78..=89 if copy => Val,
                _ if abs => None,
                _ => Ref,
            };
            let mut taken = HashSet::new();
            let mut ps: Vec<(S, Ty)> = vec![];
            for _ in 0..rng.pick(&[0, 0, 1, 1, 1, 2, 3]) {
                let v = &self.vocab;
                let name = Self::fresh(&mut taken, || v[rng.zipf(v.len())].to_string());
                let mut ty = self.param_ty(rng, m);
                if self.has_lt(ty.peel()) && ty != Ty::Str {
                    ty = Ty::P(P::U32);
                }
                ps.push((name, ty));
            }
            let last = k + 1 == n;
            if let (Some(x), true) = (arg, last) {
                ps.push(("from", Ty::Adt(x)));
            } else if rng.pct(8) {
                ps.push(("rhs", Ty::Ref(lt(Ty::Adt(this)))));
            }
            let old = match self.ret_ty(rng, m) {
                x if self.has_lt(x) => Ty::P(P::Bool),
                x => x,
            };
            let ret = match item {
                Some((_, x)) if last && (recv != None || !mixed) => if rng.pct(50) { Ty::Adt(x) } else { self.opt(Ty::Adt(x)) },
                _ if rng.pct(if recv == Mut { 35 } else { 8 }) => Ty::Unit,
                _ if recv == Ref && rng.pct(7) => Ty::Str,
                _ => self.real_ret(rng, m, (copy && (recv != None || !mixed)).then_some(this), old, &[], &[]),
            };
            let f = self.add_fn(this, name, recv, &ps, ret, 0);
            let fu = &mut self.fns[f as usize];
            fu.level = if abs { rng.pick(&[1, 1, 1, 2, 2]) } else { 3 };
            fu.lines = if abs { 0 } else { rng.quantile(&[(0.0, 3.0), (0.5, 3.0), (0.75, 5.0), (0.9, 11.0), (1.0, 60.0)]).round() as u32 };
            fu.x.abs = abs;
            fu.x.loose = arg.is_some();
            self.r.traits[i].fns.push(f);
        }
        if let Some((name, ty)) = konst {
            let Ty::P(p) = ty else { unreachable!() };
            let c = self.add_const(m, Some(this), name, ty, p.inv(), String::new(), "pub ", false, false);
            self.adts[this as usize].consts.push(c);
        }
    }
    fn real_impl(&mut self, rng: &mut Rng, i: usize, k: usize) {
        let a = self.r.traits[i].impls[k].0;
        let tid = i as u32;
        let (home, root) = (self.adt(a).module, i < STD.len());
        let m = if root || rng.pct(70) || !self.adt(a).g.params.is_empty() { home } else { self.r.traits[i].module } as usize;
        let own: Vec<Ty> = self.adt(a).g.params.iter().map(|&p| Ty::Adt(p)).collect();
        let mut arg = None;
        if self.r.traits[i].arg.is_some() {
            let used: Vec<Ty> = self.r.traits[i].impls.iter().filter(|x| x.0 == a).filter_map(|x| x.1).collect();
            let Some(x) = (0..8).find_map(|_| Some(self.some_ty(rng, m)).filter(|x| !used.contains(x) && *x != Ty::Adt(a) && self.closed(*x))) else { return };
            // Overlap between instances of generic types is easy to get wrong: keep those to one impl.
            if !used.is_empty() && !own.is_empty() {
                return;
            }
            let x = if own.len() == 1 && i == 0 { own[0] } else { x };
            arg = Some(x);
            self.r.traits[i].impls[k].1 = arg;
        }
        let (mut item, mut shown) = (None, None);
        if self.r.traits[i].item.is_some() {
            let t = if i == 8 {
                Ty::Adt(if rng.pct(40) { SINK_ERROR } else { self.mods[m].error })
            } else if !own.is_empty() && self.reaches(a, own[0], m) && rng.pct(80) {
                own[0]
            } else {
                self.some_ty(rng, m)
            };
            self.r.traits[i].items.insert(a, t);
            item = Some((self.r.traits[i].item.unwrap().0, t));
            // `Self::Error` would name a variant of that name first.
            shown = item.filter(|x| !self.adt(a).variants.iter().any(|v| v.name == x.0));
        }
        let map = self.trait_map(tid, Ty::Adt(a), arg);
        let mut fns = vec![];
        for f in self.r.traits[i].fns.clone() {
            let fu = self.func(f);
            let id = if !fu.x.abs && rng.pct(77) {
                let v = self.view_fn(f, Some(a), &map);
                self.fns[v as usize].x.tr = Some(tid);
                if self.func(f).x.plan.is_empty() && own.is_empty() {
                    self.fns[f as usize].x.plan.push(v);
                }
                v
            } else {
                let (name, recv, level, ret) = (fu.name, fu.recv, fu.level, fu.ret);
                let ps: Vec<(S, Ty)> = fu.params.iter().map(|p| (p.name, p.ty)).collect();
                let params = ps.into_iter().map(|(name, ty)| Param { name, ty: self.subst(ty, &map) }).collect();
                let ret = self.subst(ret, &map);
                let lines = rng.quantile(IMPL_FN_LINES).round() as u32;
                let near = if own.is_empty() { vec![] } else { own.clone() };
                self.fns.push(Func {
                    name, module: m as u32, of: Some(a), recv, params, ret, level, lines, vis: "pub ", ctor: false, tick_a: false, unsafe_: false,
                    x: Fx { tr: Some(tid), loose: arg.is_some(), near, item: shown, ..Default::default() },
                });
                let id = self.fns.len() as u32 - 1;
                fns.push(id);
                id
            };
            self.adts[a as usize].methods.push(id);
        }
        if tid == DISPLAY {
            let f = self.r.traits[SHOWN as usize].fns[0];
            let this = self.r.traits[SHOWN as usize].this;
            let v = self.view_fn(f, Some(a), &vec![(this, Ty::Adt(a))]);
            self.fns[v as usize].x.tr = Some(SHOWN);
            self.adts[a as usize].methods.push(v);
        }
        let konst = self.r.traits[i].konst.map(|(name, ty)| {
            let (iv, init) = match ty {
                Ty::P(P::Bool) => (Iv(0, 1), rng.pick(&["true", "false"]).to_string()),
                _ => {
                    let v = rng.range(0, 64);
                    (Iv(v as i128, v as i128), v.to_string())
                }
            };
            let c = self.add_const(m, Some(a), name, ty, iv, init, "", false, false);
            self.adts[a as usize].consts.push(c);
            self.r.consts.insert(c, tid);
            c
        });
        self.mods[m].timpls.push(TraitImpl { adt: a, tr: tid, arg, item: item.map(|x| x.1), konst, fns, where_: rng.pct(50) });
    }
    /// Not a stand-in, nor an instance whose impls depend on others.
    fn closed(&self, t: Ty) -> bool {
        !self.open(t) && !matches!(t, Ty::Adt(a) if self.adt(a).g.kind == Kind::View)
    }
    /// Fns of the module that exist already when inherent and free ones are made.
    pub fn real_count(&self, m: usize) -> usize {
        self.extra(m).len()
    }
    /// The type that a new impl block may be for.
    pub fn real_host(&self, a: AdtId) -> AdtId {
        if self.adt(a).g.kind == Kind::View { self.adt(a).g.of } else { a }
    }

    /// Gives some fns type parameters of their own.
    pub fn real_generic(&mut self, rng: &mut Rng, f: FnId) {
        let fu = self.func(f);
        if fu.tick_a || fu.ret.is_ref() || fu.of.is_some_and(|a| self.adt(a).lifetime || !self.adt(a).g.params.is_empty()) {
            return;
        }
        if !rng.pct(if fu.of.is_none() { 32 } else { 19 }) {
            return;
        }
        let two = rng.pct(20);
        let mut own = vec![];
        for i in 0..1 + two as usize {
            let mut b = vec![];
            if rng.pct(80) {
                let k = self.instances(rng);
                b.extend(self.bound(rng, k.min(12), u32::MAX).or_else(|| self.bound(rng, 1, u32::MAX)));
            }
            let p = self.new_stand(if i == 1 { "U" } else { rng.pick(&["T", "T", "T", "S", "I", "R"]) }, b.clone());
            for t in b {
                if self.r.traits[t as usize].item.is_some() {
                    self.item_of(Ty::Adt(p), t);
                }
            }
            own.push(p);
        }
        let mut near = vec![];
        let old = self.fns[f as usize].params.len();
        for (i, &p) in own.iter().enumerate() {
            let t = Ty::Adt(p);
            near.push(t);
            let mutable = self.adt(p).g.bounds.contains(&4);
            let ty = match rng.below(100) {
                _ if mutable => Ty::Mut(lt(t)),
                0..=49 => t,
                50..=93 => Ty::Ref(lt(t)),
                _ => self.opt(t),
            };
            let ps = &self.fns[f as usize].params;
            if i < old && rng.pct(60) {
                self.fns[f as usize].params[i].ty = ty;
            } else {
                let name = ["value", "item", "with"].into_iter().find(|n| !ps.iter().any(|p| p.name == *n)).unwrap();
                self.fns[f as usize].params.push(Param { name, ty });
            }
        }
        // `Opt<T>` alone may hold no value.
        let safe: Vec<Ty> = own.iter().map(|&p| Ty::Adt(p)).filter(|&t| self.func(f).params.iter().any(|p| p.ty.peel() == t)).collect();
        if !safe.is_empty() && rng.pct(30) {
            let t = rng.pick(&safe);
            self.fns[f as usize].ret = if rng.pct(70) { t } else { self.opt(t) };
        }
        if let Some(&(_, x)) = own.iter().flat_map(|&p| &self.adt(p).g.items).next() {
            if rng.pct(40) {
                self.fns[f as usize].ret = self.opt(Ty::Adt(x));
            }
        }
        let fx = &mut self.fns[f as usize].x;
        (fx.own, fx.near, fx.where_) = (own, near, rng.pct(50));
        // Accept calls on the parameters.
        let l = &mut self.fns[f as usize].level;
        *l = (*l).clamp(2, 4);
    }

    /// Creates the methods of all stand-ins and instances, and the instances of fns.
    pub fn real_finish(&mut self, rng: &mut Rng) {
        let all = u32::MAX;
        let mut generic: Vec<FnId> = (0..self.fns.len() as u32).filter(|&f| !self.func(f).x.own.is_empty()).collect();
        for &f in &generic {
            let (own, m, of) = (self.func(f).x.own.clone(), self.func(f).module as usize, self.func(f).of);
            let k = self.instances(rng);
            let mut seen: Vec<Vec<Ty>> = vec![];
            for _ in 0..k * 3 {
                let args: Option<Vec<Ty>> = own.iter().map(|&p| {
                    let b = self.adt(p).g.bounds.clone();
                    self.argument(rng, m, &b, all)
                }).collect();
                let Some(args) = args else { break };
                if seen.len() < k && !seen.contains(&args) {
                    let mut map = vec![];
                    for (&p, &t) in own.iter().zip(&args) {
                        self.bind(&mut map, p, t);
                    }
                    let v = self.view_fn(f, of, &map);
                    self.fns[f as usize].x.plan.push(v);
                    seen.push(args);
                    if let Some(a) = of {
                        self.adts[a as usize].methods.push(v);
                    }
                }
            }
        }
        // Generic fns that call others with their own parameters.
        generic.retain(|&f| self.func(f).of.is_none() && self.func(f).x.own.len() == 1);
        for &f in &generic {
            let p = self.func(f).x.own[0];
            for _ in 0..12 {
                let g = rng.pick(&generic);
                let q = self.func(g).x.own[0];
                let near = self.func(g).module == self.func(f).module || !self.func(g).vis.is_empty();
                let fits = self.adt(q).g.bounds.iter().all(|&b| self.adt(p).g.bounds.contains(&b));
                if self.func(g).level < self.func(f).level && near && fits && self.func(f).x.calls.len() < 2 {
                    let mut map = vec![];
                    self.bind(&mut map, q, Ty::Adt(p));
                    let v = self.view_fn(g, Option::None, &map);
                    self.fns[f as usize].x.calls.push(v);
                }
            }
        }
        // New types appear on the way.
        let mut a = 0;
        while a < self.adts.len() {
            let id = a as u32;
            a += 1;
            let g = self.adt(id).g.clone();
            if g.synced {
                continue;
            }
            self.adts[id as usize].g.synced = true;
            match g.kind {
                Kind::Item => {}
                Kind::Stand => {
                    let this = self.r.traits.iter().position(|t| t.this == id).map(|t| t as u32);
                    let mut ts: Vec<TraitId> = vec![];
                    for &b in g.bounds.iter().chain(&this) {
                        for t in self.closure(b) {
                            if !ts.contains(&t) && Some(t) != this {
                                ts.push(t);
                            }
                        }
                    }
                    for t in ts {
                        let map = self.trait_map(t, Ty::Adt(id), Option::None);
                        for f in self.r.traits[t as usize].fns.clone() {
                            let v = self.view_fn(f, Some(id), &map);
                            self.fns[v as usize].x.explicit = false;
                            self.adts[id as usize].methods.push(v);
                        }
                    }
                }
                Kind::View => {
                    let map = self.type_map(id);
                    let inst = self.r.inst.get(&g.of).cloned().unwrap_or_default();
                    for f in self.adt(g.of).methods.clone() {
                        let v = self.view_fn(f, Some(id), &map);
                        self.adts[id as usize].methods.push(v);
                        if self.func(f).ctor {
                            self.adts[id as usize].ctor = v;
                        }
                        if inst.contains(&id) && self.func(f).x.plan.len() < self.instances(rng) {
                            self.fns[f as usize].x.plan.push(v);
                            // A provided fn needs one instance as well.
                            if let Some(d) = self.func(f).x.master {
                                if self.func(d).x.plan.is_empty() {
                                    self.fns[d as usize].x.plan.push(v);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    /// Replaces generic fns by their instances in the lists that calls are chosen from.
    pub fn real_calls(&self, v: &mut Vec<FnId>) {
        let mut out = vec![];
        for &f in v.iter() {
            if self.func(f).x.own.is_empty() || self.func(f).x.master.is_some() {
                out.push(f);
            } else {
                out.extend(&self.func(f).x.plan);
            }
        }
        *v = out;
    }

    // ---- costs ----

    pub fn real_ctor_costs(&self, cost: &[AtomicU64]) {
        fn of(w: &World, cost: &[AtomicU64], t: Ty) -> u64 {
            let Ty::Adt(a) = t else { return 3 };
            let ad = w.adt(a);
            3 + ad.g.args.iter().map(|&t| of(w, cost, t)).sum::<u64>() + if ad.g.no_ctor { 0 } else { cost[w.slot(ad.ctor)].load(Relaxed) }
        }
        for (i, a) in self.adts.iter().enumerate() {
            if a.g.kind == Kind::Item && !a.g.no_ctor && i as u32 != SINK {
                let c = a.variants.iter().map(|v| v.fields.iter().map(|f| of(self, cost, f.ty)).sum::<u64>()).max().unwrap_or(0);
                cost[a.ctor as usize].store(c + 10, Relaxed);
            }
        }
        for (i, f) in self.fns.iter().enumerate() {
            if f.x.master.is_none() && f.of.is_some_and(|a| self.adt(a).module == 0) {
                cost[i].store(8, Relaxed);
            }
        }
    }
    /// A call through a bound may reach any impl.
    pub fn real_costs(&self, cost: &[AtomicU64]) {
        let up = |i: usize, c: u64| {
            cost[i].fetch_max(c, Relaxed);
        };
        for md in &self.mods {
            for b in &md.timpls {
                for &f in &b.fns {
                    let t = &self.r.traits[b.tr as usize];
                    let c = cost[f as usize].load(Relaxed);
                    if let Some(&d) = t.fns.iter().find(|&&d| self.func(d).name == self.func(f).name) {
                        up(d as usize, c);
                    }
                    if b.tr == DISPLAY {
                        up(self.r.traits[SHOWN as usize].fns[0] as usize, c + 20);
                    }
                }
            }
        }
    }
}

// ---- printing ----

impl Gen<'_> {
    /// Imports an item when it is first named by a long path, as people do.
    pub fn real_import(&mut self, it: Item, path: S) -> S {
        let w = self.world();
        if !path.contains("::") {
            return path;
        }
        if self.taken.is_empty() {
            self.taken = w.taken(self.m as usize);
        }
        let it = w.canon(it);
        let (base, name) = path.rsplit_once("::").unwrap();
        let root = match it {
            Item::Adt(a) => w.adt(a).module == 0,
            Item::Trait(t) => w.r.traits[t as usize].module == 0,
            Item::Variant(a, _) if a > RES => return path,
            Item::Variant(..) => true,
            _ => return path,
        };
        let base = if root { "crate" } else { base };
        if self.taken.contains(name) || !root && self.rng.pct(20) {
            return path;
        }
        self.taken.insert(name);
        self.imported.insert(it);
        // `base` may itself start with a type that this module imports.
        let base = if let Item::Variant(a, _) = it { format!("crate::{}", w.adt(a).name) } else if ["crate", "super", "self"].contains(&base.split("::").next().unwrap()) { base.to_string() } else { format!("self::{base}") };
        match self.uses.iter_mut().find(|u| u.0 == base && u.1.iter().map(|n| n.len() + 2).sum::<usize>() < 60) {
            Some(u) => u.1.push(name),
            None => self.uses.push((base, vec![name])),
        }
        name
    }
    /// Types that are not printed as a plain path.
    pub fn real_ty(&mut self, a: AdtId) -> Option<String> {
        let w = self.world();
        if w.adt(a).g.kind == Kind::Stand {
            return Some(w.adt(a).name.into());
        }
        let (of, args) = w.generic(a)?;
        if of == a && self.is_this(a) && self.rng.pct(60) {
            return Some("Self".into());
        }
        let args: Vec<String> = args.iter().map(|&t| self.ty(t, "")).collect();
        Some(format!("{}<{}>", self.path(Item::Adt(of)), args.join(", ")))
    }
    /// Path of a type whose arguments must be written in expressions.
    pub fn turbofish(&mut self, a: AdtId) -> String {
        let (of, args) = self.world().generic(a).unwrap();
        let args: Vec<String> = args.iter().map(|&t| self.ty(t, "")).collect();
        format!("{}::<{}>", self.path(Item::Adt(of)), args.join(", "))
    }
    /// Path of a fn of a stand-in or of an instance.
    pub fn real_fn_path(&mut self, f: FnId, a: AdtId) -> Option<S> {
        let w = self.world();
        let fu = w.func(f);
        if w.adt(a).g.kind == Kind::Stand {
            return Some(leak(format!("{}::{}", w.adt(a).name, fu.name)));
        }
        let (of, _) = w.generic(a)?;
        if of == a && self.is_this(a) {
            return Some(leak(format!("Self::{}", fu.name)));
        }
        let p = if fu.x.explicit || self.rng.pct(12) { self.turbofish(a) } else { self.path(Item::Adt(of)).to_string() };
        Some(leak(format!("{p}::{}", fu.name)))
    }
    fn bounds(&mut self, p: AdtId) -> String {
        let w = self.world();
        let bs = &w.adt(p).g.bounds;
        let mut v: Vec<String> = bs.iter().map(|&t| self.path(Item::Trait(t)).to_string()).collect();
        if !bs.iter().any(|&t| w.implied_copy(t)) {
            v.push("Copy".into());
        }
        v.join(" + ")
    }
    /// `<T: A, U>` and the where-clause, which ends in a line break if there is one.
    pub fn generics(&mut self, ps: &[AdtId], where_: bool, ind: &str) -> (String, String) {
        if ps.is_empty() {
            return (String::new(), String::new());
        }
        let w = self.world();
        let v: Vec<(S, String)> = ps.iter().map(|&p| (w.adt(p).name, self.bounds(p))).collect();
        if where_ {
            let names: Vec<S> = v.iter().map(|x| x.0).collect();
            let preds: String = v.iter().map(|x| format!("{ind}    {}: {},\n", x.0, x.1)).collect();
            (format!("<{}>", names.join(", ")), format!("\n{ind}where\n{preds}{ind}"))
        } else {
            let v: Vec<String> = v.iter().map(|x| format!("{}: {}", x.0, x.1)).collect();
            (format!("<{}>", v.join(", ")), String::new())
        }
    }
    /// Header of an impl block up to and including `{`.
    pub fn impl_head(&mut self, a: AdtId, tr: Option<&TraitImpl>, where_: bool) -> String {
        let w = self.world();
        self.set_this(None);
        let ad = w.adt(a);
        let (g, wh) = self.generics(&ad.g.params, where_, "");
        let (g, me) = if ad.lifetime {
            ("<'a>".into(), format!("{}<'a>", self.path(Item::Adt(a))))
        } else {
            (g, self.ty(Ty::Adt(a), ""))
        };
        let of = match tr {
            None => String::new(),
            Some(b) => {
                let arg = b.arg.map_or(String::new(), |t| format!("<{}>", self.ty(t, "")));
                format!("{}{arg} for ", self.path(Item::Trait(b.tr)))
            }
        };
        let s = format!("impl{g} {of}{me}{}{{\n", if wh.is_empty() { " " } else { &wh });
        self.code_lines += s.matches('\n').count() + 1;
        s
    }
    pub fn trait_impl(&mut self, b: &TraitImpl, text: &dyn Fn(FnId) -> String, out: &mut String) {
        let w = self.world();
        let from = out.len();
        let head = self.impl_head(b.adt, Some(b), b.where_);
        out.push_str(head.trim_end_matches('\n'));
        let t = &w.r.traits[b.tr as usize];
        let mut any = false;
        if let Some(ty) = b.item {
            let ty = self.ty(ty, "");
            out.push_str(&format!("\n    type {} = {ty};", t.item.unwrap().0));
            self.code_lines += 1;
            any = true;
        }
        if let Some(c) = b.konst {
            let k = w.konst(c);
            let ty = self.ty(k.ty, "");
            out.push_str(&format!("\n    const {}: {ty} = {};", k.name, k.init));
            self.code_lines += 1;
            any = true;
        }
        for &f in &b.fns {
            out.push_str(if any { "\n\n    " } else { "\n    " });
            if w.func(f).lines <= 8 && self.rng.pct(20) {
                out.push_str("#[inline]\n    ");
                self.code_lines += 1;
            }
            out.push_str(text(f).trim_end());
            any = true;
        }
        out.push_str(if any { "\n}\n\n" } else { "}\n\n" });
        let _ = from;
    }
    pub fn trait_decl(&mut self, t: TraitId, text: &dyn Fn(FnId) -> String, out: &mut String) {
        let w = self.world();
        let t = &w.r.traits[t as usize];
        self.set_this(Some(t.this));
        // An associated type may be of less visibility than a public trait allows.
        let vis = if t.item.is_none() && self.rng.pct(60) { "pub" } else { "pub(crate)" };
        let mut sup: Vec<String> = t.supers.iter().map(|&s| self.path(Item::Trait(s)).to_string()).collect();
        if t.copy {
            sup.push("Copy".into());
        }
        let sup = if sup.is_empty() { String::new() } else { format!(": {}", sup.join(" + ")) };
        out.push_str(&format!("{vis} trait {}{}{sup} {{", t.name, if t.arg.is_some() { "<X>" } else { "" }));
        self.code_lines += 2;
        let mut any = false;
        if let Some((n, _)) = t.item {
            out.push_str(&format!("\n    type {n}: Copy;"));
            self.code_lines += 1;
            any = true;
        }
        if let Some((n, ty)) = t.konst {
            let ty = self.ty(ty, "");
            out.push_str(&format!("\n    const {n}: {ty};"));
            self.code_lines += 1;
            any = true;
        }
        let mut fns = t.fns.clone();
        fns.sort_by_key(|&f| !w.func(f).x.abs);
        for f in fns {
            out.push_str(if any { "\n\n    " } else { "\n    " });
            let s = if w.func(f).x.abs { self.function(f) } else { text(f) };
            out.push_str(s.trim_end());
            any = true;
        }
        out.push_str(if any { "\n}\n\n" } else { "}\n\n" });
    }
    /// `use` declarations for what was named on the way, and for the traits whose methods the module calls.
    pub fn trait_uses(&mut self) -> String {
        let w = self.world();
        let md = &w.mods[self.m as usize];
        for t in std::mem::take(&mut self.needs) {
            let it = Item::Trait(t);
            if md.scope.contains_key(&it) || self.imported.contains(&it) {
                continue;
            }
            let p = w.path(self.m, it);
            if !p.contains("::") || self.real_import(it, p) == p {
                self.uses.push((p.rsplit_once("::").map_or("self", |x| x.0).to_string(), vec![leak(format!("{} as _", w.r.traits[t as usize].name))]));
            }
        }
        // `use crate::{Opt::{self, None, Some}, Sink}` rather than one declaration per level.
        let mut root: Vec<String> = vec![];
        let mut out = String::new();
        for (base, names) in std::mem::take(&mut self.uses) {
            let list = names.join(", ");
            match base.strip_prefix("crate::").filter(|b| ["Opt", "Res"].contains(b)) {
                Some(b) => {
                    root.retain(|n| n != b);
                    let me = if self.taken.contains(b) { "self, " } else { "" };
                    root.push(format!("{b}::{{{me}{list}}}"));
                }
                None if base == "crate" => {
                    for n in names {
                        if !root.iter().any(|r| r.starts_with(&format!("{n}::"))) {
                            root.push(n.into());
                        }
                    }
                }
                None if names.len() == 1 => out.push_str(&format!("use {base}::{list};\n")),
                None => out.push_str(&format!("use {base}::{{{list}}};\n")),
            }
        }
        root.sort();
        if root.len() == 1 {
            out.push_str(&format!("use crate::{};\n", root[0]));
        } else if !root.is_empty() {
            let one = root.join(", ");
            if one.len() < 85 {
                out.push_str(&format!("use crate::{{{one}}};\n"));
            } else {
                out.push_str("use crate::{");
                let mut col = 100;
                for n in root {
                    if col + n.len() > 94 {
                        out.push_str("\n   ");
                        col = 4;
                    }
                    out.push_str(&format!(" {n},"));
                    col += n.len() + 2;
                }
                out.push_str("\n};\n");
            }
        }
        self.code_lines += out.matches('\n').count();
        out
    }
}
