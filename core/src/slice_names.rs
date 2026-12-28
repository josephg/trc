//! TRIAL: which of today's rows the items of the new reader's world are. Both sides know the path of an item, and
//! those in an impl by what the impl is for. A door over today's tables (step 2) has no use for this.
use super::slice::GOES;
use super::slice_types::{Items, Params, Types};
use super::*;
use derust_run_world::body::items::{self as li, BodyId, Container, Owner as Of};
use derust_run_world::load::load;
use derust_run_world::solver::ids::{self, Item};
use derust_run_world::solver::items::Items as _;
use derust_run_world::ItemNumber;
use derust_run_world::world::World;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

pub type Res<T> = super::slice_types::Res<T>;

static WORLD: OnceLock<Option<World>> = OnceLock::new();
/// `SLICE=FOLDER/CRATE`: what `trial/world.sh` has written of a program.
pub fn world() -> Option<&'static World> {
    WORLD
        .get_or_init(|| {
            let p = std::env::var("SLICE").ok()?;
            let (dir, krate) = p.rsplit_once('/').expect("SLICE=FOLDER/CRATE");
            match load(std::path::Path::new(dir), krate) {
                Ok((w, _)) => Some(w),
                Err(e) => {
                    eprintln!("SLICE world: {e}");
                    None
                }
            }
        })
        .as_ref()
}

#[derive(Default)]
struct Names {
    /// Of which go of the compiler, see `GOES`.
    go: u32,
    fns: HashMap<String, Vec<FnId>>,
    traits: HashMap<String, Vec<TraitId>>,
    adts: HashMap<String, Vec<AdtId>>,
    consts: HashMap<String, Vec<ConstId>>,
    modules: HashMap<ModId, String>,
    adt: HashMap<ids::AdtId, Res<AdtId>>,
    trait_: HashMap<ids::TraitId, Res<TraitId>>,
    func: HashMap<ids::FnId, Res<FnId>>,
    konst: HashMap<ids::ConstId, Res<ConstId>>,
    /// The bodies of the program, once they were asked for; and those that were not found, with the reason.
    bodies: Option<HashMap<FnId, BodyId>>,
}
thread_local! {
    static NAMES: RefCell<Option<Names>> = const { RefCell::new(None) };
}
impl Names {
    fn of(g: &G) -> Names {
        let mut n = Names::default();
        for f in 1..g.fns.len() {
            let f = FnId::at(f as u32);
            n.fns.entry(g.name(g.fns[f].name).to_string()).or_default().push(f);
        }
        for t in 1..g.traits.len() {
            let t = TraitId::at(t as u32);
            n.traits.entry(g.name(g.traits[t].name).to_string()).or_default().push(t);
        }
        for a in 1..g.adts.len() {
            let a = AdtId::at(a as u32);
            n.adts.entry(g.name(g.adts[a].name).to_string()).or_default().push(a);
        }
        for c in 1..g.consts.len() {
            let c = ConstId::at(c as u32);
            n.consts.entry(g.name(g.consts[c].name).to_string()).or_default().push(c);
        }
        n
    }
}
fn with<T>(g: &G, f: impl FnOnce(&mut Names) -> T) -> T {
    let go = GOES.load(std::sync::atomic::Ordering::Relaxed);
    NAMES.with(|n| {
        let mut n = n.borrow_mut();
        if n.as_ref().is_none_or(|n| n.go != go) {
            *n = Some(Names { go, ..Names::of(g) });
        }
        f(n.as_mut().expect("it was just made"))
    })
}

/// The path of an item without its own name and without the impl or trait that it is in; and its name.
fn split(path: &str) -> (&str, &str) {
    let (mut home, name) = path.rsplit_once("::").unwrap_or(("", path));
    while let Some((up, last)) = home.rsplit_once("::") {
        if !last.starts_with("{impl") {
            break;
        }
        home = up;
    }
    (home, name)
}
/// `f#1`, the second fn `f` in this place: its name, and how many are before it.
fn nth(name: &str) -> (&str, usize) {
    name.split_once('#').map_or((name, 0), |(name, n)| (name, n.parse().unwrap_or(0)))
}
/// The body of the program is compiled under another name than rustc has it.
fn without_crate(path: &str) -> &str {
    path.split_once("::").map_or("", |p| p.1)
}

/// What the translation asks of the compiler while it is in one body.
pub struct Here<'a, 'g> {
    pub fx: &'a mut Fx<'g>,
    pub w: &'static World,
    /// The closures of the body.
    pub clos: &'a HashMap<ids::ClosureId, Ty>,
}
impl Here<'_, '_> {
    fn number(&self, item: Item) -> ItemNumber {
        self.w.w.number_of(item)
    }
    fn path(&self, item: Item) -> &'static str {
        self.w.w.path(self.number(item))
    }
    fn is_own(&self, item: Item) -> bool {
        self.w.w.krate_of(self.number(item)) == self.w.krate
    }
    /// The rows of `l` that stand in the module or fn `home`.
    fn at_home<X: Copy>(&self, l: Vec<X>, home: &str, own: bool, place: impl Fn(X) -> (ModId, u32, u32)) -> Vec<X> {
        let g = self.fx.g;
        let real = |m: ModId| {
            let m = g.real(m);
            with(g, |n| n.modules.get(&m).cloned()).unwrap_or_else(|| {
                let p = g.path_of(m);
                with(g, |n| n.modules.insert(m, p.clone()));
                p
            })
        };
        // The part of a path that is the module; what is behind it are fns.
        let begins = |p: &str| {
            let (p, home) = if own { (without_crate(p), without_crate(home)) } else { (p, home) };
            home.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with("::") || p.is_empty())
        };
        let l: Vec<X> = l.into_iter().filter(|x| begins(&real(place(*x).0))).collect();
        let exact = |x: &X| {
            let (m, tok, name) = place(*x);
            let p = if g.real(m) == m { real(m) } else { split(&g.item_path(m, tok, name)).0.to_string() };
            if own { without_crate(&p) == without_crate(home) } else { p == home }
        };
        let e: Vec<X> = l.iter().copied().filter(exact).collect();
        // An item in the body of a method: today's path of that has the type and no `{impl#0}`.
        if e.is_empty() && l.len() == 1 && home.contains('{') { l } else { e }
    }
    fn one<X: Copy>(&self, l: Vec<X>, what: &str, id: Item) -> Res<X> {
        match l[..] {
            [x] => Ok(x),
            _ => Err(format!("{} rows for {what} {}", l.len(), self.path(id))),
        }
    }
    /// Items of one name in several blocks of a fn: the paths count them in the order of the text.
    fn nth_of<X: Copy>(&self, mut l: Vec<X>, n: usize, tok: impl Fn(X) -> u32) -> Vec<X> {
        if l.len() < 2 {
            return l;
        }
        l.sort_by_key(|x| tok(*x));
        l.get(n).copied().into_iter().collect()
    }
    /// The rows of this crate or of others.
    fn trait_(&mut self, id: ids::TraitId) -> Res<TraitId> {
        let g = self.fx.g;
        if let Some(r) = with(g, |n| n.trait_.get(&id).cloned()) {
            return r;
        }
        // Of some today's tables have another row.
        match self.path(Item::Trait(id)) {
            "core::clone::Clone" => return Ok(CLONE),
            "core::marker::Copy" => return Ok(COPY),
            "core::ops::drop::Drop" => return Ok(DROP),
            _ => {}
        }
        let (home, name) = split(self.path(Item::Trait(id)));
        let l = with(g, |n| n.traits.get(name).cloned()).unwrap_or_default();
        let own = self.is_own(Item::Trait(id));
        let l = l.into_iter().filter(|t| (*t >= g.base.traits) == own).collect();
        let l = self.at_home(l, home, own, |t| (g.traits[t].module, g.traits[t].tok, g.traits[t].name));
        let r = self.one(l, "trait", Item::Trait(id));
        with(g, |n| n.trait_.insert(id, r.clone()));
        r
    }
    /// The types that an impl is for, with the arguments of its trait, if it has one; for its own parameters.
    fn impl_types(&mut self, id: ids::ImplId) -> Res<(Option<TraitId>, Vec<Ty>)> {
        let w = self.w;
        if let Some(i) = w.inherents.get(&id) {
            let mut types = Types::new(w.global(), Params::of(&i.generics.kinds));
            return Ok((None, vec![types.of(self, i.self_ty.erased)?]));
        }
        let i = w.w.impl_(id);
        let mut types = Types::new(w.global(), Params::of(&i.params));
        let list = types.args(self, w.global().children(i.head.erased))?;
        Ok((Some(self.trait_(i.of)?), list))
    }
    /// The fn itself, or that of the trait; constructors are elsewhere.
    pub fn fn_row(&mut self, id: ids::FnId) -> Res<FnId> {
        let g = self.fx.g;
        if let Some(r) = with(g, |n| n.func.get(&id).cloned()) {
            return r;
        }
        let r = self.find_fn(id);
        with(g, |n| n.func.insert(id, r.clone()));
        r
    }
    fn find_fn(&mut self, id: ids::FnId) -> Res<FnId> {
        let g = self.fx.g;
        let (home, name) = split(self.path(Item::Function(id)));
        let (name, n) = nth(name);
        let own = self.is_own(Item::Function(id));
        let x = self.w.fns.get(&id).ok_or_else(|| format!("fn {} is not in the world", self.path(Item::Function(id))))?;
        if let Container::Trait(t) = x.container {
            let t = &g.traits[self.trait_(t)?];
            let f = (0..t.nf).map(|i| t.f0.nth(i)).find(|f| g.name(g.fns[*f].name) == name);
            return f.ok_or_else(|| format!("no fn {name} in the trait"));
        }
        let all = with(g, |n| n.fns.get(name).cloned()).unwrap_or_default();
        let l: Vec<FnId> = all.into_iter().filter(|f| (*f >= g.base.fns) == own && !g.fns[*f].derived()).collect();
        let place = |f: FnId| (g.fns[f].module, g.fns[f].sig, g.fns[f].name);
        let Container::Impl(i) = x.container else {
            let l = l.into_iter().filter(|f| g.fns[*f].home.is_own() && g.fns[*f].has_no_type()).collect();
            let l = self.at_home(l, home, own, place);
            let l = if own { self.nth_of(l, n, |f| g.fns[f].sig) } else { l };
            return self.one(l, "fn", Item::Function(id));
        };
        let i = i;
        let of_trait = !self.w.inherents.contains_key(&i);
        let l = l.into_iter().filter(|f| {
            let f = &g.fns[*f];
            f.home.is_impl() == of_trait && (of_trait || f.home.is_own() && !f.has_no_type())
        });
        let mut l = self.at_home(l.collect(), home, own, place);
        if l.len() > 1 {
            let (tr, list) = self.impl_types(i)?;
            l.retain(|f| match g.fns[*f].home.as_impl() {
                Some(im) => Some(g.timpls[im].tr) == tr && *g.trargs(g.timpls[im].tr, &g.timpls[im].args) == list[..],
                None => g.fns[*f].self_ty == list[0],
            });
        }
        self.one(l, "fn", Item::Function(id))
    }
    fn is_derived(&self, id: ids::FnId) -> bool {
        let g = self.fx.g;
        let all = with(g, |n| n.fns.get(split(self.path(Item::Function(id))).1).cloned()).unwrap_or_default();
        all.into_iter().any(|f| f >= g.base.fns && g.fns[f].derived())
    }
    pub fn const_row(&mut self, id: ids::ConstId) -> Res<ConstId> {
        let g = self.fx.g;
        if let Some(r) = with(g, |n| n.konst.get(&id).cloned()) {
            return r;
        }
        let r = self.find_const(id);
        with(g, |n| n.konst.insert(id, r.clone()));
        r
    }
    fn find_const(&mut self, id: ids::ConstId) -> Res<ConstId> {
        let g = self.fx.g;
        let (home, name) = split(self.path(Item::Const(id)));
        let own = self.is_own(Item::Const(id));
        let x = self.w.consts.get(&id).ok_or_else(|| format!("const {} is not in the world", self.path(Item::Const(id))))?;
        if let Container::Trait(t) = x.container {
            let t = &g.traits[self.trait_(t)?];
            let c = (0..t.nc).map(|i| t.c0.nth(i)).find(|c| g.name(g.consts[*c].name) == name);
            return c.ok_or_else(|| format!("no const {name} in the trait"));
        }
        let all = with(g, |n| n.consts.get(name).cloned()).unwrap_or_default();
        let l: Vec<ConstId> = all.into_iter().filter(|c| (*c >= g.base.consts) == own).collect();
        let place = |c: ConstId| (g.consts[c].module, g.consts[c].tok, g.consts[c].name);
        let Container::Impl(i) = x.container else {
            let l = l.into_iter().filter(|c| g.consts[*c].home.is_own() && g.consts[*c].self_ty == Ty::NONE).collect();
            let l = self.at_home(l, home, own, place);
            return self.one(l, "const", Item::Const(id));
        };
        let l = l.into_iter().filter(|c| g.consts[*c].home.is_impl() || g.consts[*c].self_ty != Ty::NONE).collect();
        let mut l = self.at_home(l, home, own, place);
        if l.len() > 1 {
            let (tr, list) = self.impl_types(i)?;
            l.retain(|c| match g.consts[*c].home.as_impl() {
                Some(im) => Some(g.timpls[im].tr) == tr && *g.trargs(g.timpls[im].tr, &g.timpls[im].args) == list[..],
                None => g.consts[*c].self_ty == list[0],
            });
        }
        self.one(l, "const", Item::Const(id))
    }
}
impl Items for Here<'_, '_> {
    fn g(&self) -> &G {
        self.fx.g
    }
    fn adt(&mut self, id: ids::AdtId) -> Res<AdtId> {
        let g = self.fx.g;
        if let Some(r) = with(g, |n| n.adt.get(&id).cloned()) {
            return r;
        }
        let (home, name) = split(self.path(Item::Adt(id)));
        let l = with(g, |n| n.adts.get(nth(name).0).cloned()).unwrap_or_default();
        let own = self.is_own(Item::Adt(id));
        let l = l.into_iter().filter(|a| (*a >= g.base.adts) == own).collect();
        let l = self.at_home(l, home, own, |a| (g.adts[a].module, g.adts[a].tok, g.adts[a].name));
        let l = if own { self.nth_of(l, nth(name).1, |a| g.adts[a].tok) } else { l };
        let r = self.one(l, "type", Item::Adt(id));
        with(g, |n| n.adt.insert(id, r.clone()));
        r
    }
    fn func(&mut self, id: ids::FnId, args: Vec<Ty>) -> Res<(FnId, Vec<Ty>)> {
        let g = self.fx.g;
        if let Some(li::Func { container: Container::Constructor(a, v), .. }) = self.w.fns.get(&id) {
            let a = self.adt(*a)?;
            let ad = &g.adts[a];
            let def = if ad.is_enum() { mkdef(d::VARIANT, ad.variants.nth(*v).bits()) } else { mkdef(d::CTOR, a.bits()) };
            return Ok((g.ctor_fn(def), args));
        }
        let f = self.fn_row(id)?;
        if g.fns[f].np as usize != args.len() {
            return Err(format!("fn {} has {} parameters, not {}", self.path(Item::Function(id)), g.fns[f].np, args.len()));
        }
        Ok((f, args))
    }
    fn closure(&mut self, id: ids::ClosureId) -> Res<Ty> {
        self.clos.get(&id).copied().ok_or_else(|| "a closure that no instruction makes".into())
    }
    fn assoc(&mut self, id: ids::AssocId, args: &[Ty]) -> Res<Ty> {
        let g = self.fx.g;
        let a = self.w.w.assoc(id).ok_or("an associated type that nobody knows")?;
        let name = split(self.path(Item::Assoc(id))).1;
        let x = &g.traits[self.trait_(a.of)?];
        let item = (0..x.nt).map(|i| x.t0.nth(i)).find(|i| g.name(g.atys[*i].name) == name).ok_or("associated type")?;
        let t = g.intern(Tk::Proj(item, if args.len() == 1 { args[0] } else { g.intern_tuple(args) }));
        let t = self.fx.nz(t);
        if t.is_local() { Err("an associated type that stays open".into()) } else { Ok(t) }
    }
    fn opaque(&mut self, _: ids::OpaqueId, _: &[Ty]) -> Res<Ty> {
        Err("impl Trait in a result".into())
    }
}
impl<'g> Fx<'g> {
    /// The body that the world has for fn `f`.
    pub(super) fn s_body_of(&mut self, w: &'static World, f: FnId) -> Option<BodyId> {
        let g = self.g;
        if with(g, |n| n.bodies.is_none()) {
            let mut all = HashMap::new();
            let clos = HashMap::new();
            for b in w.bodies() {
                if w.bodies[b.index()].owner != Of::Fn {
                    continue;
                }
                let id = ids::FnId(w.items_of_bodies[b.index()].0);
                let mut here = Here { fx: self, w, clos: &clos };
                match here.fn_row(id) {
                    Ok(f) => {
                        if let Some(b) = all.insert(f, b) {
                            eprintln!("SLICE two bodies for {}: {}", g.name(g.fns[f].name), w.name_of(b));
                        }
                    }
                    // Made by the compiler here, and written out by rustc there.
                    Err(_) if here.is_derived(id) => {}
                    Err(e) => eprintln!("SLICE lost {}: {e}", w.name_of(b)),
                }
            }
            with(g, |n| n.bodies = Some(all));
        }
        with(g, |n| n.bodies.as_ref().and_then(|b| b.get(&f).copied()))
    }
}
