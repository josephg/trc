//! TRIAL of step 2 of `designs/CORE.md`: the door of the new core over today's tables. Each row is made when it is
//! first asked for and stays. Numbers are those of today's rows; what has none there gets one behind them:
//! - fns: behind those of `G::fns` the constructors, first of variants, then of structs;
//! - impls: behind those of `G::timpls` one for each fn and constant, as today's rows don't say which of them share an
//!   impl without a trait; then the derived ones of `Copy` and `Clone`.
//!
//! What it leaves out: lifetimes, also those that `for<..>` binds (`binds_lifetimes`), and which parameters are some.
use crate::glob::*;
use crate::lex::{k, kw, s, Token as _};
use derust_run_world::body as nb;
use derust_run_world::solver as ns;
use nb::door::{Defaults, Door};
use nb::items as bi;
use nb::items::{Def as BDef, Head, Member, ModuleId, Space};
use crate::today_text as text;
use nb::token::{LiteralRead, Symbol, Tok};
use ns::arena::Arena;
use ns::env::Envs;
use ns::heads::Bucket;
use ns::ids;
use ns::items::{self as si, LangAssoc, LangTrait, ParamKind, Scheme, Variance};
use ns::known::{Known, Mode, Rules};
use ns::shared::{Entered, SharedIds};
use ns::solve::Asker;
use ns::term::{FnHeader, Global, Kind, Mutability, Primitive, Term};
use ns::terms::Terms;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::sync::{Mutex, OnceLock};

/// Rows by number, each made once. A crate asks for few of the library's, so they lie in pages that are made when the
/// first of their rows is.
struct Rows<T> {
    pages: Box<[OnceLock<Page<T>>]>,
    /// Those before it are of the library, which is counted.
    own: u32,
}
type Page<T> = Box<[OnceLock<Box<T>>]>;
impl<T> Rows<T> {
    const PAGE: usize = 1 << 6;
    fn new(n: usize) -> Self {
        Self::from(n, 0)
    }
    fn from(n: usize, own: u32) -> Self {
        Rows { pages: (0..n.div_ceil(Self::PAGE)).map(|_| OnceLock::new()).collect(), own }
    }
    fn there(&self, i: u32) -> Option<&T> {
        let i = i as usize;
        self.pages[i / Self::PAGE].get()?[i % Self::PAGE].get().map(|row| &**row)
    }
    #[inline]
    fn get(&self, i: u32, make: impl FnOnce() -> T) -> &T {
        match self.there(i) {
            Some(row) => row,
            None => self.make(i, make),
        }
    }
    #[cold]
    fn make(&self, i: u32, make: impl FnOnce() -> T) -> &T {
        let page = self.pages[i as usize / Self::PAGE].get_or_init(|| (0..Self::PAGE).map(|_| OnceLock::new()).collect());
        page[i as usize % Self::PAGE].get_or_init(|| {
            if *crate::fx::slice::SUM && i < self.own {
                crate::fx::slice::part(16, 1);
            }
            Box::new(crate::fx::slice::row(make))
        })
    }
}
/// The same by another key. Finding takes no lock.
struct Found<K, T> {
    ids: SharedIds,
    all: Arena<(K, T)>,
}
impl<K: Hash + Eq + Copy, T> Found<K, T> {
    fn new() -> Self {
        Found { ids: SharedIds::new(), all: Arena::new(0) }
    }
    fn get(&self, key: K, make: impl FnOnce() -> T) -> &T {
        let hash = Bh.hash_one(key);
        let same = |i| self.all.get(i).0 == key;
        let i = self.ids.find(hash, same).unwrap_or_else(|| {
            // Not within `enter`, as it may ask for others. Of two that make the same, one is not used.
            let i = self.all.push((key, crate::fx::slice::row(make)));
            let (Entered::New(i) | Entered::There(i)) = self.ids.enter(hash, same, || i);
            i
        });
        &self.all.get(i).1
    }
}

/// What a body is told beside `bi::Body`.
pub struct Scope {
    module: ModId,
    /// Blocks in the body that have items, in the order of the text.
    blocks: Vec<ModId>,
    /// Parameters and `Self`.
    names: Vec<(Space, Symbol, BDef)>,
    /// The trait that it is in, or that its impl is of.
    own: Option<TraitId>,
}

pub struct Today {
    terms: Global,
    envs: Envs,
    known: [Known; Known::TABLES],
    lang: si::Lang,
    body_lang: bi::Lang,
    sees: ids::Crates,
    numbers: Found<u32, String>,
    defaults: Found<(Defaults, u32), Option<Scheme>>,
    /// Those that the crate has turned on.
    features: OnceLock<std::collections::HashSet<String>>,
    edition: u32,

    /// How many rows there were when the bodies began.
    nf: u32,
    nc: u32,
    nv: u32,
    na: u32,
    ni: u32,
    /// By trait: some impl of it is for some of the types of another one.
    special: Vec<bool>,

    by_type: Found<Ty, Term>,
    dyns: Mutex<HashMap<Term, Ty, Bh>>,
    kinds: Rows<Vec<(u32, ParamKind)>>,
    straits: Rows<si::Trait>,
    sassocs: Rows<si::Assoc>,
    sadts: Rows<si::Adt>,
    sopaques: Rows<si::Opaque>,
    sfns: Rows<si::FnItem>,
    simpls: Rows<si::Impl>,
    buckets: Found<(ids::TraitId, Option<Head>), Bucket>,
    fns: Rows<bi::Func>,
    adts: Rows<bi::Adt>,
    traits: Rows<bi::Trait>,
    consts: Rows<bi::Const>,
    aliases: Rows<bi::Alias>,
    inherents: Rows<bi::Inherent>,
    inherent: Found<(Head, Symbol), Vec<Member>>,
    in_scope: Found<(u32, u32, Symbol), Vec<ids::TraitId>>,
    bodies: Rows<bi::Body>,
    scopes: Rows<Scope>,
}

const PRIMITIVES: [(Ty, Primitive); 20] = [
    (t::NEVER, Primitive::Never),
    (t::BOOL, Primitive::Bool),
    (t::CHAR, Primitive::Char),
    (t::STR, Primitive::Str),
    (t::I8, Primitive::I8),
    (t::I16, Primitive::I16),
    (t::I32, Primitive::I32),
    (t::I64, Primitive::I64),
    (t::I128, Primitive::I128),
    (t::ISIZE, Primitive::Isize),
    (t::U8, Primitive::U8),
    (t::U16, Primitive::U16),
    (t::U32, Primitive::U32),
    (t::U64, Primitive::U64),
    (t::U128, Primitive::U128),
    (t::USIZE, Primitive::Usize),
    (t::F16, Primitive::F16),
    (t::F32, Primitive::F32),
    (t::F64, Primitive::F64),
    (t::F128, Primitive::F128),
];
/// `#[rustc_promotable]`, by name: today's tables don't keep it.
const PROMOTABLE: &[&str] = &["align_of", "size_of", "max_value", "min_value", "null", "null_mut", "without_provenance",
    "without_provenance_mut", "dangling", "dangling_mut", "new"];

fn same(term: Term) -> Scheme {
    Scheme { erased: term, written: term }
}

impl Today {
    fn new(g: &G) -> Today {
        // Nine crates have come to a term for each 30 of their tokens, small ones to more.
        let terms = Global::with_room((own_tokens(g) / 24).max(1 << 11));
        let say = |what: &str, at: &mut std::time::Instant| {
            if std::env::var_os("CORE_TIME").is_some() {
                eprintln!("CORE   {what} {:.2} ms", at.elapsed().as_secs_f64() * 1e3);
            }
            *at = std::time::Instant::now();
        };
        let mut at = std::time::Instant::now();
        let mut special = vec![false; g.traits.len()];
        for i in g.all_impls() {
            let im = &g.timpls[i];
            special[im.tr.row()] |= im.par.is_some() && is_listed(g, im);
        }
        let sized = g.lang_trait(La::TSIZED).map(|t| ids::TraitId(t.bits()));
        let lang = si::Lang {
            sized,
            copy: Some(ids::TraitId(COPY.bits())),
            future: g.lang_trait(La::FUTURE).map(|t| ids::TraitId(t.bits())),
            dyn_metadata: Some(g.lang[La::DYNMETA as usize].peek()).filter(|n| *n != 0).map(ids::AdtId),
        };
        say("impls beside others", &mut at);
        let body_lang = bi::Lang::by_path(|path| find_path(g, path)).unwrap_or_else(|p| {
            eprintln!("CORE no {p}");
            bi::Lang::by_path(|path| Some(find_path(g, path).unwrap_or(0))).unwrap()
        });
        let (nf, nc, nv, na, ni) =
            (g.fns.len() as u32, g.consts.len() as u32, g.variants.len() as u32, g.adts.len() as u32, g.timpls.len() as u32);
        say("items of the language, by path", &mut at);
        let nt = g.traits.len();
        let made = Today {
            envs: Envs::new(&terms, sized),
            terms,
            known: Known::tables(),
            lang,
            body_lang,
            sees: [ids::CrateId(0), ids::CrateId(1)].into_iter().collect(),
            numbers: Found::new(),
            defaults: Found::new(),
            features: OnceLock::new(),
            edition: g.crates.last().and_then(|c| c.edition.parse().ok()).unwrap_or(2021),
            nf,
            nc,
            nv,
            na,
            ni,
            special,
            by_type: Found::new(),
            dyns: Mutex::default(),
            kinds: Rows::from(na as usize, g.base.adts.bits()),
            straits: Rows::from(nt, g.base.traits.bits()),
            sassocs: Rows::from(g.atys.len(), g.base.atys.bits()),
            sadts: Rows::from(na as usize, g.base.adts.bits()),
            sopaques: Rows::from(g.atys.len(), g.base.atys.bits()),
            sfns: Rows::from((nf + nv + na) as usize, g.base.fns.bits()),
            simpls: Rows::from((ni + nf + nc + 2 * na) as usize, g.base.timpls.bits()),
            buckets: Found::new(),
            fns: Rows::from((nf + nv + na) as usize, g.base.fns.bits()),
            adts: Rows::from(na as usize, g.base.adts.bits()),
            traits: Rows::from(nt, g.base.traits.bits()),
            consts: Rows::from(nc as usize, g.base.consts.bits()),
            aliases: Rows::from(g.aliases.len(), g.base.aliases.bits()),
            inherents: Rows::from((nf + nc) as usize, g.base.fns.bits()),
            inherent: Found::new(),
            in_scope: Found::new(),
            bodies: Rows::new(nf as usize),
            scopes: Rows::new(nf as usize),
        };
        say("empty tables", &mut at);
        made
    }
    /// `n` as a text: how a field of a tuple is named.
    pub fn number_text(&self, n: u32) -> &str {
        self.numbers.get(n, || n.to_string())
    }
    /// How many terms and answers there are.
    pub fn sizes(&self) -> (u32, usize) {
        (self.terms.len(), self.known.iter().map(Known::len).sum())
    }
    pub fn dyn_type(&self, term: Term) -> Option<Ty> {
        self.dyns.lock().unwrap().get(&term).copied()
    }
    /// What a constructor makes.
    pub fn constructor(&self, g: &G, id: ids::FnId) -> Option<Def> {
        let v = id.0.checked_sub(self.nf)?;
        Some(if v < self.nv { mkdef(d::VARIANT, v) } else { g_ctor(g, v - self.nv) })
    }
}
/// How many tokens the crate has.
pub fn own_tokens(g: &G) -> usize {
    g.files.all().into_iter().filter(|c| c.base >= g.base.tok).map(|c| c.n as usize).sum()
}
/// Whether the solver may find this impl.
fn is_listed(g: &G, im: &TImpl) -> bool {
    !(im.part || im.shown || im.neg && !g.is_auto(im.tr))
}
fn g_ctor(_: &G, adt: u32) -> Def {
    mkdef(d::CTOR, adt)
}

/// The trait or type with this path: by its name and the module it stands in.
fn find_path(g: &G, path: &str) -> Option<u32> {
    let by_lang = |l: La| Some(g.lang[l as usize].peek()).filter(|n| *n != 0);
    match path {
        "core::marker::Copy" => return Some(COPY.bits()),
        "core::clone::Clone" => return Some(CLONE.bits()),
        "core::ops::drop::Drop" => return Some(DROP.bits()),
        "core::ops::function::FnOnce" => return Some(FNONCE.bits()),
        "core::ops::function::FnMut" => return Some(FNMUT.bits()),
        "core::ops::function::Fn" => return Some(FN.bits()),
        "core::marker::Sized" => return by_lang(La::TSIZED),
        "alloc::boxed::Box" => return by_lang(La::BOX),
        _ => {}
    }
    let (home, name) = path.rsplit_once("::")?;
    let sym = g.syms.find(name)?;
    let is_home = |m: ModId| g.in_lib(m) && g.path_of(g.real(m)) == home;
    (0..g.traits.len())
        .map(TraitId::new)
        .find(|t| g.traits[*t].name == sym && is_home(g.traits[*t].module))
        .map(|t| t.bits())
        .or_else(|| {
            let mut all = (0..g.adts.len()).map(AdtId::new);
            all.find(|a| g.adts[*a].name == sym && is_home(g.adts[*a].module)).map(|a| a.bits())
        })
}

/// Rows of the tables as the new core wants them.
impl G {
    #[inline]
    pub fn today(&self) -> &Today {
        self.today.get_or_init(|| {
            let start = std::time::Instant::now();
            let t = Box::new(Today::new(self));
            crate::fx::slice::part(14, start.elapsed().as_nanos() as u64);
            if std::env::var_os("CORE_TIME").is_some() {
                eprintln!("CORE door {:.2} ms", start.elapsed().as_secs_f64() * 1e3);
            }
            t
        })
    }

    // ---- types

    pub fn term(&self, ty: Ty) -> Term {
        let t = self.today();
        if ty.is_param() && mods(ty) == 0 {
            return t.terms.make(Kind::Param(ty.param_number()), &[]);
        }
        *t.by_type.get(ty, || {
            if *crate::fx::slice::SUM && self.of_library(ty) {
                crate::fx::slice::part(16, 1);
            }
            self.make_term(ty)
        })
    }
    /// Its row was there before this crate.
    fn of_library(&self, ty: Ty) -> bool {
        ty.base().bits() < self.base.tys
    }
    fn terms_of(&self, l: &[Ty]) -> Vec<Term> {
        l.iter().map(|t| self.term(*t)).collect()
    }
    fn make_term(&self, ty: Ty) -> Term {
        let w = &self.today().terms;
        if mods(ty) != 0 {
            let (kind, to) = self.deref(ty);
            let to = self.term(to);
            return match kind {
                REF => w.make(Kind::Ref(Mutability::Not), &[w.erased(), to]),
                MUTREF => w.make(Kind::Ref(Mutability::Mut), &[w.erased(), to]),
                CPTR => w.make(Kind::Pointer(Mutability::Not), &[to]),
                _ => w.make(Kind::Pointer(Mutability::Mut), &[to]),
            };
        }
        if ty == t::UNIT {
            return w.unit();
        }
        match self.tys[ty] {
            Tk::Prim => match PRIMITIVES.iter().find(|p| p.0 == ty) {
                Some(p) => w.primitive(p.1),
                None => w.make(Kind::Other, &[]),
            },
            Tk::Struct(a) | Tk::Enum(a) => w.make(Kind::Adt(ids::AdtId(a.bits())), &[]),
            Tk::App(a, l) => w.make(Kind::Adt(ids::AdtId(a.bits())), &self.terms_of(self.list(l))),
            Tk::Tuple(l) => w.make(Kind::Tuple, &self.terms_of(self.list(l))),
            Tk::Array(of, n) => {
                let n = self.term(self.len_ty(n));
                w.make(Kind::Array, &[self.term(of), n])
            }
            Tk::Slice(of) => w.make(Kind::Slice, &[self.term(of)]),
            Tk::Ptr(to) => self.term(to),
            Tk::Param(n) => w.make(Kind::Param(n), &[]),
            Tk::Proj(it, args) if self.opaque(it) => {
                let l = if args == t::UNIT { vec![] } else { self.terms_of(self.tuple_of(args)) };
                w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &l)
            }
            Tk::Proj(it, args) => {
                let l = self.proj_args(it, args);
                w.make(Kind::Assoc(ids::AssocId(it.bits())), &l)
            }
            Tk::FnDef(f, args) => {
                let id = match self.fns[f].constructs() {
                    Some(x) => self.ctor_id(x),
                    None => ids::FnId(f.bits()),
                };
                w.make(Kind::Function(id), &self.terms_of(self.tuple_of(args)))
            }
            Tk::FnPtr(l, _) => {
                let (params, ret, how) = self.ptr_sig(l);
                let mut l = self.terms_of(params);
                l.push(self.term(ret));
                let abi = w.text(if how & 1 != 0 { "C" } else { "Rust" });
                w.make(Kind::FnPointer(FnHeader { abi, safe: how & 2 == 0, variadic: how & 4 != 0 }, 0), &l)
            }
            Tk::Val(of, lo, hi) => {
                let size = match of {
                    t::BOOL | t::I8 | t::U8 => 1,
                    t::I16 | t::U16 => 2,
                    t::I32 | t::U32 | t::CHAR => 4,
                    t::I128 | t::U128 => 16,
                    _ => 8,
                };
                let bits = if size == 16 {
                    self.num(Ty::of_bits(lo)) as u64 as u128 | (self.num(Ty::of_bits(hi)) as u64 as u128) << 64
                } else {
                    (lo as u128 | (hi as u128) << 32) & (!0 >> (128 - 8 * size))
                };
                w.make(Kind::Value(w.text(&format!("{bits:x}/{size}"))), &[self.term(of)])
            }
            Tk::Dyn(d, l, _) => {
                let (tr, items, autos) = self.shape(d);
                let l = self.tuple_of(l);
                let (args, values) = l.split_at(l.len() - items.len());
                let mut parts = vec![w.erased()];
                if let Some(tr) = tr {
                    parts.push(w.make(Kind::DynTrait(ids::TraitId(tr.bits()), 0), &self.terms_of(args)));
                    for (it, value) in items.iter().zip(values) {
                        // The arguments of the trait that has the item, which may be one above.
                        let of = self.trait_of(*it);
                        let me = self.dyn_bounds(ty).iter().find(|b| b.tr == of).map(|b| b.args);
                        let mut l = me.map_or(vec![], |a| self.terms_of(&self.trargs(of, &a)[1..]));
                        l.push(self.term(*value));
                        parts.push(w.make(Kind::DynAssoc(ids::AssocId(it.bits()), 0), &l));
                    }
                }
                let mut autos: Vec<TraitId> = autos.to_vec();
                autos.sort_by_key(|a| Door::auto_trait_order(self, ids::TraitId(a.bits())));
                parts.extend(autos.iter().map(|a| w.make(Kind::DynAuto(ids::TraitId(a.bits())), &[])));
                let term = w.make(Kind::Dyn, &parts);
                self.today().dyns.lock().unwrap().entry(term).or_insert(ty);
                term
            }
            Tk::Closure(..) => w.make(Kind::Other, &[]),
        }
    }
    /// The arguments of the trait, then its own.
    fn proj_args(&self, it: ATyId, args: Ty) -> Vec<Term> {
        let (of, own) = self.own_split(it, args);
        let mut l = self.terms_of(self.trargs(self.trait_of(it), &of));
        if self.atys[it].np != 0 {
            l.extend(self.terms_of(self.tuple_of(own)));
        }
        l
    }
    fn identity(&self, n: u32) -> Vec<Term> {
        (0..n).map(|i| self.today().terms.make(Kind::Param(i), &[])).collect()
    }

    // ---- parameters and bounds

    /// Of the lists at these `<`, names and kinds. `me`: the first is the `Self` of a trait.
    fn listed_params(&self, me: bool, lists: &[u32]) -> Vec<(u32, ParamKind)> {
        let mut l = vec![];
        if me {
            l.push((s::SELFTY, ParamKind::Type));
        }
        for q in lists.iter().filter(|q| **q & !GC != 0) {
            self.generics(*q, |sym, at| {
                let is_const = self.tok(at - 1) == kw(s::CONST);
                l.push((sym, if is_const { ParamKind::Const } else { ParamKind::Type }))
            });
        }
        l
    }
    fn adt_kinds(&self, a: AdtId) -> &[(u32, ParamKind)] {
        self.today().kinds.get(a.bits(), || self.listed_params(false, &[self.adts[a].gt]))
    }
    fn only_kinds(l: &[(u32, ParamKind)]) -> Box<[ParamKind]> {
        l.iter().map(|x| x.1).collect()
    }
    /// As what the header of an impl uses parameter `i`.
    fn used_as(&self, ty: Ty, i: u32) -> Option<ParamKind> {
        if mods(ty) != 0 {
            return self.used_as(self.deref(ty).1, i);
        }
        let any = |l: &[Ty]| l.iter().find_map(|t| self.used_as(*t, i));
        match self.tys[ty] {
            Tk::Param(n) => (n == i).then_some(ParamKind::Type),
            Tk::Array(of, n) => match n.ty() {
                Some(n) if n == Ty::param(i) => Some(ParamKind::Const),
                _ => self.used_as(of, i),
            },
            Tk::Slice(of) | Tk::Ptr(of) => self.used_as(of, i),
            Tk::App(a, l) => {
                let l = self.list(l);
                let own = l.iter().position(|t| *t == Ty::param(i));
                own.map(|n| self.adt_kinds(a).get(n).map_or(ParamKind::Type, |x| x.1)).or_else(|| any(l))
            }
            Tk::Tuple(l) => any(self.list(l)),
            Tk::FnPtr(l, _) | Tk::Dyn(_, l, _) => self.used_as(l, i),
            Tk::Proj(it, args) if !self.opaque(it) => {
                let (of, _) = self.own_split(it, args);
                any(self.trargs(self.trait_of(it), &of))
            }
            _ => None,
        }
    }
    fn impl_kinds(&self, i: TImplId) -> Box<[ParamKind]> {
        let im = &self.timpls[i];
        let bounds = self.bounds.slice(im.b0, im.nb as usize);
        let marked = |n: u32| {
            bounds.windows(2).any(|b| b[0].tr == COPY && b[1].tr == CLONE && b[0].args == Ty::param(n) && b[1].args == b[0].args)
        };
        (0..im.np)
            .map(|n| {
                if !marked(n) {
                    return ParamKind::Type;
                }
                let used = self.trargs(im.tr, &im.args).iter().find_map(|t| self.used_as(*t, n));
                used.unwrap_or(ParamKind::Const)
            })
            .collect()
    }
    /// Without the two marks of a constant parameter.
    fn clauses(&self, l: &[Bound], kinds: &[ParamKind], out: &mut Vec<Scheme>) {
        let w = &self.today().terms;
        for b in l {
            let goal = match b.tr.get() {
                Asked::Trait(tr) => {
                    let is_mark = (tr == COPY || tr == CLONE)
                        && b.args.is_param()
                        && kinds.get(b.args.param_number() as usize) == Some(&ParamKind::Const);
                    if is_mark {
                        continue;
                    }
                    w.make(Kind::Trait(ids::TraitId(tr.bits())), &self.terms_of(self.trargs(tr, &b.args)))
                }
                Asked::Item(it) => {
                    let (of, is) = self.pair(b.args);
                    let of = w.make(Kind::Assoc(ids::AssocId(it.bits())), &self.proj_args(it, of));
                    w.make(Kind::Equal, &[of, self.term(is)])
                }
                Asked::Operator(_) => continue,
            };
            if !out.iter().any(|c| c.erased == goal) {
                out.push(same(goal));
            }
        }
    }
    /// With all that the traits in them demand of `Self`, also of its associated types.
    fn elaborated(&self, l: Vec<Scheme>) -> Vec<Scheme> {
        let w = &self.today().terms;
        // Most have nothing above them.
        let mut asker = None;
        let (mut all, mut next) = (l, 0);
        while let Some(goal) = all.get(next).map(|c| c.erased) {
            next += 1;
            let Kind::Trait(id) = w.kind(goal) else { continue };
            let args = w.children(goal);
            for c in &si::Items::trait_(self, id).expect("each has a row").supers {
                let asker = asker.get_or_insert_with(|| Asker::new(self, Rules::Old, Mode::Check));
                let c = same(asker.instantiate(*c, args));
                if !all.contains(&c) {
                    all.push(c);
                }
            }
        }
        all
    }
    fn is_sized(&self, ty: Term) -> Option<Scheme> {
        let t = self.today();
        Some(same(t.terms.make(Kind::Trait(t.lang.sized?), &[ty])))
    }
    /// `T: Sized` for the parameters that have it: `relaxed` has a bit for each that has not.
    fn sized_params(&self, kinds: &[ParamKind], relaxed: u64, out: &mut Vec<Scheme>) {
        for n in self.sized_numbers(kinds, relaxed) {
            out.extend(self.is_sized(self.today().terms.make(Kind::Param(n), &[])));
        }
    }
    fn sized_numbers(&self, kinds: &[ParamKind], relaxed: u64) -> Vec<u32> {
        let has = |n: &u32| kinds[*n as usize] == ParamKind::Type && (*n >= 64 || relaxed >> n & 1 == 0);
        (0..kinds.len() as u32).filter(has).collect()
    }
    fn trait_ready(&self, tr: TraitId) -> Trait {
        if self.traits[tr].state == BoundsAre::Unread {
            crate::decls::trait_bounds(self, tr);
        }
        self.traits[tr]
    }
    /// Which of its parameters may have no size.
    fn relaxed_params(&self, f: FnId) -> u64 {
        let fun = &self.fns[f];
        if f < NBF {
            return u64::MAX;
        }
        let said = match fun.of_trait() {
            Some(t) if !fun.derived() => (!fun.sized && !self.self_sized(t)) as u64,
            _ if fun.home.is_impl() => self.timpls[fun.home.expect_impl()].rlx,
            _ => 0,
        };
        // Constructors have numbers of their own here.
        if fun.derived() {
            return said;
        }
        let (relaxed, sized) = self.relaxed_read(fun);
        (said | relaxed) & !sized
    }
    fn relaxed_type(&self, a: AdtId) -> u64 {
        let x = &self.adts[a];
        if x.gt & !GC == 0 {
            return 0;
        }
        (0..x.np.min(64)).filter(|i| crate::fx::relaxed(self, a, *i)).map(|i| 1 << i).sum()
    }

    // ---- numbers

    fn ctor_id(&self, x: Def) -> ids::FnId {
        let t = self.today();
        ids::FnId(if dk(x) == d::VARIANT { t.nf + di(x) as u32 } else { t.nf + t.nv + di(x) as u32 })
    }
    fn fn_impl(&self, f: FnId) -> ids::ImplId {
        ids::ImplId(self.today().ni + f.bits())
    }
    fn const_impl(&self, c: ConstId) -> ids::ImplId {
        ids::ImplId(self.today().ni + self.today().nf + c.bits())
    }
    fn derived_impl(&self, a: AdtId, tr: TraitId) -> ids::ImplId {
        let t = self.today();
        ids::ImplId(t.ni + t.nf + t.nc + 2 * a.bits() + tr.bits())
    }
    fn crate_no(is_own: bool) -> ids::CrateId {
        ids::CrateId(is_own as u32)
    }
    /// What today's definition `x` is for a body.
    fn body_def(&self, x: Def, space: Space) -> Option<BDef> {
        Some(match dk(x) {
            d::MOD => BDef::Module(ModuleId(di(x) as u32)),
            d::TYPE => {
                let ty = x.ty();
                match (mods(ty), self.tys[ty.base()]) {
                    (0, Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, _)) => BDef::Adt(ids::AdtId(a.bits())),
                    _ => BDef::Type(same(self.term(ty))),
                }
            }
            d::CTOR => BDef::Adt(ids::AdtId(di(x) as u32)),
            d::VARIANT => {
                let v = VariantId::of(x);
                let a = self.variants[v].adt;
                BDef::Variant(ids::AdtId(a.bits()), v.behind(self.adts[a].variants))
            }
            d::ALIAS => BDef::Alias(ids::AliasId(di(x) as u32)),
            d::FN => BDef::Fn(ids::FnId(di(x) as u32)),
            d::CONST => BDef::Const(ids::ConstId(di(x) as u32)),
            d::TRAIT if space == Space::Types => BDef::Trait(ids::TraitId(di(x) as u32)),
            _ => return None,
        })
    }

    /// Before a body is read: what only its reader knows. `names`: parameters by symbol, each with its number and
    /// whether it is a constant.
    pub fn enter_body(&self, f: FnId, names: &[(u32, u32, Option<Ty>)], env: &[Bound], ptys: &[Ty], ret: Ty, me: Ty) -> Option<bi::BodyId> {
        let t = self.today();
        let id = bi::BodyId(f.bits());
        if t.bodies.there(f.bits()).is_some() {
            return Some(id);
        }
        let fun = &self.fns[f];
        let (open, patterns) = (fun.body(), self.param_patterns(fun.sig)?);
        let params: Vec<bi::Param> =
            patterns.into_iter().zip(ptys).map(|(pattern, ty)| bi::Param { pattern, ty: same(self.term(*ty)) }).collect();
        if params.len() != ptys.len() {
            return None;
        }
        let kinds: Box<[ParamKind]> =
            names.iter().map(|n| if n.2.is_some() { ParamKind::Const } else { ParamKind::Type }).collect();
        let mut scope = Scope { module: fun.module, blocks: vec![], names: vec![], own: None };
        for (sym, n, is) in names {
            let sym = text::name(*sym);
            match is {
                Some(_) => scope.names.push((Space::Values, sym, BDef::ConstParam(*n))),
                None => scope.names.push((Space::Types, sym, BDef::Param(*n))),
            }
        }
        if me != Ty::NONE {
            let sym = text::name(s::SELFTY);
            let me = self.term(me);
            scope.names.push((Space::Types, sym, BDef::Type(same(me))));
            scope.names.push((Space::Values, sym, BDef::SelfCtor(me)));
        }
        if fun.inner {
            let body = fun.body();
            let last = body + self.tok(body).payload();
            scope.blocks = self.own_modules().filter(|m| self.modules[*m].block && (body..=last).contains(&self.modules[*m].tok)).collect();
        }
        let mut own_trait = None;
        if let Some(im) = fun.home.as_impl() {
            let im = &self.timpls[im];
            let of = ids::TraitId(im.tr.bits());
            own_trait = Some((of, t.terms.make(Kind::Trait(of), &self.terms_of(self.trargs(im.tr, &im.args)))));
            scope.own = Some(im.tr);
        } else {
            scope.own = fun.of_trait();
        }
        // Bounds in scope, with all that stands above them.
        let mut said = vec![];
        self.clauses(env, &kinds, &mut said);
        self.sized_params(&kinds, self.relaxed_params(f), &mut said);
        let start = std::time::Instant::now();
        let all = self.elaborated(said);
        let env = t.envs.add(&t.terms, all);
        if *crate::fx::slice::SUM {
            crate::fx::slice::part(15, start.elapsed().as_nanos() as u64);
        }
        let body = bi::Body {
            owner: bi::Owner::Fn,
            scope: bi::ScopeId(f.bits()),
            toks: open..open + self.tok(open).payload() + 1,
            params,
            ret: same(self.term(ret)),
            env,
            outlives: vec![],
            generics: bi::Generics { kinds, outer: fun.nig as usize, unnamed: 0 },
            own_trait,
            own: vec![],
            const_params: names.iter().filter_map(|n| Some((n.1, self.term(n.2?)))).collect(),
            closures: vec![],
        };
        t.scopes.get(f.bits(), || scope);
        t.bodies.get(f.bits(), || body);
        Some(id)
    }
}

impl si::Items for G {
    fn terms(&self) -> &Global {
        &self.today().terms
    }
    fn envs(&self) -> &Envs {
        &self.today().envs
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        &self.today().known[Known::index(rules, mode)]
    }
    fn trait_(&self, id: ids::TraitId) -> Option<&si::Trait> {
        Some(self.today().straits.get(id.0, || {
            let tr = TraitId::at(id.0);
            let x = self.trait_ready(tr);
            let kinds = Self::only_kinds(&self.listed_params(true, &[x.gt]));
            let la = x.lang.get();
            let lang = match tr {
                COPY => Some(LangTrait::Copy),
                CLONE => Some(LangTrait::Clone),
                FNONCE => Some(LangTrait::Fn(si::ClosureKind::FnOnce)),
                FNMUT => Some(LangTrait::Fn(si::ClosureKind::FnMut)),
                FN => Some(LangTrait::Fn(si::ClosureKind::Fn)),
                _ => match la {
                    Some(La::TSIZED) => Some(LangTrait::Sized),
                    Some(La::MSIZED | La::PSIZED) => Some(LangTrait::MetaSized),
                    Some(La::FUTURE) => Some(LangTrait::Future),
                    Some(La::ITERATOR) => Some(LangTrait::Iterator),
                    Some(La::FUSED) => Some(LangTrait::FusedIterator),
                    Some(La::AITER) => Some(LangTrait::AsyncIterator),
                    Some(La::COROUTINE) => Some(LangTrait::Coroutine),
                    Some(La::DISCR) => Some(LangTrait::DiscriminantKind),
                    Some(La::POINTEE) => Some(LangTrait::Pointee),
                    Some(La::TUPLE) => Some(LangTrait::Tuple),
                    Some(La::FNPTR) => Some(LangTrait::FnPtr),
                    Some(La::DESTRUCT) => Some(LangTrait::Destruct),
                    Some(La::UNSIZE) => Some(LangTrait::Unsize),
                    Some(La::TRANSMUTE) => Some(LangTrait::Transmute),
                    Some(La::TRYDYN) => Some(LangTrait::TryAsDyn),
                    Some(La::UNPIN) => Some(LangTrait::Unpin),
                    _ => None,
                },
            };
            let mut supers = vec![];
            self.clauses(self.bounds.slice(x.b0, x.ns as usize), &kinds, &mut supers);
            if x.sized {
                supers.extend(self.is_sized(self.today().terms.make(Kind::Param(0), &[])));
            }
            let mut clauses = supers.clone();
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
            let relaxed = |i: u32| x.gt & !GC != 0 && crate::fx::relaxed_in(self, x.gt, 0, i);
            let relaxed = (1..kinds.len().min(64) as u32).filter(|i| relaxed(i - 1)).fold(1, |r, i| r | 1 << i);
            self.sized_params(&kinds, relaxed, &mut clauses);
            let is_sized = matches!(lang, Some(LangTrait::Sized | LangTrait::MetaSized));
            let is_auto = x.auto && lang != Some(LangTrait::FnPtr);
            si::Trait {
                is_auto,
                is_coinductive: is_auto || is_sized || x.is_coinductive(),
                is_marker: x.may_overlap(),
                is_implicit: is_sized
                    || matches!(
                        lang,
                        Some(
                            LangTrait::Tuple
                                | LangTrait::Pointee
                                | LangTrait::DiscriminantKind
                                | LangTrait::Destruct
                                | LangTrait::FnPtr
                                | LangTrait::Unsize
                        )
                    ),
                is_fundamental: is_sized || matches!(lang, Some(LangTrait::Fn(_))),
                is_dyn_compatible: true,
                is_alias: x.is_alias(),
                lang,
                params: kinds,
                supers,
                clauses,
                items: x.t0.run(x.nt).map(|i| ids::AssocId(i.bits())).collect(),
            }
        }))
    }
    fn assoc(&self, id: ids::AssocId) -> Option<&si::Assoc> {
        let it = ATyId::at(id.0);
        if self.opaque(it) {
            return None;
        }
        Some(self.today().sassocs.get(id.0, || {
            let of = self.trait_of(it);
            let tr = self.trait_ready(of);
            let x = &self.atys[it];
            let mut kinds = self.listed_params(true, &[tr.gt]);
            kinds.extend(self.listed_params(false, &[x.gt]));
            let kinds = Self::only_kinds(&kinds);
            let w = &self.today().terms;
            let mut all = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut all);
            let me = w.make(Kind::Assoc(id), &self.identity(kinds.len() as u32));
            if !x.rlx {
                all.extend(self.is_sized(me));
            }
            let all = self.elaborated(all);
            // About the type itself, or about one within it.
            let about = |c: &Scheme| {
                let k = w.children(c.erased)[0];
                if w.kind(c.erased) == Kind::Equal { w.children(k)[0] == me } else { k == me }
            };
            let (bounds, inner_bounds) = all.into_iter().partition(about);
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(x.w0, x.nw as usize), &kinds, &mut clauses);
            let lang = if it == OUTPUT {
                Some(LangAssoc::FnOnceOutput)
            } else {
                match tr.lang.get() {
                    Some(La::FUTURE) => Some(LangAssoc::FutureOutput),
                    Some(La::POINTEE) => Some(LangAssoc::Metadata),
                    Some(La::DISCR) => Some(LangAssoc::Discriminant),
                    Some(La::COROUTINE) if it == tr.t0 => Some(LangAssoc::CoroutineYield),
                    Some(La::COROUTINE) => Some(LangAssoc::CoroutineReturn),
                    _ => None,
                }
            };
            si::Assoc { of: ids::TraitId(of.bits()), lang, is_type: true, params: kinds, bounds, inner_bounds, clauses }
        }))
    }
    fn adt(&self, id: ids::AdtId) -> Option<&si::Adt> {
        Some(self.today().sadts.get(id.0, || {
            let a = AdtId::at(id.0);
            let x = &self.adts[a];
            let kinds = Self::only_kinds(self.adt_kinds(a));
            let mut fields: Vec<Scheme> = vec![];
            for f in self.fields.slice(x.f0, x.nf as usize) {
                let f = same(self.term(f.ty));
                if !fields.contains(&f) {
                    fields.push(f);
                }
            }
            let last = if x.kind == Form::Enum || x.nfields == 0 {
                None
            } else {
                Some(same(self.term(self.fields[x.fields.nth(x.nfields - 1)].ty)))
            };
            let tail = x.tail;
            let may = last.is_some()
                && mods(tail) == 0
                && (tail == t::STR || matches!(self.tys[tail], Tk::Param(_) | Tk::Proj(..) | Tk::Slice(_) | Tk::Dyn(..)));
            let sized = may.then(|| same(self.term(tail)));
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
            self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
            si::Adt {
                is_struct: !x.is_enum(),
                is_phantom: x.is(La::PHANTOM),
                is_manually_drop: x.is(La::MANUALLY),
                has_unsafe_fields: false,
                is_fundamental: x.is(La::BOX) || x.is(La::PIN),
                variances: kinds
                    .iter()
                    .map(|k| if *k == ParamKind::Const { Variance::Invariant } else { Variance::Covariant })
                    .collect(),
                params: kinds,
                sized,
                meta_sized: sized,
                discriminant: x.is_enum().then(|| self.term(x.int_type().unwrap_or(t::ISIZE))),
                last,
                fields,
                clauses,
            }
        }))
    }
    fn opaque(&self, id: ids::OpaqueId) -> Option<&si::Opaque> {
        let it = ATyId::at(id.0);
        if !G::opaque(self, it) {
            return None;
        }
        Some(self.today().sopaques.get(id.0, || {
            let x = &self.atys[it];
            let w = &self.today().terms;
            let mut bounds = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &[], &mut bounds);
            // All of them name it with the parameters of its fn.
            let me = bounds.first().map(|c| {
                let k = w.children(c.erased)[0];
                if w.kind(c.erased) == Kind::Equal { w.children(k)[0] } else { k }
            });
            if let Some(me) = me.filter(|_| x.has_size) {
                bounds.extend(self.is_sized(me));
            }
            let bounds = self.elaborated(bounds);
            si::Opaque { hidden: None, bounds, inner_bounds: vec![], clauses: vec![] }
        }))
    }
    fn signature(&self, id: ids::FnId) -> Option<&si::FnItem> {
        Some(self.today().sfns.get(id.0, || {
            let f = Door::func(self, id);
            let w = &self.today().terms;
            let mut l = f.params.clone();
            l.push(f.ret);
            let header = FnHeader { abi: w.text("Rust"), safe: true, variadic: f.variadic };
            let mut clauses = f.needs.clone();
            for n in &f.sized {
                clauses.extend(self.is_sized(w.make(Kind::Param(*n), &[])));
            }
            let is_callable = id.0 >= self.today().nf || {
                let fun = &self.fns[FnId::at(id.0)];
                !fun.unsaf && !fun.feat
            };
            si::FnItem { is_callable, signature: same(w.make(Kind::FnPointer(header, 0), &l)), clauses }
        }))
    }
    fn coroutine(&self, _: ids::CoroutineId) -> Option<&si::Coroutine> {
        None
    }
    fn impl_(&self, id: ids::ImplId) -> &si::Impl {
        let t = self.today();
        t.simpls.get(id.0, || {
            let w = &t.terms;
            if let Some(n) = id.0.checked_sub(t.ni + t.nf + t.nc) {
                // `#[derive(Copy)]`, `#[derive(Clone)]`.
                let (a, tr) = (AdtId::at(n / 2), TraitId::at(n % 2));
                let x = &self.adts[a];
                let kinds = Self::only_kinds(self.adt_kinds(a));
                let of = ids::TraitId(tr.bits());
                let own = self.identity(x.np);
                let me = w.make(Kind::Adt(ids::AdtId(a.bits())), &own);
                let mut clauses = vec![];
                self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
                self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
                let types = own.iter().zip(&kinds).filter(|x| *x.1 == ParamKind::Type).map(|x| *x.0);
                let asks = self.list(x.asks).iter().map(|ty| self.term(*ty));
                clauses.extend(types.chain(asks).map(|ty| same(w.make(Kind::Trait(of), &[ty]))));
                return si::Impl {
                    krate: Self::crate_no(a >= self.base.adts),
                    of,
                    is_negative: false,
                    is_default: false,
                    is_for_unsized: false,
                    params: kinds,
                    head: same(w.make(Kind::Trait(of), &[me])),
                    clauses,
                    wider: vec![],
                    values: Default::default(),
                };
            }
            let i = TImplId::at(id.0);
            let im = &self.timpls[i];
            let tr = self.trait_ready(im.tr);
            let kinds = self.impl_kinds(i);
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(im.b0, im.nb as usize), &kinds, &mut clauses);
            self.sized_params(&kinds, im.rlx_said(), &mut clauses);
            let mut wider = vec![];
            let mut up = im.par.get();
            while let Some(w) = up {
                wider.push(ids::ImplId(w.bits()));
                up = self.timpls[w].par.get();
            }
            let mut l: Vec<(ids::AssocId, si::AssocValue)> = vec![];
            for n in 0..tr.nt {
                let it = tr.t0.nth(n);
                let at = im.items + tr.nf + tr.nc + n;
                let own = if im.items == 0 { ImplItem::NONE } else { self.iitems[at as usize] };
                let is_final = !im.dfl || self.iitems[(at + tr.nf + tr.nc + tr.nt) as usize] != ImplItem::DEFAULT;
                let value = if own.is_some() {
                    Some(same(self.term(own.ty())))
                } else {
                    let inherited = wider.iter().find_map(|w| {
                        let w = &self.timpls[TImplId::at(w.0)];
                        (w.items != 0 && self.iitems[(w.items + tr.nf + tr.nc + n) as usize].is_some()).then_some(())
                    });
                    // One of a wider impl speaks of that one's parameters.
                    if inherited.is_some() {
                        continue;
                    }
                    self.atys[it].hid.get().map(|ty| same(self.term(self.subst(ty, self.trargs(im.tr, &im.args)))))
                };
                l.push((ids::AssocId(it.bits()), si::AssocValue { value, is_final, is_own: own.is_some() }));
            }
            let of = ids::TraitId(im.tr.bits());
            let head = self.terms_of(self.trargs(im.tr, &im.args));
            si::Impl {
                krate: Self::crate_no(i >= self.base.timpls),
                of,
                is_negative: im.neg,
                is_default: false,
                is_for_unsized: false,
                params: kinds,
                head: same(w.make(if im.neg { Kind::NotTrait(of) } else { Kind::Trait(of) }, &head)),
                clauses,
                wider,
                values: l.into_iter().collect(),
            }
        })
    }
    fn impls(&self, of: ids::TraitId, head: Option<Head>) -> &Bucket {
        let t = self.today();
        t.buckets.get((of, head), || {
            let tr = TraitId::at(of.0);
            let old = match head {
                None => Some(ANY),
                Some(Head::Primitive(p)) => PRIMITIVES.iter().find(|x| x.1 == p).map(|x| x.0.bits()),
                Some(Head::Adt(a)) => Some(self.adts[AdtId::at(a.0)].ty.bits()),
                Some(Head::Array) => Some(1 << 25),
                Some(Head::Slice) => Some(1 << 25 | 1),
                Some(Head::Ref(Mutability::Not)) => Some(1 << 25 | 2 + REF),
                Some(Head::Ref(Mutability::Mut)) => Some(1 << 25 | 2 + MUTREF),
                Some(Head::Pointer(Mutability::Not)) => Some(1 << 25 | 2 + CPTR),
                Some(Head::Pointer(Mutability::Mut)) => Some(1 << 25 | 2 + MPTR),
                Some(Head::Tuple(0)) => Some(t::UNIT.bits()),
                Some(Head::Tuple(n)) => Some(1 << 24 | n as u32),
                Some(Head::FnPointer(..)) => Some(1 << 25 | 9),
                Some(Head::Function(_) | Head::Closure(_)) => Some(1 << 25 | 10),
                Some(Head::Dyn(_)) => Some(1 << 25 | 11),
                Some(_) => None,
            };
            let mut b = Bucket::default();
            let terms = Terms::new(&t.terms);
            let mut l = vec![];
            let mut next = old.and_then(|h| self.first_impl(tr, h & !HEAD));
            while let Some(i) = next {
                if is_listed(self, &self.timpls[i]) {
                    l.push(i);
                }
                next = self.next_impl(i);
            }
            l.sort_unstable();
            for i in l {
                let id = ids::ImplId(i.bits());
                let head = si::Items::impl_(self, id).head.erased;
                b.add(&terms, head, id);
            }
            if let (COPY | CLONE, Some(Head::Adt(a))) = (tr, head) {
                let a = AdtId::at(a.0);
                if self.adts[a].derive >> tr.bits() & 1 != 0 {
                    let id = self.derived_impl(a, tr);
                    let head = si::Items::impl_(self, id).head.erased;
                    b.add(&terms, head, id);
                }
            }
            b
        })
    }
    fn has_special(&self, of: ids::TraitId) -> bool {
        self.today().special[of.0 as usize]
    }
    fn lang(&self) -> &si::Lang {
        &self.today().lang
    }
    fn crate_of(&self, item: ids::Item) -> ids::CrateId {
        let b = &self.base;
        Self::crate_no(match item {
            ids::Item::Trait(i) => i.0 >= b.traits.bits(),
            ids::Item::Assoc(i) => i.0 >= b.atys.bits(),
            ids::Item::Opaque(i) => i.0 >= b.atys.bits(),
            ids::Item::Adt(i) => i.0 >= b.adts.bits(),
            ids::Item::Function(i) => i.0 >= b.fns.bits(),
            ids::Item::Impl(i) => i.0 >= b.timpls.bits(),
            _ => true,
        })
    }
    fn name(&self, item: ids::Item) -> String {
        match item {
            ids::Item::Trait(i) => G::name(self, self.traits[TraitId::at(i.0)].name).into(),
            ids::Item::Adt(i) => G::name(self, self.adts[AdtId::at(i.0)].name).into(),
            ids::Item::Assoc(i) => G::name(self, self.atys[ATyId::at(i.0)].name).into(),
            ids::Item::Function(i) if i.0 < self.today().nf => G::name(self, self.fns[FnId::at(i.0)].name).into(),
            _ => format!("{item:?}"),
        }
    }
}

impl G {
    /// The feature that an attribute `unstable` names.
    fn feature_of(&self, attribute: Option<(u32, u32)>) -> Option<Symbol> {
        crate::stability::feature_named(self, attribute?).map(text::literal)
    }
    fn needs_of(&self, l: &[Bound], kinds: &[ParamKind]) -> Vec<Scheme> {
        let mut out = vec![];
        self.clauses(l, kinds, &mut out);
        out
    }
    fn trait_of_scope(&self, of: &Scope, tr: TraitId) -> bool {
        let seen = |m: ModId| self.scoped(m, SCOPE | tr.bits(), 0).is_some();
        tr <= CLONE || Some(tr) == of.own || seen(of.module) || of.blocks.iter().any(|m| seen(*m))
    }
}

impl G {
    fn make_default(&self, item: Defaults, param: u32) -> Option<Scheme> {
        let (gt, module, me) = match item {
            Defaults::Adt(a) => {
                let x = &self.adts[AdtId::at(a.0)];
                (x.gt, x.module, None)
            }
            Defaults::Trait(tr) => {
                let x = &self.traits[TraitId::at(tr.0)];
                (x.gt, x.module, Some(t::PARAM0))
            }
            Defaults::Alias(a) => {
                let x = &self.aliases[AliasId::at(a.0)];
                (x.gt, x.module, None)
            }
        };
        if gt & !GC == 0 {
            return None;
        }
        let first = me.is_some() as u32;
        let has = (gt & !GC..self.skip_angles(gt & !GC)).any(|q| self.tok(q) == k::EQ);
        if !has {
            return None;
        }
        let mut l: Vec<Ty> = (first..param).map(Ty::param).collect();
        let n = l.len();
        crate::fx::with_kept(self, false, |fx| fx.defaults(gt, module, me, &mut l));
        l.get(n).map(|ty| same(self.term(*ty)))
    }
}

impl Door for G {
    fn binds_lifetimes(&self) -> bool {
        false
    }
    fn name(&self, from: bi::ScopeId, space: Space, name: Symbol) -> Option<BDef> {
        let t = self.today();
        let scope = t.scopes.there(from.0)?;
        if let Some(own) = scope.names.iter().rev().find(|n| n.0 == space && n.1 == name) {
            return Some(own.2);
        }
        let sym = text::old(name)?;
        let ns = space as usize;
        for m in &scope.blocks {
            let x = self.lookup(*m, sym, ns);
            if x.is_some() {
                return self.body_def(x, space);
            }
        }
        self.body_def(self.first(scope.module, sym, ns), space)
    }
    fn within(&self, module: ModuleId, space: Space, name: Symbol) -> Option<BDef> {
        let sym = text::old(name)?;
        let m = ModId::at(module.0);
        let x = match sym {
            s::SUPER => self.up(m.def()),
            s::SELF => m.def(),
            _ => self.lookup(m, sym, space as usize),
        };
        self.body_def(x, space)
    }
    fn traits_with(&self, from: bi::ScopeId, name: Symbol) -> &[ids::TraitId] {
        let t = self.today();
        let Some(scope) = t.scopes.there(from.0) else { return &[] };
        let key = if scope.blocks.is_empty() {
            (scope.module.bits(), scope.own.map_or(0, |t| t.bits() + 1), name)
        } else {
            (NONE, from.0, name)
        };
        t.in_scope.get(key, || {
            let Some(sym) = text::old(name) else { return vec![] };
            let (mut l, mut i) = (vec![], self.first_item(sym));
            while i != 0 {
                let tr = self.titems[i as usize - 1].tr;
                let id = ids::TraitId(tr.bits());
                if !l.contains(&id) && self.trait_of_scope(scope, tr) {
                    l.push(id);
                }
                i = self.next_item(i);
            }
            l
        })
    }
    fn inherent(&self, head: Head, name: Symbol) -> &[Member] {
        let t = self.today();
        t.inherent.get((head, name), || {
            let Some(sym) = text::old(name) else { return vec![] };
            let owner = match head {
                Head::Primitive(p) => PRIMITIVES.iter().find(|x| x.1 == p).map(|x| x.0),
                Head::Adt(a) => Some(self.adts[AdtId::at(a.0)].ty),
                Head::Array => Some(t::UNIT),
                Head::Slice => Some(t::NEVER),
                Head::Pointer(Mutability::Not) => Some(t::PARAM0),
                Head::Pointer(Mutability::Mut) => Some(Ty::param(1)),
                Head::Dyn(Some(tr)) => {
                    let shape = self.mkshape(Some(TraitId::at(tr.0)), &[], &[]);
                    Some(self.dyn_owner(shape))
                }
                _ => None,
            };
            let Some(owner) = owner else { return vec![] };
            let mut l = vec![];
            let mut add = |x: Def| {
                let sees = |vis: ModId, own: bool| own || vis == ModId::TOP;
                match dk(x) {
                    d::FN => {
                        let f = FnId::of(x);
                        if sees(self.fns[f].vis.module(), f >= self.base.fns) {
                            l.push(Member::Fn(ids::FnId(f.bits())));
                        }
                    }
                    d::CONST => {
                        let c = ConstId::of(x);
                        if sees(self.consts[c].vis.peek(), c >= self.base.consts) {
                            l.push(Member::Const(ids::ConstId(c.bits())));
                        }
                    }
                    _ => {}
                }
            };
            let x = self.names.get(Owner::of_type(owner), sym).val;
            if dk(x) == d::CANDS {
                let mut i = di(x) as u32 + 1;
                while i != 0 {
                    let c = self.cands[i as usize - 1];
                    add(c.def);
                    i = c.next;
                }
            } else {
                add(x);
            }
            l
        })
    }
    fn has_odd_method(&self, name: Symbol) -> bool {
        text::old(name).is_some_and(|s| self.marks_of(s) & ODD != 0)
    }

    fn func(&self, id: ids::FnId) -> &bi::Func {
        let t = self.today();
        t.fns.get(id.0, || {
            if let Some(x) = t.constructor(self, id) {
                let (a, v, name) = if dk(x) == d::VARIANT {
                    let v = VariantId::of(x);
                    let a = self.variants[v].adt;
                    (a, v.behind(self.adts[a].variants), self.variants[v].name)
                } else {
                    (AdtId::of(x.nth(0)), 0, self.adts[AdtId::at(di(x) as u32)].name)
                };
                let own = Door::adt(self, ids::AdtId(a.bits()));
                let ty = t.terms.make(Kind::Adt(ids::AdtId(a.bits())), &self.identity(self.adts[a].np));
                return bi::Func {
                    name: text::name(name),
                    generics: bi::Generics { kinds: own.generics.kinds.clone(), outer: 0, unnamed: 0 },
                    params: own.variants[v as usize].fields.iter().map(|f| f.ty.erased).collect(),
                    ret: ty,
                    receiver: bi::Receiver::None,
                    container: bi::Container::Constructor(ids::AdtId(a.bits()), v),
                    public: true,
                    variadic: false,
                    is_promotable: false,
                    needs: own.needs.clone(),
                    sized: self.sized_numbers(&own.generics.kinds, self.relaxed_type(a)),
                    unstable: None,
                };
            }
            let f = FnId::at(id.0);
            let x = &self.fns[f];
            let of_trait = x.of_trait();
            let mut kinds = if x.derived() {
                match (x.home.as_impl(), of_trait) {
                    (Some(i), _) => self.impl_kinds(i).iter().map(|k| (NONE, *k)).collect(),
                    _ => vec![],
                }
            } else {
                self.listed_params(of_trait.is_some(), &[x.igt, x.gt])
            };
            let named = kinds.len();
            kinds.resize(named.max(x.np as usize), (NONE, ParamKind::Type));
            let kinds = Self::only_kinds(&kinds);
            let mut needs = vec![];
            if let Some(tr) = of_trait {
                let np = self.trait_ready(tr).np;
                let me = t.terms.make(Kind::Trait(ids::TraitId(tr.bits())), &self.identity(np));
                needs.push(same(me));
            }
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut needs);
            let params: Vec<Term> = self.terms_of(self.list(x.params));
            let own = if of_trait.is_some() { t::PARAM0 } else { x.self_ty };
            let receiver = match self.list(x.params).first() {
                Some(p) if x.has_self && own != Ty::NONE => {
                    if *p == own {
                        bi::Receiver::Value
                    } else if mods(*p) != 0 && self.deref(*p).0 <= MUTREF && self.deref(*p).1 == own {
                        bi::Receiver::Ref { mutable: self.deref(*p).0 == MUTREF }
                    } else {
                        bi::Receiver::Other
                    }
                }
                _ => bi::Receiver::None,
            };
            let container = match x.home.get() {
                Home::Trait(tr) => bi::Container::Trait(ids::TraitId(tr.bits())),
                Home::Impl(i) => bi::Container::Impl(ids::ImplId(i.bits())),
                Home::Own if x.self_ty != Ty::NONE => bi::Container::Impl(self.fn_impl(f)),
                Home::Own => bi::Container::None,
            };
            let is_promotable = f < self.base.fns && x.konst && PROMOTABLE.contains(&G::name(self, x.name));
            bi::Func {
                name: text::name(x.name),
                sized: self.sized_numbers(&kinds, self.relaxed_params(f)),
                generics: bi::Generics { outer: x.nig as usize, unnamed: kinds.len() - named.min(kinds.len()), kinds },
                params,
                // What a call of an `async` fn gives is a coroutine, which has no type here.
                ret: if x.asyn { t.terms.make(Kind::Other, &[]) } else { self.term(x.ret) },
                receiver,
                container,
                public: x.vis.module() == ModId::TOP,
                variadic: x.vari,
                is_promotable,
                needs,
                unstable: (f < self.base.fns && x.inl & crate::collect::NEWFN != 0).then(|| crate::stability::fn_attr(self, f, "unstable")).and_then(|a| self.feature_of(a)),
            }
        })
    }
    fn adt(&self, id: ids::AdtId) -> &bi::Adt {
        let t = self.today();
        t.adts.get(id.0, || {
            let a = AdtId::at(id.0);
            let x = &self.adts[a];
            let own = a >= self.base.adts;
            let kinds = Self::only_kinds(self.adt_kinds(a));
            let shape = |form: Form| match form {
                Form::Named | Form::Enum => bi::Shape::Named,
                Form::Tuple => bi::Shape::Tuple,
                Form::Unit => bi::Shape::Unit,
            };
            let fields = |first: FieldId, n: u32, is_enum: bool, is_tuple: bool| -> Vec<bi::Field> {
                let l = self.fields.slice(first, n as usize).iter();
                l.enumerate()
                .map(|(n, f)| bi::Field {
                    // Today's rows have no name for those of a tuple.
                    name: if is_tuple { text::number(n as u32) } else { text::name(f.name) },
                    ty: same(self.term(f.ty)),
                    public: is_enum || own || f.vis.module() == ModId::TOP,
                })
                .collect()
            };
            let variants: Vec<bi::Variant> = if x.is_enum() {
                (0..x.nvariants)
                    .map(|n| {
                        let id = x.variants.nth(n);
                        let v = &self.variants[id];
                        let shape = shape(v.kind);
                        bi::Variant {
                            name: text::name(v.name),
                            shape,
                            fields: fields(v.fields, v.nfields, true, shape == bi::Shape::Tuple),
                            constructor: (shape == bi::Shape::Tuple).then(|| self.ctor_id(id.def())),
                        }
                    })
                    .collect()
            } else {
                let shape = shape(x.kind);
                vec![bi::Variant {
                    name: text::name(x.name),
                    shape,
                    fields: fields(x.fields, x.nfields, false, shape == bi::Shape::Tuple),
                    constructor: (shape == bi::Shape::Tuple).then(|| self.ctor_id(mkdef(d::CTOR, id.0))),
                }]
            };
            // For sure, if one of its variants has only what is so by itself.
            let sure = |f: &bi::Field| match t.terms.kind(f.ty.erased) {
                Kind::Primitive(p) => p != Primitive::Never,
                Kind::Ref(_) | Kind::Pointer(_) | Kind::Slice | Kind::Dyn | Kind::FnPointer(..) => true,
                _ => f.ty.erased == t.terms.unit(),
            };
            let inhabited = variants.iter().any(|v| v.fields.iter().all(sure));
            let needs = self.needs_of(self.bounds.slice(x.b0, x.nb as usize), &kinds);
            bi::Adt {
                name: text::name(x.name),
                generics: bi::Generics { kinds, outer: 0, unnamed: 0 },
                is_enum: x.is_enum(),
                is_union: x.repr & crate::attr::UNION != 0,
                krate: Self::crate_no(own),
                variants,
                needs,
                inhabited,
            }
        })
    }
    fn trait_(&self, id: ids::TraitId) -> &bi::Trait {
        let t = self.today();
        t.traits.get(id.0, || {
            let tr = TraitId::at(id.0);
            let x = self.trait_ready(tr);
            let kinds = Self::only_kinds(&self.listed_params(true, &[x.gt]));
            let own = t.terms.make(Kind::Trait(id), &self.identity(kinds.len() as u32));
            let mut supers = vec![];
            for goal in Asker::new(self, Rules::Old, Mode::Check).supertraits(own) {
                if let Kind::Trait(of) = t.terms.kind(goal) {
                    supers.push((of, goal));
                }
            }
            bi::Trait {
                name: text::name(x.name),
                generics: bi::Generics { kinds, outer: 0, unnamed: 0 },
                fns: x.f0.run(x.nf).map(|f| (text::name(self.fns[f].name), ids::FnId(f.bits()))).collect(),
                consts: x.c0.run(x.nc).map(|c| (text::name(self.consts[c].name), ids::ConstId(c.bits()))).collect(),
                assocs: x.t0.run(x.nt).map(|i| (text::name(self.atys[i].name), ids::AssocId(i.bits()))).collect(),
                supers,
            }
        })
    }
    fn const_(&self, id: ids::ConstId) -> &bi::Const {
        let t = self.today();
        t.consts.get(id.0, || {
            let c = ConstId::at(id.0);
            let x = &self.consts[c];
            let (container, kinds) = match x.home.get() {
                Home::Trait(tr) => {
                    (bi::Container::Trait(ids::TraitId(tr.bits())), self.listed_params(true, &[self.traits[tr].gt]))
                }
                Home::Impl(i) => {
                    let kinds = self.impl_kinds(i).iter().map(|k| (NONE, *k)).collect();
                    (bi::Container::Impl(ids::ImplId(i.bits())), kinds)
                }
                Home::Own if x.self_ty != Ty::NONE => {
                    (bi::Container::Impl(self.const_impl(c)), self.listed_params(false, &[x.igt]))
                }
                Home::Own => (bi::Container::None, vec![]),
            };
            bi::Const {
                ty: same(self.term(x.ty.peek())),
                generics: bi::Generics { kinds: Self::only_kinds(&kinds), outer: 0, unnamed: 0 },
                is_static: x.kind.is_static(),
                container,
                // Not told: a constant's row does not lead to its attributes.
                unstable: None,
            }
        })
    }
    fn qualities(&self, id: ids::ConstId) -> Result<bi::Qualities, nb::problem::Missing> {
        let c = ConstId::at(id.0);
        if self.consts[c].np != 0 {
            return Err(nb::problem::Missing::ConstantByValue);
        }
        crate::ceval::need(self, c);
        let has = self.consts[c].holds.peek();
        Ok(bi::Qualities { cell: has.has(Holds::CELL), drops: has.has(Holds::DROP) })
    }
    fn constant_term(&self, id: ids::ConstId) -> Option<Term> {
        let c = ConstId::at(id.0);
        let x = &self.consts[c];
        if x.np != 0 || x.kind.is_static() || !x.ty.peek().is_prim() {
            return None;
        }
        crate::ceval::need(self, c);
        Some(self.term(self.val(x.ty.peek(), x.number()?)))
    }
    fn alias(&self, id: ids::AliasId) -> &bi::Alias {
        self.today().aliases.get(id.0, || {
            let x = &self.aliases[AliasId::at(id.0)];
            let kinds = Self::only_kinds(&self.listed_params(false, &[x.gt]));
            bi::Alias { ty: same(self.term(x.ty.peek())), generics: bi::Generics { kinds, outer: 0, unnamed: 0 } }
        })
    }
    fn inherent_impl(&self, id: ids::ImplId) -> &bi::Inherent {
        let t = self.today();
        t.inherents.get(id.0 - t.ni, || {
            let n = id.0 - t.ni;
            let (igt, self_ty, b0, nb, own) = if n < t.nf {
                let x = &self.fns[FnId::at(n)];
                (x.igt, x.self_ty, x.b0, x.nib as usize, FnId::at(n) >= self.base.fns)
            } else {
                let c = ConstId::at(n - t.nf);
                let x = &self.consts[c];
                (x.igt, x.self_ty, x.b0, x.nb as usize, c >= self.base.consts)
            };
            let kinds = Self::only_kinds(&self.listed_params(false, &[igt]));
            let needs = self.needs_of(self.bounds.slice(b0, nb), &kinds);
            bi::Inherent {
                self_ty: same(self.term(self_ty)),
                outlives: vec![],
                needs,
                krate: Self::crate_no(own),
                generics: bi::Generics { kinds, outer: 0, unnamed: 0 },
            }
        })
    }
    fn default_of(&self, item: Defaults, param: u32) -> Option<Scheme> {
        *self.today().defaults.get((item, param), || self.make_default(item, param))
    }
    fn auto_trait_order(&self, id: ids::TraitId) -> u128 {
        id.0 as u128
    }

    fn body(&self, id: bi::BodyId) -> &bi::Body {
        self.today().bodies.there(id.0).expect("a body that was entered")
    }
    fn closure_at(&self, _: bi::BodyId, at: u32) -> Option<nb::types::ClosureItem> {
        Some(nb::types::ClosureItem(at))
    }
    fn tokens(&self, of: &std::ops::Range<u32>, to: &mut Vec<Tok>) {
        self.tokens_for_body(of, to)
    }
    fn text(&self, of: Symbol) -> &str {
        self.text_for_body(of)
    }
    fn literal(&self, of: Symbol) -> Option<LiteralRead<'_>> {
        self.literal_for_body(of)
    }
    fn symbol(&self, text: &str) -> Option<Symbol> {
        self.syms.find(text).map(text::name)
    }
    fn lang(&self) -> &bi::Lang {
        &self.today().body_lang
    }
    fn krate(&self) -> ids::CrateId {
        ids::CrateId(1)
    }
    fn sees(&self) -> &ids::Crates {
        &self.today().sees
    }
    fn edition(&self) -> u32 {
        self.today().edition
    }
    fn has_feature(&self, name: Symbol) -> bool {
        let on = self.today().features.get_or_init(|| {
            self.mac.named.lock().unwrap().iter().map(|f| G::name(self, *f).to_string()).collect()
        });
        matches!(Door::literal(self, name).as_deref(), Some(nb::token::Literal::Str(name)) if on.contains(&**name))
    }
}
