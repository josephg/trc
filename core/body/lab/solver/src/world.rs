//! What the crates of a project say about traits, read from the files that `dump` wrote, and the index over it.
use crate::{
    env::{EnvId, Envs},
    term::*,
};
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::hash::BuildHasher;
use std::path::Path;

/// A term as written, with its lifetimes, and the same with every free lifetime erased.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sch {
    pub e: T,
    pub x: T,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    No,
    Sized,
    MetaSized,
    Copy,
    Clone,
    Fn(u8),
    AsyncFn(u8),
    AsyncFnKindHelper,
    Future,
    Iterator,
    FusedIterator,
    AsyncIterator,
    Coroutine,
    Discriminant,
    Pointee,
    Tuple,
    FnPtr,
    Destruct,
    Unsize,
    NoDrop,
    Transmute,
    Field,
    TryAsDyn,
    Unpin,
}
/// The associated types that the compiler itself knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LangTy {
    #[default]
    No,
    FnOnceOutput,
    FutureOutput,
    Yield,
    Return,
    Metadata,
    Discriminant,
    IteratorItem,
    AsyncOther,
}
#[derive(Debug, Default)]
pub struct Trait {
    pub auto: bool,
    pub co: bool,
    pub marker: bool,
    pub implicit: bool,
    pub fundamental: bool,
    pub dyn_ok: bool,
    pub alias: bool,
    pub lang: Lang,
    pub kinds: Box<[u8]>,
    pub supers: Vec<Sch>,
    pub clauses: Vec<Sch>,
    pub items: Vec<D>,
    pub names: Vec<Box<str>>,
}
#[derive(Debug, Default)]
pub struct Assoc {
    pub of: D,
    pub lang: LangTy,
    pub is_type: bool,
    pub kinds: Box<[u8]>,
    pub bounds: Vec<Sch>,
    pub others: Vec<Sch>,
    pub own: Vec<Sch>,
}
#[derive(Debug)]
pub struct Value {
    pub term: Option<Sch>,
    pub fixed: bool,
    pub own: bool,
}
#[derive(Debug)]
pub struct Impl {
    pub d: D,
    pub krate: u32,
    pub of: D,
    pub neg: bool,
    pub default: bool,
    /// its type can never be `Sized`, so that items may be left out
    pub unsized_self: bool,
    pub kinds: Box<[u8]>,
    pub head: Sch,
    pub clauses: Vec<Sch>,
    /// the impls that it specialises
    pub wider: Vec<D>,
    pub values: FxHashMap<D, Value>,
}
#[derive(Debug, Default)]
pub struct Adt {
    pub phantom: bool,
    pub is_struct: bool,
    pub is_enum: bool,
    pub fundamental: bool,
    pub manual: bool,
    pub unsafe_fields: bool,
    pub kinds: Box<[u8]>,
    pub sized: [Option<Sch>; 2],
    pub discr: Option<T>,
    pub last: Option<Sch>,
    pub fields: Vec<Sch>,
    pub clauses: Vec<Sch>,
}
#[derive(Debug, Default)]
pub struct Opaque {
    pub hidden: Option<Sch>,
    pub bounds: Vec<Sch>,
    pub others: Vec<Sch>,
    pub clauses: Vec<Sch>,
}
#[derive(Debug)]
pub struct FnItem {
    pub callable: bool,
    pub sig: Sch,
    pub clauses: Vec<Sch>,
}
#[derive(Debug, Default)]
pub struct Cor {
    pub kind: Box<str>,
    pub movable: bool,
    pub hidden: Vec<Sch>,
}
pub type ImplId = u32;
#[derive(Debug)]
pub struct Def {
    pub hash: u128,
    pub path: Box<str>,
    pub krate: u32,
}

/// Things kept by the item they describe.
#[derive(Debug)]
pub struct ByItem<X> {
    at: Vec<u32>,
    all: Vec<(D, X)>,
}
impl<X> Default for ByItem<X> {
    fn default() -> Self {
        ByItem { at: vec![], all: vec![] }
    }
}
impl<X> ByItem<X> {
    #[inline]
    pub fn get(&self, d: &D) -> Option<&X> {
        let i = *self.at.get(d.0 as usize)?;
        if i == 0 {
            None
        } else {
            Some(&self.all[i as usize - 1].1)
        }
    }
    pub fn get_mut(&mut self, d: &D) -> Option<&mut X> {
        let i = *self.at.get(d.0 as usize)?;
        if i == 0 {
            None
        } else {
            Some(&mut self.all[i as usize - 1].1)
        }
    }
    pub fn contains_key(&self, d: &D) -> bool {
        self.get(d).is_some()
    }
    pub fn insert(&mut self, d: D, x: X) {
        let i = d.0 as usize;
        if self.at.len() <= i {
            self.at.resize(i + 1, 0)
        }
        if self.at[i] == 0 {
            self.all.push((d, x));
            self.at[i] = self.all.len() as u32
        } else {
            self.all[self.at[i] as usize - 1].1 = x
        }
    }
    pub fn entry(&mut self, d: D) -> &mut X
    where
        X: Default,
    {
        if !self.contains_key(&d) {
            self.insert(d, X::default())
        }
        let i = self.at[d.0 as usize];
        &mut self.all[i as usize - 1].1
    }
    pub fn iter(&self) -> impl Iterator<Item = (&D, &X)> {
        self.all.iter().map(|(d, x)| (d, x))
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
}
impl<X> std::ops::Index<&D> for ByItem<X> {
    type Output = X;
    fn index(&self, d: &D) -> &X {
        self.get(d).expect("an item that was entered")
    }
}

/// What stands at the head of a type, as far as impls are told apart by it. `None`: anything may be there.
pub fn head(ts: &Terms, t: T) -> Option<K> {
    match ts.k(t) {
        K::Var(_)
        | K::ConstVar(_)
        | K::Param(_)
        | K::Proj(_)
        | K::Opaque(_)
        | K::Free(_)
        | K::Err
        | K::Uneval(_)
        | K::Erased
        | K::IntVar(_)
        | K::FloatVar(_) => None,
        K::FnPtr(h, _) => Some(K::FnPtr(h, ts.kids(t).len() as u16)),
        K::Dyn => ts.kids(t)[1..]
            .iter()
            .find_map(|&p| {
                if let K::DynTrait(d, _) = ts.k(p) {
                    Some(K::DynTrait(d, 0))
                } else {
                    None
                }
            })
            .or(Some(K::Dyn)),
        K::Tuple => Some(K::Binder(ts.kids(t).len() as u16)),
        K::Pat(_) => head(ts, ts.kid(t, 0)),
        k => Some(k),
    }
}
/// Heads of the arguments after `Self`, then of the first children of `Self`, one byte each. 0: anything.
pub type Print = [u8; 8];
pub fn print(ts: &Terms, of: T, shallow: impl Fn(T) -> T) -> Print {
    let mut p = [0; 8];
    let kids = ts.kids(of);
    let me = shallow(kids[0]);
    let byte = |t: T| head(ts, shallow(t)).map_or(0, |k| (FxBuildHasher.hash_one(k) >> 56) as u8 | 1);
    let own = byte(me);
    for i in 0..4 {
        p[i] = kids.get(i + 1).map_or(own, |&a| byte(a))
    }
    if !matches!(ts.k(me), K::FnPtr(..) | K::Dyn) {
        for (p, &a) in p[4..].iter_mut().zip(ts.kids(me)) {
            *p = byte(a)
        }
    }
    p
}
fn prints_fit(a: &Print, b: &Print) -> bool {
    a.iter().zip(b).all(|(a, b)| *a == 0 || *b == 0 || a == b)
}
#[derive(Default)]
pub struct Bucket {
    all: Vec<(Print, ImplId)>,
    by: Option<(usize, FxHashMap<u8, Vec<(Print, ImplId)>>, Vec<(Print, ImplId)>)>,
}
impl Bucket {
    fn add(&mut self, p: Print, i: ImplId) {
        if let Some((a, by, any)) = &mut self.by {
            if p[*a] == 0 {
                any.push((p, i))
            } else {
                by.entry(p[*a]).or_default().push((p, i))
            }
        }
        self.all.push((p, i));
        if self.by.is_none() && self.all.len() == 17 {
            let best = (0..8)
                .max_by_key(|&a| {
                    let mut s: Vec<u8> = self.all.iter().map(|x| x.0[a]).collect();
                    s.sort();
                    s.dedup();
                    s.len()
                })
                .unwrap();
            let mut by: FxHashMap<u8, Vec<_>> = FxHashMap::default();
            let mut any = vec![];
            for &(p, i) in &self.all {
                if p[best] == 0 {
                    any.push((p, i))
                } else {
                    by.entry(p[best]).or_default().push((p, i))
                }
            }
            self.by = Some((best, by, any));
        }
    }
    /// Impls that heads do not exclude.
    pub fn fits(&self, p: Print) -> impl Iterator<Item = ImplId> + '_ {
        let (a, b): (&[_], &[_]) = match &self.by {
            Some((a, by, any)) if p[*a] != 0 => (by.get(&p[*a]).map_or(&[], |v| v), any),
            _ => (&self.all, &[]),
        };
        a.iter().chain(b).filter(move |x| prints_fit(&p, &x.0)).map(|x| x.1)
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
}
#[derive(Default)]
pub struct Index {
    pub by: FxHashMap<(D, K), Bucket>,
    pub blanket: ByItem<Bucket>,
    /// traits of which some impl specialises another
    pub special: FxHashSet<D>,
}

pub struct World {
    pub g: Global,
    pub defs: Vec<Def>,
    pub ids: FxHashMap<u128, D>,
    pub crates: FxHashMap<u64, u32>,
    pub sees: FxHashMap<Box<str>, Vec<bool>>,
    pub traits: ByItem<Trait>,
    pub assocs: ByItem<Assoc>,
    pub adts: ByItem<Adt>,
    pub opaques: ByItem<Opaque>,
    pub fns: ByItem<FnItem>,
    pub cors: ByItem<Cor>,
    pub cocs: FxHashMap<D, D>,
    pub impls: Vec<Impl>,
    pub impl_of: FxHashMap<D, ImplId>,
    pub index: Index,
    pub lang: FxHashMap<Box<str>, D>,
    pub item_envs: FxHashMap<D, EnvId>,
    pub envs: Envs,
    /// by rules, then the same for generated code, where more is visible
    pub known: [crate::table::Known; 4],
    pub prims: Vec<T>,
    pub unit: T,
    pub erased: T,
    pub crate_names: FxHashMap<u32, Box<str>>,
}
pub struct Question {
    pub id: u32,
    pub src: u8,
    pub env: D,
    pub goal: T,
}
#[derive(Clone, Copy, Debug)]
pub enum Event {
    Bind(T, T),
    Ask { q: u32, goal: T, trial: bool, said: u8 },
}
pub struct Body {
    pub env: D,
    pub own: Vec<D>,
    pub events: Vec<Event>,
}
#[derive(Clone, Debug)]
pub struct Said {
    pub r: u8,
    pub choice: u8,
    pub by: Option<D>,
    pub binds: Option<T>,
    pub lives: Vec<(u32, T)>,
    pub rules: Vec<(u8, T, T)>,
}
/// One file of questions, with the answers of both solvers of rustc.
pub struct Asked {
    pub krate: Box<str>,
    pub from: &'static str,
    pub questions: Vec<Question>,
    pub own: FxHashMap<D, Vec<D>>,
    pub bodies: Vec<Body>,
    pub uses: Vec<T>,
    pub said: [FxHashMap<u32, Said>; 2],
    pub nanos: [u64; 2],
}

struct Tables {
    d: Vec<D>,
    t: Vec<T>,
}
struct Words<'a>(std::str::SplitAsciiWhitespace<'a>, &'a Tables);
impl<'a> Words<'a> {
    fn w(&mut self) -> &'a str {
        self.0.next().unwrap_or("")
    }
    fn n(&mut self) -> usize {
        self.w().parse().unwrap_or(0)
    }
    fn d(&mut self) -> D {
        let n = self.n();
        self.1.d[n]
    }
    fn t(&mut self) -> T {
        let n = self.n();
        self.1.t[n]
    }
    fn list(&mut self) -> Vec<T> {
        let n = self.n();
        (0..n).map(|_| self.t()).collect()
    }
    fn kinds(&mut self) -> Box<[u8]> {
        let w = self.w().as_bytes();
        w[..w.len() - 1].into()
    }
}

impl World {
    pub fn new() -> Self {
        let g = Global::new();
        let envs = Envs::new(&g);
        let prims = (0..PRIMS.len()).map(|p| g.mk(K::Prim(p as u8), &[])).collect();
        let unit = g.mk(K::Tuple, &[]);
        let erased = g.mk(K::Erased, &[]);
        World {
            g,
            defs: vec![Def { hash: 0, path: "?".into(), krate: 0 }],
            ids: FxHashMap::default(),
            crates: FxHashMap::default(),
            sees: FxHashMap::default(),
            traits: ByItem::default(),
            assocs: ByItem::default(),
            adts: ByItem::default(),
            opaques: ByItem::default(),
            fns: ByItem::default(),
            cors: ByItem::default(),
            cocs: FxHashMap::default(),
            impls: vec![],
            impl_of: FxHashMap::default(),
            index: Index::default(),
            lang: FxHashMap::default(),
            item_envs: FxHashMap::default(),
            envs,
            known: std::array::from_fn(|i| crate::table::Known::new(i as u8)),
            prims,
            unit,
            erased,
            crate_names: FxHashMap::default(),
        }
    }
    pub fn name(&self, d: D) -> &str {
        &self.defs[d.0 as usize].path
    }
    fn krate(&mut self, id: u64) -> u32 {
        let n = self.crates.len() as u32;
        *self.crates.entry(id).or_insert(n)
    }
    fn def(&mut self, hash: u128, path: &str) -> D {
        if let Some(&d) = self.ids.get(&hash) {
            return d;
        }
        let d = D(self.defs.len() as u32);
        let krate = self.krate((hash >> 64) as u64);
        self.ids.insert(hash, d);
        self.defs.push(Def { hash, path: path.into(), krate });
        d
    }
    fn sch(&self, x: T) -> Sch {
        let mut ts = Terms::new(&self.g);
        Sch { e: ts.erase(x), x }
    }
    fn schs(&self, v: Vec<T>) -> Vec<Sch> {
        let mut o: Vec<Sch> = Vec::with_capacity(v.len());
        let mut seen = FxHashSet::default();
        for x in v {
            if seen.insert(x) {
                o.push(self.sch(x))
            }
        }
        o
    }
    fn term(&mut self, tag: &str, w: &mut Words) -> T {
        let kids = |w: &mut Words| {
            let mut v = vec![];
            while let Some(x) = w.0.next() {
                v.push(w.1.t[x.parse::<usize>().unwrap()])
            }
            v
        };
        let dn = |w: &mut Words| {
            let s = w.w();
            let (a, b) = s.split_once(':').unwrap();
            (w.1.d[a.parse::<usize>().unwrap()], b.parse::<u16>().unwrap())
        };
        let k = match tag {
            "re" => K::Erased,
            "rs" => K::Static,
            "rp" => K::Named(w.n() as u32),
            "rl" => {
                let s = w.w();
                let (a, b) = s.split_once(':').unwrap();
                let a = w.1.d[a.parse::<usize>().unwrap()].0;
                let b = b.parse::<usize>().map_or(b.to_string(), |b| w.1.d[b].0.to_string());
                K::Named(1000 + self.g.text(&format!("{a}:{b}")))
            }
            "rv" => K::LVar(w.n() as u32),
            "rb" => {
                let s = w.w();
                let (a, b) = s.split_once(':').unwrap();
                K::Bound(a.parse().unwrap(), b.parse().unwrap())
            }
            "p" => {
                let s = w.w();
                return self.prims[PRIMS.iter().position(|p| *p == s).unwrap()];
            }
            "adt" => K::Adt(w.d()),
            "foreign" => K::Foreign(w.d()),
            "array" => K::Array,
            "slice" => K::Slice,
            "ptr" => K::Ptr(w.w() == "1"),
            "ref" => K::Ref(w.w() == "1"),
            "tup" => K::Tuple,
            "fnd" => K::FnDef(w.d()),
            "fnp" => {
                let s = w.w();
                let (h, n) = s.rsplit_once(':').unwrap();
                K::FnPtr(self.g.text(h), n.parse().unwrap())
            }
            "clo" => K::Closure(w.d()),
            "coc" => K::CoClosure(w.d()),
            "cor" => K::Coroutine(w.d()),
            "cow" => K::Witness(w.d()),
            "dyn" => K::Dyn,
            "dt" => {
                let (d, n) = dn(w);
                K::DynTrait(d, n)
            }
            "dp" => {
                let (d, n) = dn(w);
                K::DynProj(d, n)
            }
            "da" => K::DynAuto(dn(w).0),
            "proj" | "cproj" => K::Proj(w.d()),
            "opq" => K::Opaque(w.d()),
            "free" | "inh" => K::Free(w.d()),
            "cu" => K::Uneval(w.d()),
            "PT" | "PC" => K::Param(w.n() as u32),
            "V" => K::Var(w.n() as u32),
            "VI" => K::IntVar(w.n() as u32),
            "VF" => K::FloatVar(w.n() as u32),
            "VC" => K::ConstVar(w.n() as u32),
            "cv" => K::Value(self.g.text(w.w())),
            "pat" => K::Pat(self.g.text(w.w())),
            "ub" => K::Binder(w.n() as u16),
            "tb" => {
                w.w();
                K::Err
            }
            "err" | "cerr" => K::Err,
            "tr" => K::Trait(w.d()),
            "ntr" => K::NotTrait(w.d()),
            "pj" => K::Eq,
            "ro" => K::Outlives,
            "to" => K::TypeOutlives,
            "cht" => K::HasType,
            "wf" => K::Wf,
            "dync" => K::DynCompat(w.d()),
            "sub" => K::Sub,
            "coe" => K::Coerce,
            "ceq" => K::ConstEq,
            "amb" => K::Ambiguous,
            "for" => K::For(w.n() as u16),
            _ => {
                while w.0.next().is_some() {}
                K::Other
            }
        };
        let v = kids(w);
        self.g.mk(k, &v)
    }
    /// Reads one file: what it says about items goes into the world, the rest comes back.
    pub fn read(
        &mut self,
        path: &Path,
        mut other: impl FnMut(&mut World, &str, &mut dyn FnMut(&str) -> (D, T), &str),
    ) -> std::io::Result<()> {
        let text = std::fs::read_to_string(path)?;
        let mut tb = Tables { d: vec![D(0)], t: vec![self.erased] };
        for l in text.lines() {
            let mut it = l.split_ascii_whitespace();
            let what = it.next().unwrap_or("");
            match what {
                "D" => {
                    it.next();
                    let h = u128::from_str_radix(it.next().unwrap(), 16).unwrap();
                    let d = self.def(h, it.next().unwrap_or("?"));
                    tb.d.push(d);
                }
                "T" => {
                    it.next();
                    let tag = it.next().unwrap();
                    let mut w = Words(it, &tb);
                    let t = self.term(tag, &mut w);
                    tb.t.push(t);
                }
                "trait" | "assoc" | "adt" | "impl" | "opaque" | "fn" | "cor" | "coc" => {
                    self.item(what, &mut Words(it, &tb))
                }
                "env" => {
                    let mut w = Words(it, &tb);
                    let d = w.d();
                    let v = w.list();
                    if !self.item_envs.contains_key(&d) {
                        let v = v
                            .into_iter()
                            .filter(|&t| {
                                let k = self.g.node(t).k;
                                let k = if let K::For(_) = k {
                                    self.g.node(self.g.node(t).kids[0]).k
                                } else {
                                    k
                                };
                                matches!(k, K::Trait(_) | K::NotTrait(_) | K::Eq)
                            })
                            .collect();
                        let v = self.schs(v);
                        let e = self.envs.add(&self.g, v);
                        self.item_envs.insert(d, e);
                    }
                }
                "sees" => {
                    let name: Box<str> = path.file_stem().unwrap().to_str().unwrap().into();
                    let v: Vec<u32> = it.map(|h| self.krate(u64::from_str_radix(h, 16).unwrap())).collect();
                    if let (Some(&me), false) = (v.first(), &*name == "std") {
                        self.crate_names.insert(me, name.clone());
                    }
                    let mut b = vec![false; 4096];
                    for c in v {
                        b[c as usize] = true
                    }
                    self.sees.insert(name, b);
                }
                _ => {
                    let tb = &tb;
                    other(
                        self,
                        what,
                        &mut |s| {
                            let n: usize = s.parse().unwrap_or(0);
                            (tb.d.get(n).copied().unwrap_or_default(), tb.t.get(n).copied().unwrap_or(T(0)))
                        },
                        l,
                    )
                }
            }
        }
        Ok(())
    }
    fn item(&mut self, what: &str, w: &mut Words) {
        let d = w.d();
        let opt = |s: &World, w: &mut Words| {
            let n = w.n();
            if n == 0 {
                None
            } else {
                Some(s.sch(w.1.t[n]))
            }
        };
        match what {
            "trait" => {
                if self.traits.contains_key(&d) {
                    return;
                }
                let f = w.w();
                let l = w.w();
                if l != "-" {
                    self.lang.insert(l.into(), d);
                }
                let lang = match l {
                    "Sized" => Lang::Sized,
                    "MetaSized" => Lang::MetaSized,
                    "Copy" => Lang::Copy,
                    "Clone" | "TrivialClone" => Lang::Clone,
                    "Fn" => Lang::Fn(0),
                    "FnMut" => Lang::Fn(1),
                    "FnOnce" => Lang::Fn(2),
                    "AsyncFn" => Lang::AsyncFn(0),
                    "AsyncFnMut" => Lang::AsyncFn(1),
                    "AsyncFnOnce" => Lang::AsyncFn(2),
                    "AsyncFnKindHelper" => Lang::AsyncFnKindHelper,
                    "Future" => Lang::Future,
                    "Iterator" => Lang::Iterator,
                    "FusedIterator" => Lang::FusedIterator,
                    "AsyncIterator" => Lang::AsyncIterator,
                    "Coroutine" => Lang::Coroutine,
                    "DiscriminantKind" => Lang::Discriminant,
                    "PointeeTrait" => Lang::Pointee,
                    "Tuple" => Lang::Tuple,
                    "FnPtrTrait" => Lang::FnPtr,
                    "Destruct" => Lang::Destruct,
                    "Unsize" => Lang::Unsize,
                    "BikeshedGuaranteedNoDrop" => Lang::NoDrop,
                    "TransmuteTrait" => Lang::Transmute,
                    "Field" => Lang::Field,
                    "TryAsDyn" => Lang::TryAsDyn,
                    "Unpin" => Lang::Unpin,
                    _ => Lang::No,
                };
                let kinds = w.kinds();
                let supers = w.list();
                let clauses = w.list();
                let n = w.n();
                let items = (0..n).map(|_| w.d()).collect();
                let n = w.n();
                let names = (0..n).map(|_| w.w().into()).collect();
                let has = |c| f.contains(c);
                if lang == Lang::Sized {
                    self.envs.sized = Some(d)
                }
                let t = Trait {
                    auto: has('a'),
                    co: has('c'),
                    marker: has('m'),
                    implicit: has('i'),
                    fundamental: has('f'),
                    dyn_ok: has('d'),
                    alias: has('l'),
                    lang,
                    kinds,
                    supers: self.schs(supers),
                    clauses: self.schs(clauses),
                    items,
                    names,
                };
                self.traits.insert(d, t);
            }
            "assoc" => {
                if self.assocs.contains_key(&d) {
                    return;
                }
                let of = w.d();
                let is_type = w.w() == "1";
                let l = w.w();
                if l != "-" {
                    self.lang.insert(l.into(), d);
                }
                let lang = match l {
                    "FnOnceOutput" => LangTy::FnOnceOutput,
                    "FutureOutput" => LangTy::FutureOutput,
                    "CoroutineYield" => LangTy::Yield,
                    "CoroutineReturn" => LangTy::Return,
                    "Metadata" => LangTy::Metadata,
                    "Discriminant" => LangTy::Discriminant,
                    "-" => LangTy::No,
                    l if l.starts_with("Async") || l.starts_with("Call") => LangTy::AsyncOther,
                    _ => LangTy::No,
                };
                let kinds = w.kinds();
                let (a, b, c) = (w.list(), w.list(), w.list());
                let a = Assoc {
                    of,
                    lang,
                    is_type,
                    kinds,
                    bounds: self.schs(a),
                    others: self.schs(b),
                    own: self.schs(c),
                };
                self.assocs.insert(d, a);
            }
            "adt" => {
                if self.adts.contains_key(&d) {
                    return;
                }
                let f = w.w();
                let has = |c| f.contains(c);
                let kinds = w.kinds();
                let sized = [opt(self, w), opt(self, w)];
                let last = w.list().first().map(|&t| self.sch(t));
                let discr = {
                    let n = w.n();
                    if n == 0 {
                        None
                    } else {
                        Some(w.1.t[n])
                    }
                };
                let (fields, clauses) = (w.list(), w.list());
                let mut seen = FxHashSet::default();
                let fields = fields.into_iter().filter(|f| seen.insert(*f)).map(|f| self.sch(f)).collect();
                self.adts.insert(
                    d,
                    Adt {
                        phantom: has('p'),
                        is_struct: has('s'),
                        is_enum: has('e'),
                        fundamental: has('f'),
                        manual: has('m'),
                        unsafe_fields: has('x'),
                        kinds,
                        sized,
                        discr,
                        last,
                        fields,
                        clauses: self.schs(clauses),
                    },
                );
            }
            "impl" => {
                if self.impl_of.contains_key(&d) {
                    return;
                }
                let f = w.n();
                let kinds = w.kinds();
                let h = w.t();
                let head = self.sch(h);
                let n = w.n();
                let wider = (0..n).map(|_| w.d()).collect();
                let cl = w.list();
                let n = w.n();
                let values = (0..n)
                    .map(|_| {
                        let a = w.d();
                        let term = opt(self, w);
                        let fixed = w.w() == "1";
                        let from = w.d();
                        (a, Value { term, fixed, own: from == d })
                    })
                    .collect();
                let (of, neg) = match self.g.node(h).k {
                    K::Trait(t) => (t, false),
                    K::NotTrait(t) => (t, true),
                    k => panic!("{k:?}"),
                };
                let i = self.impls.len() as u32;
                let krate = self.defs[d.0 as usize].krate;
                self.impl_of.insert(d, i);
                let clauses = self.schs(cl);
                self.impls.push(Impl {
                    d,
                    krate,
                    of,
                    neg,
                    default: f & 1 != 0,
                    unsized_self: f & 2 != 0,
                    kinds,
                    head,
                    clauses,
                    wider,
                    values,
                });
                self.enter(i);
            }
            "opaque" => {
                if self.opaques.contains_key(&d) {
                    return;
                }
                w.w();
                let hidden = opt(self, w);
                let (a, b) = (w.list(), w.list());
                let c = w.list();
                let o = Opaque { hidden, bounds: self.schs(a), others: self.schs(b), clauses: self.schs(c) };
                self.opaques.insert(d, o);
            }
            "fn" => {
                if self.fns.contains_key(&d) {
                    return;
                }
                let callable = w.w() == "1";
                w.w();
                let s = w.t();
                let c = w.list();
                let f = FnItem { callable, sig: self.sch(s), clauses: self.schs(c) };
                self.fns.insert(d, f);
            }
            "coc" => {
                let c = w.d();
                self.cocs.insert(d, c);
            }
            _ => {
                let kind = w.w().into();
                let movable = w.w() == "1";
                w.w();
                let h = w.list();
                let c = Cor { kind, movable, hidden: h.into_iter().map(|t| self.sch(t)).collect() };
                self.cors.insert(d, c);
            }
        }
    }
    pub fn enter(&mut self, i: ImplId) {
        let im = &self.impls[i as usize];
        let ts = Terms::new(&self.g);
        let p = print(&ts, im.head.e, |t| t);
        let of = im.of;
        match head(&ts, ts.kid(im.head.e, 0)) {
            Some(h) => self.index.by.entry((of, h)).or_default().add(p, i),
            None => self.index.blanket.entry(of).add(p, i),
        }
        if !im.wider.is_empty() {
            self.index.special.insert(of);
        }
    }
    /// The name under which a crate's own view is kept.
    pub fn crate_name(&self, k: u32) -> Option<&str> {
        self.crate_names.get(&k).map(|s| &**s)
    }
    pub fn forget(&mut self) {
        for i in 0..self.g.len() {
            let n = self.g.node(T(i));
            n.marks.store(0, std::sync::atomic::Ordering::Relaxed);
            n.known.store(0, std::sync::atomic::Ordering::Relaxed)
        }
        self.known = std::array::from_fn(|i| crate::table::Known::new(i as u8))
    }
    /// How much there is before anything is asked, and back to that: for times of a first run.
    pub fn mark(&self) -> (u32, u32) {
        (self.g.len(), self.envs.len())
    }
    pub fn back(&mut self, m: (u32, u32)) {
        self.g.cut(m.0);
        self.envs.cut(m.1);
        self.forget()
    }
    /// The world of one small program: std and itself.
    pub fn read_one(dir: &Path, krate: &str) -> std::io::Result<World> {
        let mut w = World::new();
        for n in ["std", krate] {
            let p = dir.join(format!("{n}.world"));
            if p.exists() {
                w.read(&p, |_, _, _, _| {})?
            }
        }
        Ok(w)
    }
    pub fn read_all(dir: &Path) -> std::io::Result<World> {
        let mut w = World::new();
        let mut v: Vec<_> = std::fs::read_dir(dir)?
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "world"))
            .collect();
        v.sort_by_key(|p| (!p.ends_with("std.world"), p.clone()));
        let _ = w.traits.len();
        for p in v {
            w.read(&p, |_, _, _, _| {})?
        }
        Ok(w)
    }
    pub fn read_asked(&mut self, dir: &Path, krate: &str, from: &'static str) -> std::io::Result<Asked> {
        let mut a = Asked {
            krate: krate.into(),
            from,
            questions: vec![],
            own: FxHashMap::default(),
            bodies: vec![],
            uses: vec![],
            said: Default::default(),
            nanos: [0; 2],
        };
        self.read(&dir.join(format!("{krate}.{from}")), |_, what, look, l| {
            let mut w = l.split_ascii_whitespace().skip(1);
            let mut n = || w.next().unwrap_or("0");
            match what {
                "q" => {
                    let id = n().parse().unwrap();
                    let src = n().as_bytes()[0];
                    let env = look(n()).0;
                    n();
                    a.questions.push(Question { id, src, env, goal: look(n()).1 })
                }
                "play" => {
                    let env = look(n()).0;
                    let c: usize = n().parse().unwrap();
                    let own: Vec<D> = (0..c).map(|_| look(n()).0).collect();
                    a.own.insert(env, own.clone());
                    a.bodies.push(Body { env, own, events: vec![] })
                }
                "b" => {
                    let e = Event::Bind(look(n()).1, look(n()).1);
                    a.bodies.last_mut().unwrap().events.push(e)
                }
                "a" | "s" => {
                    let q = n().parse().unwrap();
                    let goal = look(n()).1;
                    let said = n().as_bytes()[0];
                    a.bodies
                        .last_mut()
                        .unwrap()
                        .events
                        .push(Event::Ask { q, goal, trial: what == "s", said })
                }
                "use" => a.uses.push(look(n()).1),
                _ => {}
            }
        })?;
        for (i, s) in ["old", "new"].iter().enumerate() {
            let (mut said, mut nanos) = (FxHashMap::default(), 0);
            let r = self.read(&dir.join(format!("{krate}.{from}.{s}")), |_, what, look, l| {
                let mut w = l.split_ascii_whitespace().skip(1);
                if what == "nanos" {
                    nanos = w.next().unwrap().parse().unwrap()
                }
                if what == "r" {
                    let id: u32 = w.next().unwrap().parse().unwrap();
                    let r = w.next().unwrap().as_bytes()[0];
                    let c = w.next().unwrap_or("-");
                    let by = if c.len() > 1 { Some(look(&c[1..]).0) } else { None };
                    let b = w.next().unwrap_or("0");
                    let binds = if b == "0" { None } else { Some(look(b).1) };
                    let (mut lives, mut rules) = (vec![], vec![]);
                    if w.next().is_some() {
                        let n: usize = w.next().unwrap().parse().unwrap();
                        for _ in 0..n {
                            let (a, b) = w.next().unwrap().split_once(':').unwrap();
                            lives.push((a.parse().unwrap(), look(b).1))
                        }
                        for x in w {
                            let p: Vec<&str> = x.split(':').collect();
                            rules.push((p[0].as_bytes()[0], look(p[1]).1, look(p[2]).1))
                        }
                    }
                    said.insert(id, Said { r, choice: c.as_bytes()[0], by, binds, lives, rules });
                }
            });
            if r.is_ok() {
                a.said[i] = said;
                a.nanos[i] = nanos
            }
        }
        Ok(a)
    }
}
