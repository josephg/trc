//! Types, lifetimes, constants and predicates are all terms: a head and children, interned.
//!
//! Terms without inference variables are global and shared by all threads. A term with a variable belongs to the body
//! that owns the variable: its number has the top bit set and means something only in that body's `Local`.
use crate::shared::Shared;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::hash::BuildHasher;
use std::sync::{
    atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering::*},
    Mutex, OnceLock,
};

/// An item, numbered over the whole project.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct D(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct T(pub u32);
const LOCAL: u32 = 1 << 31;
impl T {
    /// no term
    pub const NONE: T = T(u32::MAX);
    pub fn is_local(self) -> bool {
        self.0 & LOCAL != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum K {
    // lifetimes
    /// "Some lifetime": in a shape, every free one.
    Erased,
    Static,
    Named(u32),
    LVar(u32),
    /// Bound by the n-th binder outwards.
    Bound(u16, u16),
    /// A lifetime that `for` has made a constant.
    Place(u32),
    // types; `Param` and `Var` are constants as well
    Prim(u8),
    Adt(D),
    Foreign(D),
    Array,
    Slice,
    Ref(bool),
    Ptr(bool),
    Tuple,
    FnPtr(u32, u16),
    FnDef(D),
    Closure(D),
    CoClosure(D),
    Coroutine(D),
    Witness(D),
    Dyn,
    DynTrait(D, u16),
    DynProj(D, u16),
    DynAuto(D),
    Proj(D),
    Opaque(D),
    Free(D),
    Param(u32),
    Pat(u32),
    Binder(u16),
    Err,
    Var(u32),
    IntVar(u32),
    FloatVar(u32),
    ConstVar(u32),
    /// The n-th variable of a goal that is remembered within one body, and its kind.
    Slot(u8, u32),
    /// A constant's value, by its text; the child is its type.
    Value(u32),
    Uneval(D),
    // predicates
    Trait(D),
    NotTrait(D),
    Eq,
    Outlives,
    TypeOutlives,
    HasType,
    Wf,
    DynCompat(D),
    Sub,
    Coerce,
    ConstEq,
    Ambiguous,
    For(u16),
    Other,
}
pub const PRIMS: [&str; 20] = [
    "bool", "char", "str", "!", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
    "f16", "f32", "f64", "f128",
];
pub mod prim {
    pub const STR: u8 = 2;
    pub const NEVER: u8 = 3;
    pub const I8: u8 = 4;
    pub const I16: u8 = 5;
    pub const I32: u8 = 6;
    pub const U8: u8 = 10;
    pub const USIZE: u8 = 15;
}

pub mod flag {
    pub const VAR: u16 = 1;
    pub const PARAM: u16 = 2;
    pub const ALIAS: u16 = 4;
    pub const OPAQUE: u16 = 8;
    pub const PLACE: u16 = 16;
    pub const REGION: u16 = 32;
    pub const NAMED: u16 = 64;
    pub const ERR: u16 = 128;
    pub const LVAR: u16 = 256;
    pub const SLOT: u16 = 512;
}
use flag::*;

/// The parameters that something mentions, one bit for each; all from the 64th on share one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Params(u64);
impl Params {
    pub fn one(i: u32) -> Self {
        Params(1 << i.min(63))
    }
    pub fn and(self, o: Self) -> Self {
        Params(self.0 | o.0)
    }
    pub fn meets(self, o: Self) -> bool {
        self.0 & o.0 != 0
    }
    pub fn within(self, o: Self) -> bool {
        self.0 & !o.0 == 0
    }
    /// With the `i`-th, unless it shares its bit with others.
    pub fn with_single(self, i: u32) -> Self {
        if i < 63 {
            self.and(Self::one(i))
        } else {
            self
        }
    }
}

/// The children of a term; up to five stand in the term itself, so that it fits a cache line together with the lock of
/// its place in the table.
#[derive(Clone, Debug)]
pub enum Kids {
    Few(u8, [T; 5]),
    Many(Box<[T]>),
}
impl From<&[T]> for Kids {
    fn from(v: &[T]) -> Self {
        if v.len() > 5 {
            return Kids::Many(v.into());
        }
        let mut few = [T(0); 5];
        few[..v.len()].copy_from_slice(v);
        Kids::Few(v.len() as u8, few)
    }
}
impl std::ops::Deref for Kids {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        match self {
            Kids::Few(n, few) => &few[..*n as usize],
            Kids::Many(v) => v,
        }
    }
}

/// With the lock around it one cache line.
#[derive(Debug)]
pub struct Node {
    pub k: K,
    pub kids: Kids,
    pub params: Params,
    pub flags: u16,
    /// how many binders outside of it it refers to
    pub outer: u8,
    /// see `marks.rs`
    pub marks: AtomicU8,
    /// for a goal: where its answer is, see `Known`; for any other type: `reference`; for a term with variables:
    /// `resolved`
    pub known: AtomicU64,
}

/// Entries never move, readers take no lock. All chunks have one size: with chunks that double, the entry that opens a
/// new one waits for the making of as many as there are already, which is milliseconds in a large project.
pub struct Arena<X> {
    chunks: Box<[OnceLock<Box<[OnceLock<X>]>>]>,
    len: AtomicU32,
}
impl<X> Arena<X> {
    const CHUNK: usize = 1 << 12;
    /// Room for 67 million.
    const CHUNKS: usize = 1 << 14;
    pub fn new() -> Self {
        Arena {
            chunks: (0..Self::CHUNKS).map(|_| OnceLock::new()).collect(),
            len: AtomicU32::new(0),
        }
    }
    #[inline]
    fn at(i: u32) -> (usize, usize) {
        (i as usize / Self::CHUNK, i as usize % Self::CHUNK)
    }
    pub fn push(&self, x: X) -> u32 {
        let i = self.len.fetch_add(1, Relaxed);
        let (c, o) = Self::at(i);
        let ch = self.chunks[c].get_or_init(|| (0..Self::CHUNK).map(|_| OnceLock::new()).collect());
        if ch[o].set(x).is_err() {
            unreachable!()
        }
        i
    }
    #[inline]
    pub fn get(&self, i: u32) -> &X {
        let (c, o) = Self::at(i);
        self.chunks[c]
            .get()
            .and_then(|c| c[o].get())
            .expect("an entry that was handed out")
    }
    pub fn get_mut(&mut self, i: u32) -> Option<&mut X> {
        let (c, o) = Self::at(i);
        self.chunks[c].get_mut()?[o].get_mut()
    }
    pub fn len(&self) -> u32 {
        self.len.load(Relaxed)
    }
    /// Forgets everything from the `n`-th entry on.
    pub fn cut(&mut self, n: u32) {
        for i in n..self.len() {
            let (c, o) = Self::at(i);
            if let Some(ch) = self.chunks[c].get_mut() {
                ch[o].take();
            }
        }
        *self.len.get_mut() = n;
    }
}

const _: () = assert!(size_of::<OnceLock<Node>>() == 64);
type Ids = hashbrown::HashTable<u32>;
pub struct Global {
    nodes: Arena<Node>,
    ids: Shared,
    pub texts: Mutex<(FxHashMap<Box<str>, u32>, Vec<Box<str>>)>,
}
fn hash(k: K, kids: &[T]) -> u64 {
    FxBuildHasher.hash_one((k, kids))
}
impl Global {
    pub fn new() -> Self {
        Global { nodes: Arena::new(), ids: Shared::new(), texts: Mutex::default() }
    }
    #[inline]
    pub fn node(&self, t: T) -> &Node {
        self.nodes.get(t.0)
    }
    pub fn len(&self) -> u32 {
        self.nodes.len()
    }
    pub fn mk(&self, k: K, kids: &[T]) -> T {
        let h = hash(k, kids);
        let same = |i| {
            let n = self.nodes.get(i);
            n.k == k && *n.kids == *kids
        };
        T(self
            .ids
            .find(h, same)
            .unwrap_or_else(|| self.ids.enter(h, same, || self.nodes.push(node(k, kids, |t| self.node(t)))).0))
    }
    /// Forgets all terms from the `n`-th on, as if they had never been made.
    pub fn cut(&mut self, n: u32) {
        self.ids.retain(|i| i < n);
        self.nodes.cut(n)
    }
    pub fn text(&self, s: &str) -> u32 {
        let mut t = self.texts.lock().unwrap();
        if let Some(&n) = t.0.get(s) {
            return n;
        }
        let n = t.1.len() as u32;
        t.1.push(s.into());
        t.0.insert(s.into(), n);
        n
    }
}
fn node<'a>(k: K, kids: &[T], get: impl Fn(T) -> &'a Node) -> Node {
    let (mut flags, mut outer, mut params) = (0, 0u8, Params::default());
    for &c in kids {
        let n = get(c);
        flags |= n.flags;
        outer = outer.max(n.outer);
        params = params.and(n.params)
    }
    match k {
        K::Var(_) | K::IntVar(_) | K::FloatVar(_) | K::ConstVar(_) => flags |= VAR,
        K::Param(i) => {
            flags |= PARAM;
            params = Params::one(i)
        }
        K::Proj(_) => flags |= ALIAS,
        K::Opaque(_) => flags |= OPAQUE,
        K::Place(_) => flags |= PLACE,
        K::Named(_) => flags |= NAMED | REGION,
        K::Erased | K::Static => flags |= REGION,
        K::LVar(_) => flags |= REGION | LVAR,
        K::Bound(d, _) => outer = d as u8 + 1,
        K::Err => flags |= ERR,
        K::Slot(..) => flags |= SLOT,
        K::FnPtr(..) | K::FnDef(_) | K::DynTrait(..) | K::DynProj(..) | K::DynAuto(_) | K::Binder(_) | K::For(_) => {
            outer = outer.saturating_sub(1)
        }
        _ => {}
    }
    Node {
        k,
        kids: kids.into(),
        params,
        flags,
        outer,
        marks: AtomicU8::new(0),
        known: AtomicU64::new(0),
    }
}
/// Whether the children stand inside a binder of this node.
pub fn binds(k: K) -> bool {
    matches!(
        k,
        K::FnPtr(..) | K::FnDef(_) | K::DynTrait(..) | K::DynProj(..) | K::DynAuto(_) | K::Binder(_) | K::For(_)
    )
}

/// The terms of one body that mention its variables.
#[derive(Default)]
pub struct Local {
    nodes: Vec<Node>,
    ids: Ids,
}
impl Local {
    pub fn clear(&mut self) {
        self.nodes.clear();
        if self.ids.capacity() > 8000 {
            self.ids = Ids::default()
        } else {
            self.ids.clear()
        }
    }
}
/// Access to both kinds of terms.
pub struct Terms<'w> {
    pub g: &'w Global,
    pub l: Local,
}
impl<'w> Terms<'w> {
    pub fn new(g: &'w Global) -> Self {
        Terms { g, l: Local::default() }
    }
    #[inline]
    pub fn node(&self, t: T) -> &Node {
        if t.is_local() {
            &self.l.nodes[(t.0 & !LOCAL) as usize]
        } else {
            self.g.node(t)
        }
    }
    /// How many terms the body has of its own.
    pub fn own_len(&self) -> u64 {
        self.l.nodes.len() as u64
    }
    #[inline]
    pub fn k(&self, t: T) -> K {
        self.node(t).k
    }
    #[inline]
    pub fn kids(&self, t: T) -> &[T] {
        &self.node(t).kids
    }
    #[inline]
    pub fn kid(&self, t: T, i: usize) -> T {
        self.node(t).kids[i]
    }
    #[inline]
    pub fn has(&self, t: T, f: u16) -> bool {
        self.node(t).flags & f != 0
    }
    /// For a term with variables: what it was with all bindings put in, and how many bindings there had been then.
    pub fn resolved(&self, t: T) -> (u32, T) {
        if !t.is_local() {
            return (0, t);
        }
        let note = self.node(t).known.load(Relaxed);
        ((note >> 32) as u32, T(note as u32))
    }
    pub fn set_resolved(&self, t: T, bindings: u32, to: T) {
        if t.is_local() {
            self.node(t).known.store((bindings as u64) << 32 | to.0 as u64, Relaxed)
        }
    }
    /// A term of the body without children, which only the caller will find again.
    pub fn own(&mut self, k: K) -> T {
        let n = node(k, &[], |t| self.node(t));
        self.l.nodes.push(n);
        T(self.l.nodes.len() as u32 - 1 | LOCAL)
    }
    /// `&to` or `&mut to`, with any lifetime. Asked for so often that a type of the project keeps both, where a goal
    /// has its answer.
    pub fn reference(&mut self, mutable: bool, erased: T, to: T) -> T {
        // (an associated type is a type and a goal: its answer goes first)
        if to.is_local() || matches!(self.k(to), K::Proj(_)) {
            return self.mk(K::Ref(mutable), &[erased, to]);
        }
        let known = &self.g.node(to).known;
        let shift = if mutable { 32 } else { 0 };
        let there = (known.load(Relaxed) >> shift) as u32;
        if there != 0 {
            return T(there);
        }
        // no reference is the very first term, so 0 is none
        let t = self.g.mk(K::Ref(mutable), &[erased, to]);
        known.fetch_or((t.0 as u64) << shift, Relaxed);
        t
    }
    pub fn mk(&mut self, k: K, kids: &[T]) -> T {
        debug_assert!(
            !matches!(k, K::Var(_) | K::IntVar(_) | K::FloatVar(_) | K::ConstVar(_) | K::Slot(..)),
            "made by number"
        );
        if !matches!(k, K::LVar(_)) && !kids.iter().any(|t| t.is_local()) {
            return self.g.mk(k, kids);
        }
        let h = hash(k, kids);
        let nodes = &self.l.nodes;
        if let Some(&i) = self.l.ids.find(h, |&i| {
            let n = &nodes[i as usize];
            n.k == k && *n.kids == *kids
        }) {
            return T(i | LOCAL);
        }
        let i = nodes.len() as u32;
        let n = node(k, kids, |t| self.node(t));
        self.l.nodes.push(n);
        let nodes = &self.l.nodes;
        self.l.ids.insert_unique(h, i, |&i| {
            let n = &nodes[i as usize];
            hash(n.k, &n.kids)
        });
        T(i | LOCAL)
    }
    /// Rebuilds `t` where `f` has something to say; `f` gets the number of binders passed and says `None` to look
    /// inside. Equal parts are one node, and a type may hold the same part twice at every level: so each part is done
    /// once.
    pub fn map(&mut self, t: T, depth: u16, f: &mut impl FnMut(&mut Self, T, u16) -> Option<T>) -> T {
        self.map_in(t, depth, f, &mut (0, FxHashMap::default()))
    }
    fn map_in(
        &mut self,
        t: T,
        depth: u16,
        f: &mut impl FnMut(&mut Self, T, u16) -> Option<T>,
        done: &mut (u32, FxHashMap<(T, u16), T>),
    ) -> T {
        done.0 += 1;
        let many = done.0 > 64;
        if many && let Some(&r) = done.1.get(&(t, depth)) {
            return r;
        }
        if let Some(r) = f(self, t, depth) {
            return r;
        }
        let n = self.node(t);
        if n.kids.is_empty() {
            return t;
        }
        let d = depth + binds(n.k) as u16;
        let r = self.map_kids(t, |s, c| s.map_in(c, d, f, done));
        if many {
            done.1.insert((t, depth), r);
        }
        r
    }
    /// `t` with other children.
    fn map_kids(&mut self, t: T, mut f: impl FnMut(&mut Self, T) -> T) -> T {
        let n = self.node(t);
        let k = n.k;
        let len = n.kids.len();
        let (mut few, mut many) = ([T(0); 7], vec![]);
        let new = if len > 7 {
            many.resize(len, T(0));
            &mut many[..]
        } else {
            &mut few[..len]
        };
        let mut same = true;
        for (i, new) in new.iter_mut().enumerate() {
            let c = self.kid(t, i);
            *new = f(self, c);
            same &= *new == c
        }
        if same {
            t
        } else {
            self.mk(k, new)
        }
    }
    /// The same for an `f` that says something else at every place, such as a new lifetime.
    pub fn map_each(&mut self, t: T, f: &mut impl FnMut(&mut Self, T) -> Option<T>) -> T {
        if let Some(r) = f(self, t) {
            return r;
        }
        self.map_kids(t, |s, c| s.map_each(c, f))
    }
    pub fn erase(&mut self, t: T) -> T {
        self.map(t, 0, &mut |s, t, _| {
            if !s.has(t, REGION) {
                Some(t)
            } else if matches!(s.k(t), K::Named(_) | K::Static | K::LVar(_)) {
                Some(s.g.mk(K::Erased, &[]))
            } else {
                None
            }
        })
    }
    /// Every part once; `f` says whether to look inside.
    pub fn visit(&self, t: T, f: &mut impl FnMut(T) -> bool) {
        self.visit_in(t, f, &mut (0, FxHashSet::default()))
    }
    fn visit_in(&self, t: T, f: &mut impl FnMut(T) -> bool, seen: &mut (u32, FxHashSet<T>)) {
        seen.0 += 1;
        if seen.0 > 64 && !seen.1.insert(t) {
            return;
        }
        if f(t) {
            for &c in self.kids(t) {
                self.visit_in(c, f, seen)
            }
        }
    }
    /// Every place, in order.
    pub fn visit_each(&self, t: T, f: &mut impl FnMut(T) -> bool) {
        if f(t) {
            for &c in self.kids(t) {
                self.visit_each(c, f)
            }
        }
    }
    /// Puts constants or holes in the place of the lifetimes that the outermost binder of `t` binds.
    pub fn open(&mut self, body: T, with: &[T]) -> T {
        self.map(body, 0, &mut |s, t, d| {
            let n = s.node(t);
            if n.outer as u16 <= d {
                return Some(t);
            }
            match n.k {
                K::Bound(b, i) if b == d => Some(with[i as usize]),
                _ => None,
            }
        })
    }
    pub fn show(&self, t: T, names: &dyn Fn(D) -> String) -> String {
        let n = self.node(t);
        let kids = |from: usize| n.kids[from..].iter().map(|&t| self.show(t, names)).collect::<Vec<_>>();
        let short = |d: D| {
            let s = names(d);
            s.rsplit("::").next().unwrap().to_string()
        };
        let app = |d: D, k: Vec<String>| {
            if k.is_empty() {
                short(d)
            } else {
                format!("{}<{}>", short(d), k.join(", "))
            }
        };
        match n.k {
            K::Erased => "'_".into(),
            K::Static => "'static".into(),
            K::Named(i) => format!("'r{i}"),
            K::LVar(i) => format!("'?{i}"),
            K::Bound(d, i) => format!("'^{d}.{i}"),
            K::Place(i) => format!("'!{i}"),
            K::Prim(p) => PRIMS[p as usize].into(),
            K::Adt(d)
            | K::Closure(d)
            | K::Coroutine(d)
            | K::CoClosure(d)
            | K::Witness(d)
            | K::FnDef(d)
            | K::Foreign(d) => app(d, kids(0)),
            K::Array => format!("[{}; {}]", self.show(n.kids[0], names), self.show(n.kids[1], names)),
            K::Slice => format!("[{}]", kids(0)[0]),
            K::Ref(m) => format!(
                "&{} {}{}",
                self.show(n.kids[0], names),
                if m { "mut " } else { "" },
                self.show(n.kids[1], names)
            ),
            K::Ptr(m) => format!("*{} {}", if m { "mut" } else { "const" }, kids(0)[0]),
            K::Tuple => format!("({})", kids(0).join(", ")),
            K::FnPtr(..) => {
                let k = kids(0);
                format!("fn({}) -> {}", k[..k.len() - 1].join(", "), k[k.len() - 1])
            }
            K::Dyn => format!("dyn {}", kids(1).join(" + ")),
            K::DynTrait(d, _) => app(d, kids(0)),
            K::DynProj(d, _) => {
                let k = kids(0);
                format!("{}<{}> == {}", short(d), k[..k.len() - 1].join(", "), k[k.len() - 1])
            }
            K::DynAuto(d) => short(d),
            K::Proj(d) => {
                let k = kids(0);
                format!(
                    "<{} as _<{}>>::{}",
                    k.first().cloned().unwrap_or_default(),
                    k.get(1..).unwrap_or(&[]).join(", "),
                    short(d)
                )
            }
            K::Opaque(d) => format!("impl {}", app(d, kids(0))),
            K::Param(i) => format!("P{i}"),
            K::Var(i) => format!("?{i}"),
            K::IntVar(i) => format!("?int{i}"),
            K::FloatVar(i) => format!("?float{i}"),
            K::ConstVar(i) => format!("?const{i}"),
            K::Value(v) => self.g.texts.lock().unwrap().1[v as usize].split('/').next().unwrap().into(),
            K::Trait(d) | K::NotTrait(d) => {
                let k = kids(0);
                format!("{}: {}{}", k[0], if matches!(n.k, K::NotTrait(_)) { "!" } else { "" }, app(d, k[1..].to_vec()))
            }
            K::Eq => format!("{} == {}", kids(0)[0], kids(0)[1]),
            K::For(_) => format!("for<..> {}", kids(0)[0]),
            K::Wf => format!("wf {}", kids(0)[0]),
            k => format!("{k:?}({})", kids(0).join(", ")),
        }
    }
}
