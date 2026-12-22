//! The global plan: modules, types, signatures, consts and imports. Fixed before any body is generated.

use crate::ast::{leak, S};
use crate::names;
use crate::real;
use crate::rng::Rng;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum P {
    I8, I16, I32, I64, Isize, U8, U16, U32, U64, Usize, Bool, Char,
}
use P::*;

/// Bits of a pointer on the target (`--ptr32`).
pub static PTR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(64);
impl P {
    pub fn name(self) -> S {
        match self {
            I8 => "i8", I16 => "i16", I32 => "i32", I64 => "i64", Isize => "isize",
            U8 => "u8", U16 => "u16", U32 => "u32", U64 => "u64", Usize => "usize",
            Bool => "bool", Char => "char",
        }
    }
    pub fn is_int(self) -> bool {
        !matches!(self, Bool | Char)
    }
    pub fn signed(self) -> bool {
        matches!(self, I8 | I16 | I32 | I64 | Isize)
    }
    pub fn bits(self) -> u32 {
        match self {
            I8 | U8 | Bool => 8,
            I16 | U16 => 16,
            I32 | U32 | Char => 32,
            Isize | Usize => PTR.load(std::sync::atomic::Ordering::Relaxed),
            _ => 64,
        }
    }
    pub fn full(self) -> Iv {
        let b = self.bits();
        if self.signed() { Iv(-(1i128 << (b - 1)), (1i128 << (b - 1)) - 1) } else { Iv(0, (1i128 << b) - 1) }
    }
    /// The interval every field, parameter, constant and result of this type is kept in. Bounding most types
    /// makes ordinary checked arithmetic provably safe.
    pub fn inv(self) -> Iv {
        match self {
            U8 | U16 | U64 | I8 => self.full(),
            U32 => Iv(0, 65535),
            Usize => Iv(0, 4095),
            I16 => Iv(-1000, 1000),
            I32 | Isize => Iv(-30000, 30000),
            I64 => Iv(-1_000_000_000, 1_000_000_000),
            Bool | Char => Iv(0, 1),
        }
    }
}

/// Inclusive integer interval.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Iv(pub i128, pub i128);
impl Iv {
    pub fn within(self, o: Iv) -> bool {
        self.0 >= o.0 && self.1 <= o.1
    }
    pub fn join(self, o: Iv) -> Iv {
        Iv(self.0.min(o.0), self.1.max(o.1))
    }
}

pub type AdtId = u32;
pub type FnId = u32;
pub type ModId = u32;
pub type ConstId = u32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ty {
    P(P),
    Unit,
    Adt(AdtId),
    Str,
    Ref(&'static Ty),
    Mut(&'static Ty),
    Slice(&'static Ty),
    SliceMut(&'static Ty),
    Arr(&'static Ty, u32),
    Tup(&'static [Ty]),
    /// `*const T`: always null or the address of the first element of a static table of 64.
    Ptr(&'static Ty),
}
pub fn lt(t: Ty) -> &'static Ty {
    Box::leak(Box::new(t))
}
impl Ty {
    pub fn is_ref(self) -> bool {
        matches!(self, Ty::Str | Ty::Ref(_) | Ty::Mut(_) | Ty::Slice(_) | Ty::SliceMut(_))
    }
    /// Strips one reference.
    pub fn peel(self) -> Ty {
        match self {
            Ty::Ref(t) | Ty::Mut(t) => *t,
            t => t,
        }
    }
}

pub struct Field {
    pub name: S,
    pub ty: Ty,
    pub private: bool,
}
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Shape {
    Unit,
    Tuple,
    Named,
}
pub struct Variant {
    pub name: S,
    pub shape: Shape,
    pub fields: Vec<Field>,
    pub disc: Option<i64>,
}
pub struct Adt {
    pub name: S,
    pub module: ModId,
    pub is_enum: bool,
    /// Structs have exactly one variant.
    pub variants: Vec<Variant>,
    /// Has a lifetime parameter `'a`.
    pub lifetime: bool,
    pub size: u32,
    pub methods: Vec<FnId>,
    pub ctor: FnId,
    pub consts: Vec<ConstId>,
    pub g: real::Gx,
}
impl Adt {
    pub fn fields(&self) -> &[Field] {
        if self.is_enum { &[] } else { &self.variants[0].fields }
    }
    pub fn all_unit(&self) -> bool {
        self.is_enum && self.variants.iter().all(|v| v.shape == Shape::Unit)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Recv {
    None,
    Ref,
    Mut,
    Val,
}
pub struct Param {
    pub name: S,
    pub ty: Ty,
}
pub struct Func {
    pub name: S,
    pub module: ModId,
    pub of: Option<AdtId>,
    pub recv: Recv,
    pub params: Vec<Param>,
    pub ret: Ty,
    pub level: u8,
    /// Target size in code lines.
    pub lines: u32,
    pub vis: S,
    pub ctor: bool,
    /// Reference parameters and result share an explicit `'a`.
    pub tick_a: bool,
    pub unsafe_: bool,
    pub x: real::Fx,
}
pub struct Const {
    pub name: S,
    pub module: ModId,
    pub of: Option<AdtId>,
    pub ty: Ty,
    pub vis: S,
    pub is_static: bool,
    pub is_mut: bool,
    /// Element or value interval, if integers are involved.
    pub iv: Iv,
    pub init: S,
}
pub struct Alias {
    pub name: S,
    pub ty: Ty,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Adt(AdtId),
    Fn(FnId),
    Const(ConstId),
    Mod(ModId),
    Trait(real::TraitId),
    Variant(AdtId, u16),
    /// Items of the crate root support code.
    Support(S),
}

pub struct ImplBlock {
    pub adt: AdtId,
    pub consts: Vec<ConstId>,
    pub fns: Vec<FnId>,
}
#[derive(Default)]
pub struct Mod {
    pub name: S,
    pub path: S,
    pub parent: Option<ModId>,
    pub children: Vec<ModId>,
    pub lines: u32,
    pub adts: Vec<AdtId>,
    pub free: Vec<FnId>,
    pub consts: Vec<ConstId>,
    /// Imported ones.
    pub consts_ext: Vec<ConstId>,
    pub aliases: Vec<Alias>,
    pub impls: Vec<ImplBlock>,
    /// Printed `use` declarations.
    pub uses: Vec<S>,
    /// Shortest path of every item reachable without a `crate::` path.
    pub scope: HashMap<Item, S>,
    pub adts_near: Vec<AdtId>,
    /// Associated and free fns callable by path: own, then imported.
    pub calls_own: Vec<FnId>,
    pub calls_ext: Vec<FnId>,
    /// Only in profile `real`.
    pub traits: Vec<real::TraitId>,
    pub timpls: Vec<real::TraitImpl>,
    pub error: AdtId,
}

#[derive(Clone)]
pub struct Cfg {
    pub seed: u64,
    pub lines: usize,
    pub profile: S,
    /// Profile `real`: factor on the instances per generic item; 0 gives each a single one.
    pub instances: f64,
    /// Profile `real`: mix in closures.
    pub closures: bool,
    /// Profile `real`: mix in owning types.
    pub drops: bool,
    /// Profile `real`: mix in macros.
    pub macros: bool,
    /// Profile `real`: mix in floats, 128-bit integers, methods of integers, atomics.
    pub numbers: bool,
}
impl Cfg {
    pub fn extras(&self) -> bool {
        self.closures || self.drops || self.macros || self.numbers
    }
}

pub struct World {
    pub cfg: Cfg,
    pub mods: Vec<Mod>,
    pub adts: Vec<Adt>,
    pub fns: Vec<Func>,
    pub consts: Vec<Const>,
    pub vocab: Vec<S>,
    pub r: real::Plan,
}

const FN_LINES: &[(f64, f64)] = &[
    (0.0, 1.0), (0.015, 3.0), (0.25, 3.0), (0.5, 6.0), (0.75, 11.0), (0.9, 24.0), (0.95, 38.0), (0.99, 88.0), (0.999, 287.0), (1.0, 1000.0),
];
const MOD_LINES: &[(f64, f64)] = &[
    (0.0, 10.0), (0.1, 21.0), (0.25, 58.0), (0.5, 141.0), (0.75, 326.0), (0.9, 710.0), (0.95, 1039.0), (0.99, 2046.0), (0.999, 4000.0), (1.0, 4000.0),
];
const FIELDS: &[(f64, f64)] = &[
    (0.0, 1.0), (0.3, 1.0), (0.5, 2.0), (0.75, 3.3), (0.9, 6.0), (0.95, 9.0), (0.99, 19.0), (0.999, 37.0), (1.0, 60.0),
];
const VARIANTS: &[(f64, f64)] = &[
    (0.0, 2.0), (0.27, 2.0), (0.5, 3.4), (0.75, 5.2), (0.9, 10.0), (0.95, 16.0), (0.99, 39.0), (0.999, 105.0), (1.0, 135.0),
];

const SCALARS: &[P] = &[
    U32, U32, U32, U32, U32, U32, Usize, Usize, Usize, Usize, Usize, Usize, Bool, Bool, Bool, Bool, Bool, U8, U8, U64, U64, I32, I32,
    U16, Char, I64, I8, I16, Isize,
];

impl World {
    pub fn adt(&self, a: AdtId) -> &Adt {
        &self.adts[a as usize]
    }
    pub fn func(&self, f: FnId) -> &Func {
        &self.fns[f as usize]
    }
    pub fn konst(&self, c: ConstId) -> &Const {
        &self.consts[c as usize]
    }
    pub fn size(&self, t: Ty) -> u32 {
        match t {
            Ty::P(p) => p.bits() / 8,
            Ty::Unit => 0,
            Ty::Adt(a) => self.adt(a).size,
            Ty::Ref(_) | Ty::Mut(_) | Ty::Ptr(_) => 8,
            Ty::Str | Ty::Slice(_) | Ty::SliceMut(_) => 16,
            Ty::Arr(t, n) => self.size(*t) * n,
            Ty::Tup(v) => v.iter().map(|&t| self.size(t)).sum(),
        }
    }
    /// Whether the type contains references.
    pub fn has_lt(&self, t: Ty) -> bool {
        match t {
            Ty::P(_) | Ty::Unit | Ty::Ptr(_) => false,
            Ty::Adt(a) => self.adt(a).lifetime,
            Ty::Arr(t, _) => self.has_lt(*t),
            Ty::Tup(v) => v.iter().any(|&t| self.has_lt(t)),
            _ => true,
        }
    }

    pub fn plan(cfg: Cfg) -> World {
        let mut rng = Rng::stream(cfg.seed, 1);
        let kloc = cfg.lines as f64 / 1000.0;
        let vocab = names::vocabulary(&mut rng, (kloc * 45.0) as usize + 60);
        let mut w = World { mods: vec![], adts: vec![], fns: vec![], consts: vec![], vocab, cfg, r: Default::default() };
        let real = w.real();
        w.modules(&mut rng);
        if real {
            w.real_prelude();
        }
        w.type_shells(&mut rng);
        if real {
            w.real_shells(&mut rng);
        }
        w.imports_types(&mut rng);
        w.fill_types(&mut rng);
        if real {
            w.real_views(&mut rng);
        }
        w.constants(&mut rng);
        w.functions(&mut rng);
        w.imports_values(&mut rng);
        w
    }

    fn modules(&mut self, rng: &mut Rng) {
        // Module 0 is the crate root, which holds only support code and `main`.
        self.mods.push(Mod { name: "", path: "crate", ..Default::default() });
        let mut sizes = vec![];
        let budget = (self.cfg.lines as f64 - 60.0).max(40.0);
        if self.cfg.profile == "one_module" {
            sizes.push(budget);
        } else {
            let mut left = budget;
            while left > 0.0 {
                let mut n = (rng.quantile(MOD_LINES) * 0.88).round().max(10.0);
                // Small programs should not be one giant module.
                n = n.min((budget / 4.0).max(60.0));
                if n > left {
                    n = left.max(10.0);
                }
                sizes.push(n);
                left -= n;
            }
        }
        let n = sizes.len();
        let mut names: Vec<HashSet<S>> = vec![HashSet::new()];
        let roots = 8.min(n);
        for (i, &lines) in sizes.iter().enumerate() {
            let id = i as u32 + 1;
            // Breadth-first with a fan-out of about 8, somewhat irregular.
            let parent = if i < roots { 0 } else { ((i - roots) / 8 + 1).saturating_sub(rng.below(3)).max(1) };
            let name = loop {
                let s = names::mod_name(rng);
                if !names[parent].contains(s.as_str()) {
                    break leak(s);
                }
            };
            names[parent].insert(name);
            names.push(HashSet::new());
            let path = leak(format!("{}::{name}", self.mods[parent].path));
            self.mods[parent].children.push(id);
            self.mods.push(Mod { name, path, parent: Some(parent as u32), lines: lines as u32, ..Default::default() });
        }
    }

    /// Turns a rate per kLOC into a count for `lines`, rounding randomly.
    pub(crate) fn count(rng: &mut Rng, per_kloc: f64, lines: u32) -> usize {
        let x = per_kloc * lines as f64 / 1000.0;
        x as usize + (rng.f() < x.fract()) as usize
    }

    pub(crate) fn fresh(taken: &mut HashSet<S>, mut f: impl FnMut() -> String) -> S {
        for i in 0.. {
            let mut s = f();
            if i > 8 {
                s += &format!("{}", i);
            }
            if !taken.contains(s.as_str()) {
                let s = leak(s);
                taken.insert(s);
                return s;
            }
        }
        unreachable!()
    }

    fn type_shells(&mut self, rng: &mut Rng) {
        let mul = if self.cfg.profile == "types" { 5.0 } else { 1.0 };
        for m in 1..self.mods.len() {
            let lines = self.mods[m].lines;
            let (ns, ne) = (Self::count(rng, 7.0 * mul, lines), Self::count(rng, 2.1 * mul, lines));
            let mut kinds: Vec<bool> = (0..ns + ne).map(|i| i >= ns).collect();
            for i in (1..kinds.len()).rev() {
                kinds.swap(i, rng.below(i + 1));
            }
            let mut taken: HashSet<S> = HashSet::new();
            for is_enum in kinds {
                let name = Self::fresh(&mut taken, || names::type_name(rng));
                let id = self.adts.len() as u32;
                self.adts.push(Adt {
                    name, module: m as u32, is_enum, variants: vec![], lifetime: false, size: 0, methods: vec![],
                    ctor: 0, consts: vec![], g: Default::default(),
                });
                self.mods[m].adts.push(id);
                self.mods[m].scope.insert(Item::Adt(id), name);
            }
        }
    }

    fn is_ancestor_or_self(&self, a: ModId, mut m: ModId) -> bool {
        loop {
            if a == m {
                return true;
            }
            match self.mods[m as usize].parent {
                Some(p) => m = p,
                None => return false,
            }
        }
    }

    /// Modules that `m` imports from: relatives and popular modules.
    fn friends(&self, rng: &mut Rng, m: usize) -> Vec<ModId> {
        let n = self.mods.len() - 1;
        let k = 2 + (self.mods[m].lines as f64 / 150.0) as usize;
        let mut v = vec![];
        for _ in 0..k.min(24) * 2 {
            let c = match rng.below(10) {
                0 | 1 => self.mods[m].parent.unwrap_or(0) as usize,
                2 | 3 => {
                    let p = self.mods[m].parent.unwrap_or(0) as usize;
                    rng.pick(&self.mods[p].children) as usize
                }
                4 if !self.mods[m].children.is_empty() => rng.pick(&self.mods[m].children) as usize,
                5..=7 => rng.zipf(n) + 1,
                _ => rng.below(n) + 1,
            };
            if c != 0 && c != m && !v.contains(&(c as u32)) {
                v.push(c as u32);
            }
        }
        v
    }

    fn path_from(&self, rng: &mut Rng, m: usize, t: ModId) -> String {
        if self.mods[m].parent == Some(t) && t != 0 && rng.pct(70) {
            return "super".into();
        }
        if self.mods[t as usize].parent == Some(m as u32) && rng.pct(60) {
            return format!("self::{}", self.mods[t as usize].name);
        }
        let p = self.mods[m].parent;
        if p != Some(0) && self.mods[t as usize].parent == p && rng.pct(40) {
            return format!("super::{}", self.mods[t as usize].name);
        }
        self.mods[t as usize].path.to_string()
    }

    /// Names defined or explicitly imported in a module, for clash checks.
    pub(crate) fn taken(&self, m: usize) -> HashSet<S> {
        let md = &self.mods[m];
        let mut s: HashSet<S> = md.scope.values().copied().collect();
        s.extend(md.children.iter().map(|&c| self.mods[c as usize].name));
        s.extend(md.aliases.iter().map(|a| a.name));
        s
    }

    /// Imports `items` of module `t` into `m` with one `use`.
    pub(crate) fn import(&mut self, rng: &mut Rng, m: usize, t: ModId, items: &[(Item, S)], taken: &mut HashSet<S>) {
        let base = self.path_from(rng, m, t);
        let mut parts = vec![];
        for &(it, name) in items {
            if self.mods[m].scope.contains_key(&it) {
                continue;
            }
            let mut local = name;
            if taken.contains(name) || rng.pct(2) {
                let up = name.as_bytes()[0].is_ascii_uppercase();
                let all = name.bytes().all(|c| !c.is_ascii_lowercase());
                local = leak(if all { format!("{name}_2") } else if up { format!("{name}Alt") } else { format!("{name}_alt") });
                if taken.contains(local) {
                    continue;
                }
                parts.push(format!("{name} as {local}"));
            } else {
                parts.push(name.to_string());
            }
            taken.insert(local);
            self.mods[m].scope.insert(it, local);
        }
        let private = items.iter().any(|i| match i.0 {
            Item::Fn(f) => self.func(f).vis.is_empty(),
            Item::Const(c) => self.konst(c).vis.is_empty(),
            _ => false,
        });
        let vis = if !private && rng.pct(8) { "pub(crate) " } else { "" };
        let s = match parts.len() {
            0 => return,
            1 => format!("{vis}use {base}::{};", parts[0]),
            _ => {
                parts.sort();
                let s = format!("{vis}use {base}::{{{}}};", parts.join(", "));
                if s.len() > 100 {
                    let mut t = format!("{vis}use {base}::{{\n");
                    let mut line = String::from("   ");
                    for p in &parts {
                        if line.len() + p.len() > 96 {
                            t += &line;
                            t.push('\n');
                            line = String::from("   ");
                        }
                        line += &format!(" {p},");
                    }
                    t + &line + "\n};"
                } else {
                    s
                }
            }
        };
        self.mods[m].uses.push(leak(s));
    }

    fn imports_types(&mut self, rng: &mut Rng) {
        let globs = if self.cfg.profile == "imports" { 60 } else { 32 };
        for m in 1..self.mods.len() {
            let mut taken = self.taken(m);
            let friends = self.friends(rng, m);
            let want = Self::count(rng, if self.real() { 7.0 } else { 16.0 }, self.mods[m].lines);
            let mut near: Vec<AdtId> = self.mods[m].adts.clone();
            let mut done = 0;
            let mut glob = None;
            if !friends.is_empty() && want > 0 && rng.pct(globs) {
                let t = friends[0];
                if !self.mods[t as usize].adts.is_empty() {
                    glob = Some(t);
                    let p = self.path_from(rng, m, t);
                    self.mods[m].uses.push(leak(format!("use {p}::*;")));
                    done += 1;
                }
            }
            for _ in 0..want * 3 {
                if done >= want || friends.is_empty() {
                    break;
                }
                let t = rng.pick(&friends);
                if Some(t) == glob {
                    continue;
                }
                if rng.pct(12) {
                    // A whole module, for `module::item` paths.
                    let md = &self.mods[t as usize];
                    let p = md.parent.unwrap();
                    if p != 0 && !taken.contains(md.name) {
                        self.import(rng, m, p, &[(Item::Mod(t), self.mods[t as usize].name)], &mut taken);
                        done += 1;
                    }
                    continue;
                }
                let pool = &self.mods[t as usize].adts;
                if pool.is_empty() {
                    continue;
                }
                let k = if rng.pct(42) { rng.range(2, 6) as usize } else { 1 };
                let mut items: Vec<(Item, S)> = vec![];
                for _ in 0..k {
                    let a = pool[rng.zipf(pool.len())];
                    if !items.iter().any(|i| i.0 == Item::Adt(a)) && !near.contains(&a) {
                        items.push((Item::Adt(a), self.adts[a as usize].name));
                    }
                }
                if !items.is_empty() {
                    done += 1;
                    self.import(rng, m, t, &items, &mut taken);
                    for i in items {
                        if let Item::Adt(a) = i.0 {
                            if self.mods[m].scope.contains_key(&i.0) {
                                near.push(a);
                            }
                        }
                    }
                }
            }
            if let Some(t) = glob {
                // Explicit names shadow glob names, so only the rest are usable.
                for i in 0..self.mods[t as usize].adts.len() {
                    let a = self.mods[t as usize].adts[i];
                    let n = self.adts[a as usize].name;
                    if !taken.contains(n) && !self.mods[m].scope.contains_key(&Item::Adt(a)) {
                        self.mods[m].scope.insert(Item::Adt(a), n);
                        near.push(a);
                    }
                }
            }
            self.mods[m].adts_near = near;
        }
    }

    /// Each module mostly uses a few scalar types, so that values and parameters often match.
    pub fn prim(&self, rng: &mut Rng, m: ModId) -> P {
        if rng.pct(if self.real() { 8 } else { 20 }) {
            return rng.pick(SCALARS);
        }
        let mut own = Rng::stream(self.cfg.seed, 900_000 + m as u64);
        let k = rng.below(7);
        let mut p = Bool;
        for _ in 0..k.min(if self.real() { 2 } else { 4 }) {
            p = own.pick(SCALARS);
        }
        p
    }

    /// A type for a field of ADT `me`: by-value ADTs must come earlier in the program.
    fn field_ty(&self, rng: &mut Rng, me: AdtId, lifetime: bool, room: u32) -> Ty {
        let near = &self.mods[self.adt(me).module as usize].adts_near;
        let m = self.adt(me).module;
        let deep = self.cfg.profile == "types";
        for _ in 0..6 {
            let t = match rng.below(100) {
                0..=44 if !deep => Ty::P(self.prim(rng, m as ModId)),
                0..=79 if !near.is_empty() => {
                    let a = near[rng.zipf(near.len())];
                    if a >= me || self.adt(a).lifetime {
                        continue;
                    }
                    Ty::Adt(a)
                }
                80..=92 if lifetime => match rng.below(3) {
                    0 | 1 => Ty::Str,
                    _ => Ty::Slice(lt(Ty::P(rng.pick(&[U8, U32, U16])))),
                },
                93..=95 => Ty::Arr(lt(Ty::P(self.prim(rng, m as ModId))), rng.pick(&[2, 3, 4, 4, 6, 8, 8, 16])),
                96 | 97 => Ty::Tup(Box::leak(Box::new([Ty::P(self.prim(rng, m as ModId)), Ty::P(self.prim(rng, m as ModId))]))),
                98 | 99 => Ty::Ptr(lt(Ty::P(rng.pick(&[U8, U32])))),
                _ => Ty::P(self.prim(rng, m as ModId)),
            };
            if self.size(t) <= room {
                return t;
            }
        }
        Ty::P(self.prim(rng, m as ModId))
    }

    fn fill_types(&mut self, rng: &mut Rng) {
        let max_size = if self.cfg.profile == "types" { 1024 } else { 256 };
        for id in 0..self.adts.len() as u32 {
            if self.adt(id).module == 0 || self.adt(id).g.kind != real::Kind::Item {
                continue;
            }
            let is_enum = self.adt(id).is_enum;
            let lifetime = if self.real() { self.may_borrow(id) && rng.pct(60) } else { rng.pct(16) };
            let mut variants = vec![];
            let mut size = 0u32;
            if is_enum {
                let n = rng.quantile(VARIANTS).round() as usize;
                let unit_only = rng.pct(24);
                let discs = unit_only && rng.pct(30);
                let mut disc = 0;
                let mut taken = HashSet::new();
                for _ in 0..n {
                    let name = Self::fresh(&mut taken, || {
                        let s = names::camel(rng.pick(names::NOUNS));
                        if rng.pct(40) { s } else { format!("{}{s}", names::camel(rng.pick(names::ADJS))) }
                    });
                    let shape = match rng.below(100) {
                        _ if unit_only => Shape::Unit,
                        0..=35 => Shape::Unit,
                        36..=82 => Shape::Tuple,
                        _ => Shape::Named,
                    };
                    let k = if shape == Shape::Unit { 0 } else { rng.pick(&[1, 1, 1, 1, 1, 1, 2, 2, 3]) };
                    let mut fnames = HashSet::new();
                    let mut sz = 8;
                    let fields: Vec<Field> = (0..k)
                        .map(|_| {
                            let ty = self.field_ty(rng, id, lifetime, 96);
                            sz += self.size(ty) + 7 & !7;
                            let v = &self.vocab;
                            Field { name: Self::fresh(&mut fnames, || v[rng.zipf(v.len())].to_string()), ty, private: false }
                        })
                        .collect();
                    size = size.max(sz);
                    disc += rng.range(1, 9);
                    variants.push(Variant { name, shape, fields, disc: (discs && rng.pct(60)).then_some(disc) });
                }
            } else {
                let shape = match rng.below(100) {
                    0..=3 => Shape::Unit,
                    4..=26 => Shape::Tuple,
                    _ => Shape::Named,
                };
                let mut k = rng.quantile(FIELDS).round() as usize;
                match shape {
                    Shape::Unit => k = 0,
                    Shape::Tuple => k = k.min(3),
                    _ => {}
                }
                let mut fnames = HashSet::new();
                let fields: Vec<Field> = (0..k)
                    .map(|i| {
                        let ty = self.field_ty(rng, id, lifetime, max_size - size.min(max_size - 8));
                        size += self.size(ty) + 7 & !7;
                        let v = &self.vocab;
                        let name = match shape {
                            Shape::Tuple => leak(i.to_string()),
                            _ => Self::fresh(&mut fnames, || v[rng.zipf(v.len())].to_string()),
                        };
                        Field { name, ty, private: rng.pct(45) }
                    })
                    .collect();
                variants.push(Variant { name: "", shape, fields, disc: None });
            }
            if self.real() {
                self.real_fields(rng, id, &mut variants, &mut size);
            }
            let a = &mut self.adts[id as usize];
            a.lifetime = variants.iter().any(|v| v.fields.iter().any(|f| f.ty.is_ref()));
            a.variants = variants;
            a.size = size;
        }
    }

    fn scalar_const(&self, rng: &mut Rng, m: usize) -> (Ty, Iv, String) {
        let p = self.prim(rng, m as ModId);
        if p == Bool {
            return (Ty::P(p), Iv(0, 1), rng.pick(&["true", "false"]).to_string());
        }
        if p == Char {
            return (Ty::P(p), Iv(0, 1), format!("'{}'", (b'a' + rng.below(26) as u8) as char));
        }
        let hi = p.inv().1.min(100_000) as i64;
        let v = match rng.below(4) {
            0 => rng.range(0, 16.min(hi)),
            1 => (1i64 << rng.below(17)).min(hi),
            _ => rng.range(0, hi),
        };
        let s = match rng.below(6) {
            0 if v.count_ones() == 1 => format!("1 << {}", v.trailing_zeros()),
            1 if v % 2 == 0 => format!("2 * {}", v / 2),
            2 => format!("{v:#x}"),
            3 if v > 3 => format!("{} + 3", v - 3),
            _ => v.to_string(),
        };
        (Ty::P(p), Iv(v as i128, v as i128), s)
    }

    fn constants(&mut self, rng: &mut Rng) {
        for m in 1..self.mods.len() {
            let lines = self.mods[m].lines;
            let mut taken = self.taken(m);
            for _ in 0..Self::count(rng, 3.8, lines) {
                let (mut ty, iv, mut init) = self.scalar_const(rng, m);
                if rng.pct(12) {
                    ty = Ty::Str;
                    let n = rng.range(1, 4) as usize;
                    init = format!("\"{}\"", names::sentence(rng, n));
                }
                let name = Self::fresh(&mut taken, || names::const_name(rng));
                self.add_const(m, None, name, ty, iv, init, rng.pick(&["", "", "pub ", "pub(crate) "]), false, false);
            }
            for _ in 0..Self::count(rng, 1.2, lines) {
                let name = Self::fresh(&mut taken, || names::const_name(rng));
                let vis = rng.pick(&["", "", "pub "]);
                match rng.below(10) {
                    0 | 1 => {
                        let p = rng.pick(&[U8, U16, U32, Usize, U64, I32]);
                        let n = rng.pick(&[16u32, 32, 64, 64, 128, 256]);
                        let hi = p.inv().1.min(4000) as i64;
                        let mut s = String::from("[");
                        for i in 0..n {
                            s += if i % 16 == 0 { "\n    " } else { " " };
                            s += &format!("{},", rng.range(0, hi));
                        }
                        s += "\n]";
                        self.add_const(m, None, name, Ty::Arr(lt(Ty::P(p)), n), Iv(0, hi as i128), s, vis, true, false);
                    }
                    2 => {
                        let n = rng.pick(&[4u32, 8]);
                        let mut s = String::from("[");
                        for i in 0..n {
                            s += if i % 4 == 0 { "\n    " } else { " " };
                            s += &format!("\"{}\",", rng.pick(names::NOUNS));
                        }
                        s += "\n]";
                        self.add_const(m, None, name, Ty::Arr(lt(Ty::Str), n), Iv(0, 0), s, vis, true, false);
                    }
                    3..=6 => {
                        let p = rng.pick(&[U32, U64, Usize]);
                        let v = rng.range(0, 1000);
                        self.add_const(m, None, name, Ty::P(p), p.inv(), v.to_string(), vis, true, true);
                    }
                    _ => {
                        let (ty, iv, init) = self.scalar_const(rng, m);
                        self.add_const(m, None, name, ty, iv, init, vis, true, false);
                    }
                }
            }
            for _ in 0..Self::count(rng, 1.1, lines) {
                let name = Self::fresh(&mut taken, || names::type_name(rng));
                let ty = if rng.pct(75) || self.mods[m].adts.is_empty() {
                    Ty::P(rng.pick(&[U32, Usize, U64, U8, U16, I32]))
                } else {
                    Ty::Adt(rng.pick(&self.mods[m].adts))
                };
                if matches!(ty, Ty::Adt(a) if self.adt(a).lifetime || !self.adt(a).g.params.is_empty()) || self.mods[m].aliases.iter().any(|a| a.ty == ty) {
                    continue;
                }
                self.mods[m].aliases.push(Alias { name, ty });
            }
        }
    }
    pub(crate) fn add_const(&mut self, m: usize, of: Option<AdtId>, name: S, ty: Ty, iv: Iv, init: String, vis: S, is_static: bool, is_mut: bool) -> ConstId {
        let id = self.consts.len() as u32;
        self.consts.push(Const { name, module: m as u32, of, ty, vis, is_static, is_mut, iv, init: leak(init) });
        if of.is_none() {
            self.mods[m].consts.push(id);
            self.mods[m].scope.insert(Item::Const(id), name);
        }
        id
    }

    /// By-value or by-reference type for a parameter.
    pub(crate) fn param_ty(&self, rng: &mut Rng, m: usize) -> Ty {
        let near = &self.mods[m].adts_near;
        match rng.below(100) {
            0..=44 => Ty::P(self.prim(rng, m as ModId)),
            45..=79 if !near.is_empty() => {
                let a = Ty::Adt(near[rng.zipf(near.len())]);
                match rng.below(100) {
                    0..=44 => a,
                    45..=84 => Ty::Ref(lt(a)),
                    _ => Ty::Mut(lt(a)),
                }
            }
            80..=85 => Ty::Str,
            86..=91 => Ty::Slice(lt(Ty::P(rng.pick(&[U8, U8, U32, U16, U64, Usize])))),
            92 => Ty::Mut(lt(Ty::P(rng.pick(&[U32, Usize, U64])))),
            93 | 94 => Ty::Arr(lt(Ty::P(rng.pick(&[U8, U32, Usize]))), rng.pick(&[2, 4, 8])),
            95 | 96 => Ty::Tup(Box::leak(Box::new([Ty::P(self.prim(rng, m as ModId)), Ty::P(self.prim(rng, m as ModId))]))),
            97..=98 => Ty::Ptr(lt(Ty::P(rng.pick(&[U8, U32])))),
            _ => Ty::P(self.prim(rng, m as ModId)),
        }
    }

    pub(crate) fn ret_ty(&self, rng: &mut Rng, m: usize) -> Ty {
        let near = &self.mods[m].adts_near;
        match rng.below(100) {
            0..=16 => Ty::P(Bool),
            17..=42 => Ty::P(self.prim(rng, m as ModId)),
            43..=92 if !near.is_empty() => {
                for _ in 0..4 {
                    let a = near[rng.zipf(near.len())];
                    // Enums are the natural results: they stand in for Option and Result.
                    if !self.adt(a).lifetime && (self.adt(a).is_enum || rng.pct(50)) {
                        return Ty::Adt(a);
                    }
                }
                Ty::P(U32)
            }
            93..=95 => Ty::Tup(Box::leak(Box::new([Ty::P(self.prim(rng, m as ModId)), Ty::P(self.prim(rng, m as ModId))]))),
            _ => Ty::P(self.prim(rng, m as ModId)),
        }
    }

    fn functions(&mut self, rng: &mut Rng) {
        let nm = self.mods.len();
        // Constructors first, because their cost and existence is assumed everywhere.
        for id in 0..self.adts.len() as u32 {
            let m = self.adt(id).module as usize;
            if m == 0 || self.adt(id).g.kind != real::Kind::Item {
                continue;
            }
            let fid = self.fns.len() as u32;
            let mut taken = HashSet::new();
            let mut params = vec![];
            let is_enum = self.adt(id).is_enum;
            let nf = self.adt(id).fields().len();
            for i in 0..if is_enum { rng.range(1, 2) } else { rng.range((nf > 0) as i64, 3.min(nf as i64 + 1).max(1)) } {
                let ty = Ty::P(if is_enum && i == 0 { rng.pick(&[U32, U32, Usize, Usize, U8, U64]) } else { self.prim(rng, m as ModId) });
                let v = &self.vocab;
                params.push(Param { name: Self::fresh(&mut taken, || v[rng.zipf(v.len())].to_string()), ty });
            }
            for (i, &p) in self.adt(id).g.params.iter().enumerate() {
                let v = &self.vocab;
                let name = Self::fresh(&mut taken, || v[rng.zipf(v.len())].to_string());
                params.insert(is_enum as usize + i, Param { name, ty: Ty::Adt(p) });
            }
            let name = match rng.below(10) {
                0..=6 => "new",
                7 => "create",
                8 => "from_raw",
                _ => "with_defaults",
            };
            self.fns.push(Func {
                name, module: m as u32, of: Some(id), recv: Recv::None, params, ret: Ty::Adt(id), level: 0, lines: 0,
                vis: "pub ", ctor: true, tick_a: false, unsafe_: false, x: Default::default(),
            });
            let a = &mut self.adts[id as usize];
            a.ctor = fid;
            a.methods.push(fid);
            self.mods[m].impls.push(ImplBlock { adt: id, consts: vec![], fns: vec![fid] });
        }
        if self.real() {
            self.real_traits(rng);
        }
        let tiny = self.cfg.profile == "tiny_fns";
        for m in 1..nm {
            let lines = self.mods[m].lines;
            // The driver and the constructors are part of the count.
            let total = Self::count(rng, if tiny { 230.0 } else { 63.0 }, lines);
            let n = total.saturating_sub(self.mods[m].adts.len() + self.real_count(m)).max(1);
            let mut taken = self.taken(m);
            for _ in 0..n {
                let mut size = rng.quantile(FN_LINES).round().min(lines as f64 * 0.7).max(1.0) as u32;
                if tiny {
                    size = 3;
                }
                let free = rng.pct(6) || self.mods[m].adts_near.is_empty();
                let fid = self.fns.len() as u32;
                // A few levels, so that calls form a DAG; larger fns sit higher.
                let level = if size <= 3 {
                    rng.pick(&[0, 0, 1, 1, 1, 1, 2, 2])
                } else if size <= 10 {
                    rng.pick(&[0, 1, 1, 2, 2, 3])
                } else {
                    rng.pick(&[1, 2, 3, 3, 4, 4, 5])
                };
                let mut of = None;
                let mut recv = Recv::None;
                let mut host = 0;
                if !free {
                    // An existing impl block, or a new one; some for imported types.
                    let own = self.mods[m].impls.len();
                    host = if own > 0 && rng.pct(if self.real() { 94 } else { 84 }) {
                        rng.zipf(own)
                    } else {
                        let own_adts = &self.mods[m].adts;
                        let a = if own_adts.is_empty() || rng.pct(35) {
                            let v = &self.mods[m].adts_near;
                            v[rng.below(v.len())]
                        } else {
                            rng.pick(own_adts)
                        };
                        let a = self.real_host(a);
                        self.mods[m].impls.push(ImplBlock { adt: a, consts: vec![], fns: vec![] });
                        own
                    };
                    let a = self.mods[m].impls[host].adt;
                    of = Some(a);
                    recv = match rng.below(100) {
                        0..=56 => Recv::Ref,
                        57..=85 => Recv::Mut,
                        86..=95 => Recv::Val,
                        _ => Recv::None,
                    };
                }
                let v = &self.vocab;
                let mut ptaken = HashSet::new();
                let np = match recv {
                    Recv::None => rng.pick(&[0, 1, 1, 1, 1, 2, 2, 2, 3, 4]),
                    _ => rng.pick(&[0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3]),
                } + (rng.pct(2) as usize) * rng.below(8);
                let mut params: Vec<Param> = (0..np)
                    .map(|_| Param {
                        name: Self::fresh(&mut ptaken, || v[rng.zipf(v.len())].to_string()),
                        ty: self.param_ty(rng, m),
                    })
                    .collect();
                let mut ret = if rng.pct(if recv == Recv::Mut { 65 } else { 97 }) { self.ret_ty(rng, m) } else { Ty::Unit };
                if self.real() {
                    self.real_sig(rng, m, of, recv, &mut params, &mut ret);
                }
                let v = &self.vocab;
                let mut tick_a = false;
                if matches!(recv, Recv::Ref | Recv::Mut) {
                    // Accessors return what the type contains, often by reference.
                    let a = self.adt(of.unwrap());
                    let same_mod = a.module == m as u32;
                    let fs: Vec<&Field> = a.fields().iter().filter(|f| same_mod || !f.private).collect();
                    if !fs.is_empty() && rng.pct(if size <= 3 { 60 } else { 22 }) {
                        let t = fs[rng.below(fs.len())].ty;
                        ret = match t {
                            Ty::Adt(_) if recv == Recv::Mut && size <= 3 => Ty::Mut(lt(t)),
                            Ty::Adt(_) if rng.pct(75) => Ty::Ref(lt(t)),
                            Ty::Arr(e, _) => Ty::Slice(e),
                            t => t,
                        };
                    }
                } else if rng.pct(12) {
                    if let Some(p) = params.iter().find(|p| matches!(p.ty, Ty::Str | Ty::Ref(_) | Ty::Slice(_))) {
                        ret = p.ty;
                    }
                }
                if recv == Recv::Val && ret.is_ref() {
                    ret = Ty::P(U32);
                }
                if recv == Recv::None && ret.is_ref() {
                    // One lifetime for everything; types with hidden lifetimes would make elision ambiguous.
                    params.retain(|p| p.ty.is_ref() && !matches!(p.ty, Ty::Mut(_)) && !self.has_lt(p.ty.peel()) || !self.has_lt(p.ty) || p.ty == Ty::Str);
                    match params.iter().filter(|p| self.has_lt(p.ty)).count() {
                        0 => ret = Ty::P(U32),
                        1 => tick_a = rng.pct(30),
                        _ => tick_a = true,
                    }
                }
                if self.has_lt(ret) && !ret.is_ref() || matches!(ret, Ty::Ref(t) if self.has_lt(*t)) {
                    ret = Ty::P(U32);
                    tick_a = false;
                }
                let name = match of {
                    None => Self::fresh(&mut taken, || names::fn_name(rng)),
                    Some(a) => {
                        let used: HashSet<S> = self.adt(a).methods.iter().map(|&f| self.func(f).name).collect();
                        let mut i = 0;
                        loop {
                            let s = if recv != Recv::None && rng.pct(60) {
                                v[rng.zipf(v.len())]
                            } else {
                                leak(names::fn_name(rng))
                            };
                            i += 1;
                            let s = if i > 20 { leak(format!("{s}{i}")) } else { s };
                            if !used.contains(s) {
                                break s;
                            }
                        }
                    }
                };
                self.fns.push(Func {
                    name, module: m as u32, of, recv, params, ret, level, lines: size,
                    vis: rng.pick(&["", "", "", "pub ", "pub ", "pub ", "pub(crate) ", "pub(crate) "]),
                    ctor: false, tick_a, unsafe_: false, x: Default::default(),
                });
                if self.real() {
                    self.real_generic(rng, fid);
                }
                match of {
                    None => {
                        self.mods[m].free.push(fid);
                        self.mods[m].scope.insert(Item::Fn(fid), name);
                    }
                    Some(a) => {
                        self.adts[a as usize].methods.push(fid);
                        self.mods[m].impls[host].fns.push(fid);
                    }
                }
            }
            // Associated consts.
            for _ in 0..Self::count(rng, 1.2, lines) {
                if self.mods[m].impls.is_empty() {
                    break;
                }
                let i = rng.below(self.mods[m].impls.len());
                let a = self.mods[m].impls[i].adt;
                let (ty, iv, init) = self.scalar_const(rng, m);
                let mut used: HashSet<S> = self.adt(a).consts.iter().map(|&c| self.konst(c).name).collect();
                let name = Self::fresh(&mut used, || names::const_name(rng));
                let id = self.add_const(m, Some(a), name, ty, iv, init, rng.pick(&["", "pub "]), false, false);
                self.adts[a as usize].consts.push(id);
                self.mods[m].impls[i].consts.push(id);
            }
        }
        if self.real() {
            self.real_finish(rng);
        }
        // Scale the sizes so that the total comes out right. Constructors, items and imports take the rest.
        let fixed: f64 = self.adts.iter().filter(|a| a.module > 0 && a.g.kind == real::Kind::Item).map(|a| a.variants.iter().map(|v| v.fields.len().min(3) + 1).sum::<usize>() as f64 * 1.6 + 9.0).sum::<f64>()
            + self.cfg.lines as f64 * if self.real() { 0.29 } else { 0.105 };
        let want = (self.cfg.lines as f64 - fixed).max(self.cfg.lines as f64 * 0.3);
        let have: f64 = self.fns.iter().map(|f| f.lines as f64).sum();
        let k = (want / have).clamp(0.5, 2.5);
        for f in &mut self.fns {
            if f.lines > 3 && !tiny {
                f.lines = ((f.lines as f64 * k).round() as u32).clamp(3, 1000);
            }
        }
        if self.cfg.profile == "huge_fn" {
            let mut ids: Vec<usize> = (0..self.fns.len()).filter(|&f| self.fns[f].level >= 3).collect();
            ids.sort_by_key(|&f| std::cmp::Reverse(self.fns[f].lines));
            for &f in ids.iter().take((self.cfg.lines / 10_000).max(1)) {
                self.fns[f].lines = 5000;
            }
        }
    }

    fn imports_values(&mut self, rng: &mut Rng) {
        for m in 1..self.mods.len() {
            let mut taken = self.taken(m);
            let friends = self.friends(rng, m);
            let want = Self::count(rng, if self.real() { 5.0 } else { 9.0 }, self.mods[m].lines);
            for _ in 0..want {
                if friends.is_empty() {
                    break;
                }
                let t = rng.pick(&friends);
                let mut items = vec![];
                let visible_all = self.is_ancestor_or_self(t, m as u32);
                for _ in 0..if rng.pct(38) { 4 } else { 1 } {
                    let md = &self.mods[t as usize];
                    let (it, name, vis) = if !md.free.is_empty() && rng.pct(65) {
                        let f = md.free[rng.zipf(md.free.len())];
                        (Item::Fn(f), self.func(f).name, self.func(f).vis)
                    } else if !md.consts.is_empty() {
                        let c = md.consts[rng.zipf(md.consts.len())];
                        (Item::Const(c), self.konst(c).name, self.konst(c).vis)
                    } else {
                        continue;
                    };
                    if (vis != "" || visible_all) && !items.iter().any(|i: &(Item, S)| i.0 == it) {
                        items.push((it, name));
                    }
                }
                self.import(rng, m, t, &items, &mut taken);
            }
            // `use Kind::*` or `use Kind::{A, B}` for a local enum.
            let enums: Vec<AdtId> = self.mods[m].adts.iter().copied().filter(|&a| self.adt(a).is_enum).collect();
            let has_glob = self.mods[m].uses.iter().any(|u| u.ends_with("::*;"));
            if !enums.is_empty() && !has_glob && rng.pct(22) {
                let a = rng.pick(&enums);
                let u = leak(format!("use self::{}::*;", self.adt(a).name));
                self.mods[m].uses.push(u);
                for i in 0..self.adt(a).variants.len() {
                    let n = self.adt(a).variants[i].name;
                    if !taken.contains(n) {
                        self.mods[m].scope.insert(Item::Variant(a, i as u16), n);
                    }
                }
            }
            if self.mods[m].lines > 40 {
                let mut v = vec!["mix"];
                for s in ["BYTES", "SIZES", "WORDS"] {
                    if rng.pct(50) && !taken.contains(s) {
                        v.push(s);
                    }
                }
                v.sort();
                let list = v.join(", ");
                self.mods[m].uses.push(leak(if v.len() == 1 { format!("use crate::{list};") } else { format!("use crate::{{{list}}};") }));
                for s in v {
                    self.mods[m].scope.insert(Item::Support(s), s);
                }
            }
            // Callable by path.
            let mut own = self.mods[m].free.clone();
            let mut ext = vec![];
            for (i, &a) in self.mods[m].adts_near.iter().enumerate() {
                for &f in &self.adt(a).methods {
                    let fu = self.func(f);
                    if fu.recv == Recv::None && (fu.module == m as u32 || fu.vis != "") {
                        if i < self.mods[m].adts.len() { own.push(f) } else { ext.push(f) }
                    }
                }
            }
            let mut imported: Vec<FnId> = self.mods[m].scope.keys().filter_map(|k| match k {
                Item::Fn(f) if self.func(*f).module != m as u32 => Some(*f),
                _ => None,
            }).collect();
            imported.sort();
            let mut cs: Vec<ConstId> = self.mods[m].scope.keys().filter_map(|k| match k {
                Item::Const(c) if self.konst(*c).module != m as u32 => Some(*c),
                _ => None,
            }).collect();
            cs.sort();
            self.mods[m].consts_ext = cs;
            ext.extend(imported);
            // A few by qualified path, or through an imported module.
            let mut via: Vec<ModId> = self.mods[m].scope.keys().filter_map(|k| if let Item::Mod(x) = k { Some(*x) } else { None }).collect();
            via.sort();
            via.extend(friends.iter().take(4));
            for t in via {
                for &f in self.mods[t as usize].free.iter().take(6) {
                    if (self.func(f).vis != "" || self.is_ancestor_or_self(t, m as u32)) && !ext.contains(&f) {
                        ext.push(f);
                    }
                }
            }
            if self.real() {
                self.real_calls(&mut own);
                self.real_calls(&mut ext);
            }
            self.mods[m].calls_own = own;
            self.mods[m].calls_ext = ext;
        }
    }

    /// Path of an item as written in module `m`.
    pub fn path(&self, m: ModId, it: Item) -> S {
        let it = self.canon(it);
        let md = &self.mods[m as usize];
        if let Some(s) = md.scope.get(&it) {
            return s;
        }
        let (home, name) = match it {
            Item::Adt(a) => (self.adt(a).module, self.adt(a).name),
            Item::Fn(f) => (self.func(f).module, self.func(f).name),
            Item::Const(c) => (self.konst(c).module, self.konst(c).name),
            Item::Trait(t) => (self.r.traits[t as usize].module, self.r.traits[t as usize].name),
            Item::Mod(x) => return self.mods[x as usize].path,
            Item::Variant(a, i) => return leak(format!("{}::{}", self.path(m, Item::Adt(a)), self.adt(a).variants[i as usize].name)),
            Item::Support(s) => return leak(format!("crate::{s}")),
        };
        if let Some(s) = md.scope.get(&Item::Mod(home)) {
            return leak(format!("{s}::{name}"));
        }
        if md.parent == Some(home) {
            return leak(format!("super::{name}"));
        }
        if self.mods[home as usize].parent == Some(m) {
            return leak(format!("{}::{name}", self.mods[home as usize].name));
        }
        leak(format!("{}::{name}", self.mods[home as usize].path))
    }
}
