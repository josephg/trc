//! Enters what the walks have found in the tables of `G`: each list gets a stretch of its table, each name an entry in
//! `Names`.
use crate::{collect::*, glob::*, lex::*, linknames, mac::*};
use std::sync::atomic::Ordering::*;

/// Where the numbers in a piece start, by table.
#[derive(Clone, Copy, Default)]
struct Base {
    fns: u32,
    consts: u32,
    adts: u32,
    variants: u32,
    aliases: u32,
    traits: u32,
    atys: u32,
    titems: u32,
    impls: u32,
    timpls: u32,
    assoc: u32,
    imports: u32,
    steps: u32,
}
/// Numbers of modules in a chunk: what to add, and the modules around its start, from the inside out. For expansions,
/// which know the final numbers, 0 and none.
#[derive(Default)]
pub struct Mods {
    pub base: u32,
    pub up: Vec<ModId>,
}
impl Mods {
    /// The number of module `m`.
    #[inline]
    pub fn module(&self, m: ModuleRef) -> ModId {
        match m.get() {
            Near::Own(number) => ModId::at(self.base + number),
            Near::Out(levels) => *self.up.get(levels as usize).unwrap_or_else(|| crate::fail::syntax(0, "expected item")),
            Near::Final(number) => number,
        }
    }
    /// The number of the module in which an item in module `of` is visible.
    #[inline]
    pub fn vis(&self, g: &G, vis: VisRef, of: ModId) -> ModId {
        match vis.get() {
            Seen::In(m) => self.module(m),
            Seen::Path(p) => within(g, of, p),
        }
    }
}
/// `extern crate a as b;` from a macro must not take the name of a crate that is there without it.
#[cold]
fn shadows(g: &G, x: &Import) {
    let n = g.name(x.name);
    let named = (x.tok - 1..x.tok + 4)
        .take_while(|q| *q < x.tok || g.tok(*q) != k::SEMI)
        .any(|q| g.tok(q) == kw(s::AS));
    if named
        && g.own(x.tok)
        && (matches!(n, "core" | "std")
            || g.crates
                .last()
                .is_some_and(|c| c.externs.iter().any(|e| e.0 == n) && !matches!(n, "alloc" | "proc_macro" | "test")))
    {
        fail(x.tok, "macro-expanded `extern crate` items cannot shadow names passed with `--extern`");
    }
}
/// The fns of core whose instructions the compiler can't make yet, all of which only unstable features reach: the
/// module and how their names begin. Who calls one gets the error for an intrinsic without instructions. All other
/// fns of the library must compile.
const LACKING: [(&str, &str); 3] = [
    // Vectors of a length that only the processor knows. And `sve2`.
    ("core::core_arch::aarch64::sve", ""),
    // With tiles that the compiler has to choose.
    ("core::core_arch::x86_64::amx", "__tile_"),
    // Threads on wasm.
    ("core::core_arch::wasm32::atomic", "memory_atomic_"),
];
fn without_instructions(g: &G) {
    for f in g.own_fns() {
        let x = g.fns.at(f);
        let is_it = |(module, name): &(&str, &str)| {
            g.name(x.name).starts_with(name) && g.module_path(x.module).starts_with(module)
        };
        if x.code.is_text() && g.in_core(x.module) && LACKING.iter().any(is_it) {
            (x.intr, x.cabi, x.code) = (intr::OTHER, false, FnCode::Intrinsic.into());
        }
    }
}
/// `#[rustc_intrinsic] fn name(..);`: such a name means the intrinsic of core that has a body or, in core itself, the
/// fn of that name in `crate::intrinsics_`, for the real core lib/intrins.rs. What then still has none can be called
/// only where the compiler makes instructions of the call. Those of a program must be known and look like the real
/// ones: `intrinsics.txt` has their safety and numbers of types, constants, parameters and results.
fn intrinsics(g: &G) {
    let l = std::mem::take(&mut *g.bare.lock().unwrap());
    if l.is_empty() {
        return;
    }
    // Also those that alloc and std declare for themselves.
    let own = module_of(g, g.core.peek().first, "intrinsics_");
    // The fn with a body that has this name in module `m`.
    let with_body = |m: ModId, name: u32| {
        let t = g.names.get(m, name).val;
        (dk(t) == d::FN && g.fns[FnId::of(t)].has_body()).then_some(t)
    };
    for f in l {
        let x = g.fns.at(f);
        let core = g.in_core(x.module);
        // A program may give a body, for a compiler that does not know the intrinsic. Ours does.
        if x.has_body() && !core && !crate::inside() && g.intrm.peek().is_some() {
            if let Some(t) = g.intrm.peek().and_then(|m| with_body(m, x.name)).filter(|_| is_known(g, x)) {
                g.names.at(x.module, x.name).mean(1, t);
            }
            continue;
        }
        if x.has_body() {
            if core && g.name(x.name) == "const_eval_select" {
                x.intr = intr::CHOOSE;
            }
            // One of the real core with a body has another here only where that is for run time alone, as `type_id_eq`.
            if let Some(own) = own.filter(|own| core && x.module != *own) {
                if let Some(t) = with_body(own, x.name) {
                    g.names.at(x.module, x.name).mean(1, t);
                }
            }
            continue;
        }
        if !core && !crate::inside() {
            declared(g, x);
        }
        // Nothing for the linker.
        (x.code, x.cabi) = (FnCode::Intrinsic.into(), false);
        if x.intr == 0 {
            x.intr = match g.name(x.name) {
                "in_const" => intr::CONSTS,
                "number_of" => intr::NUMBER,
                "lanes_of" => intr::LANES,
                "assembly" => intr::ASM,
                "unfit" => intr::UNFIT,
                "avx_or_cmpxchg16b" => intr::AVX,
                _ => intr::OTHER,
            };
        }
        let m = if !core && !crate::inside() { g.intrm.peek() } else { own };
        let Some(m) = m else { continue };
        let mut t = with_body(m, x.name);
        // The other module of ours, lib/simd.rs.
        if g.names.get(m, x.name).val.is_none() && g.name(x.name).starts_with("simd_") {
            if let Some(m) = module_of(g, g.root.peek(), "simd_") {
                t = with_body(m, x.name);
            }
        }
        let Some(t) = t else { continue };
        if !core && crate::inside() {
            // Its types say more here: see `intr::TWIN`.
            x.konst |= g.fns[FnId::of(t)].konst;
            (x.intr, x.code) = (intr::TWIN, FnCode::Same(FnId::of(t)).into());
        } else {
            g.names.at(x.module, x.name).mean(1, t);
        }
    }
}
/// Module `name` in module `m`.
fn module_of(g: &G, m: ModId, name: &str) -> Option<ModId> {
    g.syms
        .find(name)
        .map(|s| g.names.get(m, s).ty)
        .filter(|d| dk(*d) == d::MOD)
        .map(ModId::of)
}
/// What `intrinsics.txt` says of fn `x`, if it is like that: is it unsafe, and how many types, constants, parameters
/// and results has it?
fn shape(g: &G, x: &Func) -> String {
    let (mut ty, mut c, mut q) = (0, 0, x.sig);
    if x.gt != 0 {
        q = g
            .generics(x.gt, |_, q| if g.tok(q - 1) == kw(s::CONST) { c += 1 } else { ty += 1 })
            .1;
    }
    let end = q + g.tok(q).payload();
    let (mut n, mut i) = (0, q + 1);
    let mut d = 0;
    while i < end {
        let t = g.tok(i);
        match t.kind() {
            k::LP | k::LB | k::LC => i += t.payload(),
            k::LT => d += 1,
            k::GT => d -= 1,
            k::SHR => d -= 2,
            _ => {}
        }
        i += 1;
        if d == 0 && (g.tok(i) == k::COMMA || i == end) {
            n += 1;
            i += 1;
        }
    }
    let r = g.tok(end + 1) == k::ARROW && !(g.tok(end + 2).kind() == k::LP && g.tok(end + 2).payload() == 1);
    format!("{}{ty}{c}{n}{}", if x.unsaf { 'u' } else { 's' }, r as u8)
}
/// Is fn `x` of a program, which has a body, an intrinsic of core?
fn is_known(g: &G, x: &Func) -> bool {
    let n = g.name(x.name);
    let mut q = x.sig;
    while g.tok(q).kind() != k::IDENT || g.name(g.tok(q).payload()) != "rustc_intrinsic" {
        q -= 1;
    }
    // `#[rustc_intrinsic(llvm = "..")]` is one of LLVM, whatever its name: its body it is.
    g.tok(q + 1).kind() != k::LP
        && include_str!("intrinsics.txt")
            .lines()
            .any(|l| l.split(' ').skip(1).any(|w| w == n) && l[..5] == shape(g, x))
}
/// Checks the intrinsic `x` that a program declares.
fn declared(g: &G, x: &Func) {
    g.owned.store(true, Relaxed);
    // The other gates are looked at later.
    if !g.feature("intrinsics") {
        let at = (1..x.sig)
            .rev()
            .find(|q| g.tok(*q).kind() == k::IDENT && g.name(g.tok(*q).payload()) == "rustc_intrinsic")
            .unwrap_or(x.sig);
        fail(
            at,
            "the `rustc_intrinsic` attribute is used to declare intrinsics as function items: it needs \
            `#![feature(intrinsics)]`",
        );
    }
    let n = g.name(x.name);
    let Some(l) = include_str!("intrinsics.txt").lines().find(|l| l.split(' ').any(|w| w == n)) else {
        fail(x.sig, format!("unrecognized intrinsic function: `{n}`"))
    };
    let (a, b) = (&l[..5], shape(g, x));
    if a[1..3] != b[1..3] {
        fail(
            x.sig,
            format!(
                "intrinsic has wrong number of generic parameters: found {} and {}, expected {} and {}",
                &b[1..2],
                &b[2..3],
                &a[1..2],
                &a[2..3]
            ),
        );
    }
    if a != b {
        fail(x.sig, format!("intrinsic `{n}` has another signature in core"));
    }
}
/// Enters the `macro`s of a piece.
pub fn decls(g: &G, p: &Piece, mods: &Mods) {
    for &FoundMacro { is: m, module, vis, tok } in &p.macros {
        let at = mods.module(module);
        let vis = mods.vis(g, vis, at);
        if m.defined_in() != DefinedIn::Items {
            m.set_defined_in(DefinedIn::Module(at));
            g.mac.decls.put(true);
        }
        g.names.get_mut().reserve(1);
        g.mac.paths.row(m.name as usize).set(1);
        if !g.names.at(at, MACSYM | m.name).define(0, mkdef(d::MACRO, g.mac.add(m)), vis) {
            fail(tok, format!("the name `{}` is defined multiple times", g.name(m.name)));
        }
    }
}
/// Gives the items of `list`, pairs of a chunk and a piece, their numbers and enters them in the tables. Returns the
/// holes left.
pub fn enter(g: &G, list: &[(usize, Piece)], mods: &[Mods]) -> Vec<Hole> {
    if list.iter().any(|p| !p.1.cuts.is_empty()) {
        g.mac.cut.lock().unwrap().extend(list.iter().flat_map(|p| &p.1.cuts));
    }
    if list.is_empty() {
        return vec![];
    }
    let mut b = Base::end(g);
    let mut names = 0;
    let bases: Vec<Base> = list
        .iter()
        .map(|(_, p)| {
            if p.has_lone_copy {
                g.hc.put(true);
            }
            names += p.entries();
            let r = b;
            b.skip(p);
            r
        })
        .collect();
    let (i0, t0) = (bases[0].traits, bases[0].titems);
    let expansions = mods.len() - 1;
    // Those of the chunks are known since `scopes`.
    for (_, p) in list.iter().filter(|p| p.0 == expansions) {
        decls(g, p, &mods[expansions]);
        if g.mac.decls.peek() {
            note_own(g, p, &mods[expansions]);
        }
    }
    g.names.get_mut().reserve(names);
    b.lengthen(g);
    if g.terms.end() as usize >= crate::limits::end(crate::limits::Shared::Types) {
        crate::limits::is_full("too many types");
    }
    let bad: Vec<(Owner, u32)> = list
        .iter()
        .zip(&bases)
        .flat_map(|((i, piece), base)| put(g, piece, base, &mods[*i]))
        .collect();
    if !bad.is_empty() {
        twice(g, list, &bases, mods, &bad);
    }
    if g.is_core() {
        adopt(g, i0, t0);
    }
    intrinsics(g);
    if crate::inside() {
        without_instructions(g)
    }
    // The lists of trait items by name.
    for i in t0..b.titems {
        g.list_item(g.titems[i as usize].name, i);
    }
    list.iter()
        .filter_map(|p| p.1.hole.filter(|_| p.0 == expansions).map(|h| Hole { order: NONE, ..h }))
        .collect()
}
/// Notes which names the expansion `p` defines that a `macro` has written: `Shared::own`.
fn note_own(g: &G, p: &Piece, mods: &Mods) {
    let names = p.names.iter().map(|x| (x.module, x.sym, x.tok));
    let imports = p
        .imports
        .iter()
        .map(|x| (ModuleRef::of_row(x.module), if x.flags & GLOB != 0 { 0 } else { x.name }, x.tok));
    let macros = p.macros.iter().map(|x| (x.module, x.is.name, x.tok));
    for (m, sym, tok) in names.chain(imports).chain(macros) {
        if tok != NONE && g.is_scribed(tok) {
            g.mac.own.get_mut().insert((mods.module(m), sym));
        }
    }
}
/// Traits of core that the compiler knows by a fixed number take that, with all that belongs to them. What was entered
/// under their own number stays unused. From trait `i0` and trait item `t0` on, whose `next` is still the name.
fn adopt(g: &G, i0: u32, t0: u32) {
    for i in (i0 as usize..g.traits.len()).map(TraitId::new) {
        let t = g.traits[i];
        // Asked about like an auto trait: see `G::auto`.
        if t.is(La::TSIZED) || g.innate(i).is_some() {
            g.traits.at(i).auto = true;
        }
        let Some(&(_, to)) = ADOPTED.iter().find(|x| t.lang.is(x.0)) else {
            continue;
        };
        let e = g.names.get(t.module, t.name);
        if e.ty == mkdef(d::TRAIT, i.bits()) {
            g.names.set(t.module, t.name, 0, mkdef(d::TRAIT, to.bits()));
        }
        g.traits.set(to, Trait { lang: LangBits::NONE, ..t });
        g.traits.set(
            i,
            Trait {
                lang: LangBits::NONE,
                nf: 0,
                nc: 0,
                nt: 0,
                ns: 0,
                na: 0,
                nb: 0,
                state: BoundsAre::Read,
                ..t
            },
        );
        for f in t.f0.run(t.nf) {
            g.fns.at(f).home = Home::Trait(to).into();
        }
        for a in t.t0.run(t.nt) {
            g.atys[a].of.set(Giver::Trait(to).into());
        }
        g.names.get_mut().reserve(t.nf as usize + t.nt as usize);
        // `Output` has a fixed number too.
        if to == FNONCE {
            let a = g.atys[t.t0].clone();
            g.atys.set(OUTPUT, a);
            g.traits.at(to).t0 = OUTPUT;
        }
        if to == CLONE {
            g.tsym.row(s::FCLONE as usize).put(0);
        }
        for k in t0..g.titems.len() as u32 {
            let x = g.titems.at(k as usize);
            if x.tr != i {
                continue;
            }
            x.tr = to;
            if to == FNONCE && dk(x.def) == d::ATYPE {
                x.def = OUTPUT.def();
            }
            g.names
                .set(Owner::of_trait(to), x.name, (dk(x.def) != d::ATYPE) as usize, x.def);
            // `drop` is only entered in programs where something has one, see `signatures`.
            if to == DROP {
                x.name = s::DERIVE;
            }
        }
    }
}
/// Copies a piece into the tables. Returns names (owner, symbol) that were taken.
fn put(g: &G, p: &Piece, b: &Base, mods: &Mods) -> Vec<(Owner, u32)> {
    let mut x = Placed { g, p, b, mods, bad: vec![] };
    x.fns();
    x.exports();
    x.consts();
    x.types();
    x.traits();
    x.impls();
    x.names();
    x.imports();
    x.bad
}
/// A name in a piece, as it goes into `Names`: with the final numbers.
struct Entered {
    module: ModId,
    sym: u32,
    ty: Def,
    val: Def,
    vis: ModId,
    tok: u32,
}
/// A piece whose lists have got their places.
struct Placed<'a> {
    g: &'a G,
    p: &'a Piece,
    b: &'a Base,
    mods: &'a Mods,
    /// Names (owner, symbol) that were taken.
    bad: Vec<(Owner, u32)>,
}
impl Placed<'_> {
    #[inline]
    fn module(&self, m: ModId) -> ModId {
        self.mods.module(ModuleRef::of_row(m))
    }
    /// What an item of trait `tr` of the piece has from that: the trait, the type `Self`, the list of parameters and
    /// their number. Items of a trait have its parameters, `Self` first.
    fn of_trait(&self, tr: Maybe<TraitId>) -> (HomeBits, Ty, u32, [u32; 2]) {
        match tr.get() {
            None => (HomeBits::OWN, Ty::NONE, 0, [0, 0]),
            Some(tr) => {
                let t = &self.p.traits[tr.row()];
                (Home::Trait(self.b.trait_at(tr.bits())).into(), t::PARAM0, t.gt, [t.np, t.nl])
            }
        }
    }
    fn fns(&self) {
        let Placed { g, p, b, .. } = *self;
        let staged = g.feat(Feature::StagedApi);
        for (i, x) in p.fns.iter().enumerate() {
            let is = |mark| x.marks.has(mark);
            let (home, self_ty, igt, _) = self.of_trait(x.of_trait);
            let cabi = is(FnMark::C) || home.is_own() && x.body.is_none() && !is(FnMark::RustBlock);
            let abi = if cabi { g.fn_abi(x.sig, x.abi) } else { 0 };
            let feat = is(FnMark::TargetFeature) && !is(FnMark::Unsafe) && x.body.is_some();
            // Has it this attribute?
            let has = |n| {
                let word = g.word_before(x.sig);
                item_attr(g, word, n).is_some()
            };
            let new = staged && x.sig != 0 && (!has("stable") || has("rustc_const_unstable"));
            if feat && !home.is_own() {
                fail(
                    crate::attr::attr_of(g, x.sig - 1, "target_feature"),
                    "cannot be applied to safe trait method: `#[target_feature(..)]`",
                );
            }
            g.fns.set(
                FnId::at(b.fns + i as u32),
                Func {
                    said: 0,
                    name: x.name,
                    module: self.mods.module(x.module),
                    self_ty,
                    sig: x.sig,
                    code: x.body.map_or(FnCode::None, FnCode::Text).into(),
                    params: List::EMPTY,
                    ret: t::UNIT,
                    has_self: false,
                    sized: false,
                    cabi,
                    abi,
                    win: is(FnMark::Win),
                    vari: false,
                    unsaf: is(FnMark::Unsafe) || feat,
                    feat,
                    asyn: is(FnMark::Async),
                    inner: is(FnMark::HasItems),
                    konst: is(FnMark::Const),
                    track: is(FnMark::TrackCaller),
                    anon: false,
                    opaques: Maybe::NONE,
                    imp: Maybe::NONE,
                    gives: false,
                    inl: x.inl | if new { NEWFN } else { 0 },
                    intr: if is(FnMark::Intrinsic) {
                        INTRINSICS.iter().position(|n| *n == g.name(x.name)).map_or(0, |i| i as u8 + 1)
                    } else {
                        0
                    },
                    igt,
                    gt: x.gt,
                    home,
                    b0: BoundId::default(),
                    nb: 0,
                    nig: 0,
                    nib: 0,
                    np: 0,
                    nil: 0,
                    nl: 0,
                    vis: Vis::EVERYWHERE,
                },
            );
        }
        let bare = |x: &FoundFn| x.marks.has(FnMark::Intrinsic) && !x.marks.has(FnMark::C);
        if p.fns.iter().any(bare) {
            g.bare.lock().unwrap().extend(
                (0..p.fns.len())
                    .filter(|&i| bare(&p.fns[i]))
                    .map(|i| FnId::at(b.fns + i as u32)),
            );
        }
    }
    /// Names for the linker, and the allocator and the like, see `attr::symbol`.
    fn exports(&self) {
        let Placed { g, p, b, .. } = *self;
        if p.exports.is_empty() {
            return;
        }
        let is_early = |x: &Export| {
            (linknames::FIRST..linknames::OOM_HANDLER).contains(&x.name) || x.name & 15 << 28 == linknames::SECTION
        };
        let (early, others): (Vec<Export>, Vec<Export>) = p.exports.iter().partition(|x| is_early(x));
        let firsts = early.iter().map(|x| (x.item.expect_static().nth(b.consts), x.name));
        g.firsts.lock().unwrap().extend(firsts);
        let linked = others.iter().filter(|x| !linknames::llvm(g, (x.item, x.name), b.fns)).map(|x| {
            let item = match x.item.get() {
                Linked::Fn(f) => f.nth(b.fns).into(),
                Linked::Static(c) => c.nth(b.consts).into(),
            };
            (item, x.name)
        });
        g.exports.lock().unwrap().extend(linked);
    }
    fn consts(&self) {
        let Placed { g, p, b, .. } = *self;
        for (i, x) in p.consts.iter().enumerate() {
            let (home, self_ty, igt, [np, nl]) = self.of_trait(x.of_trait);
            let static_kind = |is_mut| {
                if is_mut {
                    ConstKind::StaticMut
                } else {
                    ConstKind::Static
                }
            };
            let (kind, unsaf, import, is_weak, tls) = match x.kind {
                FoundConstKind::Const => (ConstKind::Const, false, ExternalBits::NONE, false, false),
                FoundConstKind::Static { is_mut, is_thread_local } => {
                    (static_kind(is_mut), is_mut, ExternalBits::NONE, false, is_thread_local)
                }
                FoundConstKind::Foreign { is_mut, is_safe, is_weak } => {
                    (static_kind(is_mut), is_mut || !is_safe, External::Declared.into(), is_weak, false)
                }
            };
            g.consts.set(
                ConstId::at(b.consts + i as u32),
                Konst {
                    name: x.name,
                    module: self.mods.module(x.module),
                    self_ty,
                    tok: x.tok,
                    import,
                    ty: Told::new(Ty::NONE),
                    state: Told::new(ValueIs::Unknown),
                    kind,
                    unsaf,
                    val: Told::new(is_weak as i64),
                    obj: Told::new(0),
                    scalar: Told::new(false),
                    over: Told::new(false),
                    holds: Told::new(Holds::NOTHING),
                    igt,
                    home,
                    np,
                    nl,
                    b0: BoundId::default(),
                    nb: 0,
                    vis: Told::new(ModId::TOP),
                    imp: Maybe::NONE,
                    tls,
                },
            );
        }
    }
    fn types(&mut self) {
        let Placed { g, p, b, mods, .. } = *self;
        for (i, x) in p.adts.iter().enumerate() {
            let (id, ty) = {
                let id = AdtId::at(b.adts + i as u32);
                (id, g.intern_app(id, &[]))
            };
            let m = self.module(x.module);
            let vis = mods.vis(g, VisRef::of_row(x.vis), m);
            g.adts
                .set(id, Adt { module: m, ty, variants: x.variants.nth(b.variants), vis, ..*x });
            if matches!(x.kind, Form::Tuple | Form::Unit) {
                g.mark(x.name, 1);
            }
        }
        for (i, x) in p.variants.iter().enumerate() {
            g.variants.set(
                VariantId::at(b.variants + i as u32),
                Variant { adt: AdtId::at(b.adts + x.adt.bits()), ..x.clone() },
            );
            if matches!(x.kind, Form::Tuple | Form::Unit) {
                g.mark(x.name, 1);
            }
            let owner = Owner::of_type(g.intern_app(AdtId::at(b.adts + x.adt.bits()), &[]));
            if !g.names.at(owner, x.name).define(
                1,
                VariantId::at(b.variants + i as u32).def(),
                ModId::TOP,
            ) {
                self.bad.push((owner, x.name));
            }
        }
        for (i, x) in p.aliases.iter().enumerate() {
            g.aliases
                .set(AliasId::at(b.aliases + i as u32), Alias { module: self.module(x.module), ..x.clone() });
        }
    }
    fn traits(&mut self) {
        let Placed { g, p, b, .. } = *self;
        for (i, x) in p.traits.iter().enumerate() {
            g.traits.set(
                b.trait_at(i as u32),
                Trait {
                    module: self.module(x.module),
                    f0: x.f0.nth(b.fns),
                    c0: x.c0.nth(b.consts),
                    t0: ATyId::at(b.atys + x.t0.bits()),
                    ..*x
                },
            );
        }
        for (i, x) in p.atys.iter().enumerate() {
            g.atys
                .set(ATyId::at(b.atys + i as u32), AType { of: Told::new(b.giver(x.of.peek())), ..x.clone() });
        }
        for (i, x) in p.titems.iter().enumerate() {
            let (def, tr) =
                (b.item(x.def).nth(if dk(x.def) == d::ATYPE { b.atys } else { 0 }), b.trait_at(x.tr.bits()));
            g.titems.set(b.titems as usize + i, TItem { def, tr, name: x.name, n: 0 });
            if !g
                .names
                .at(Owner::of_trait(tr), x.name)
                .define((dk(def) != d::ATYPE) as usize, def, ModId::TOP)
            {
                self.bad.push((Owner::of_trait(tr), x.name));
            }
        }
    }
    fn impls(&self) {
        let Placed { g, p, b, mods, .. } = *self;
        for (i, x) in p.impls.iter().enumerate() {
            let module = self.module(x.module);
            for y in &p.assoc[x.items as usize..(x.items + x.n) as usize] {
                if dk(y.item) == d::CONST {
                    g.consts.at(ConstId::of(b.item(y.item))).imp = Some(g.base.impls.nth(b.impls + i as u32)).into();
                }
                if dk(y.item) == d::FN {
                    g.fns.at(FnId::of(b.item(y.item))).imp = Some(g.base.impls.nth(b.impls + i as u32)).into();
                }
            }
            g.impls.set(
                ImplId::at(b.impls + i as u32),
                Impl {
                    module,
                    items: x.items + b.assoc,
                    id: TImplId::at(b.timpls + x.id.bits()),
                    written: Some(g.base.impls.nth(b.impls + i as u32)).into(),
                    ..*x
                },
            );
            for j in x.items as usize..(x.items + x.n) as usize {
                let FoundAssoc { name, item, vis } = p.assoc[j];
                let is_near = vis == VisRef::within(ModuleRef::of_row(x.module));
                g.assoc.set(
                    b.assoc as usize + j,
                    (name, b.item(item), if is_near { module } else { mods.vis(g, vis, module) }),
                );
            }
        }
    }
    fn names(&mut self) {
        let Placed { g, p, b, mods, .. } = *self;
        for x in &p.names {
            let n = b.name(g, mods, x);
            if dk(n.val) == d::CONST {
                g.mark(n.sym, 1);
            }
            let e = g.names.at(n.module, n.sym);
            let vis = if dk(n.val) == d::CTOR {
                ctor_vis(g, &g.adts[AdtId::of(n.val)])
            } else {
                n.vis
            };
            if (n.ty.is_some() && !e.define(0, n.ty, n.vis)) | (n.val.is_some() && !e.define(1, n.val, vis)) {
                self.bad.push((n.module.into(), n.sym));
            }
            if dk(n.ty) == d::TRAIT {
                g.names.at(n.module, SCOPE | di(n.ty) as u32).widen(g, 0, n.ty, n.vis);
            }
        }
    }
    fn imports(&self) {
        let Placed { g, p, b, mods, .. } = *self;
        for (i, x) in p.steps.iter().enumerate() {
            g.steps
                .set(b.steps as usize + i, Step { up: if x.up != 0 { x.up + b.steps } else { 0 }, ..*x });
        }
        for (i, x) in p.imports.iter().enumerate() {
            let m = self.module(x.module);
            g.imports.set(
                b.imports as usize + i,
                Import {
                    module: m,
                    up: if x.up != 0 { x.up + b.steps } else { 0 },
                    vis: mods.vis(g, VisRef::of_row(x.vis), m),
                    ..*x
                },
            );
            // In the root, it is a name for all of the crate.
            if x.flags & XCRATE != 0 && m == g.root.peek() && x.name != s::UNDERSCORE {
                if x.tok >= crate::load::X0 {
                    shadows(g, x);
                }
                let t = if x.up == 0 { m.def() } else { g.krate(m, x.sym) };
                if t.is_some() {
                    g.names.set(m, EXT | x.name, 0, t);
                }
            }
            if x.flags & GLOB == 0 && x.name != s::UNDERSCORE {
                let e = g.names.at(m, x.name);
                e.hold(0);
                if x.flags & TYPE_ONLY == 0 {
                    e.hold(1);
                }
            }
        }
    }
}
impl Base {
    /// Behind all that is in the tables.
    fn end(g: &G) -> Self {
        Base {
            fns: g.fns.len() as u32,
            consts: g.consts.len() as u32,
            adts: g.adts.len() as u32,
            variants: g.variants.len() as u32,
            aliases: g.aliases.len() as u32,
            traits: g.traits.len() as u32,
            atys: g.atys.len() as u32,
            titems: g.titems.len() as u32,
            impls: g.impls.len() as u32,
            timpls: g.timpls.len() as u32,
            assoc: g.assoc.len() as u32,
            imports: g.imports.len() as u32,
            steps: g.steps.len() as u32,
        }
    }
    /// Moves behind the lists of `p`.
    fn skip(&mut self, p: &Piece) {
        self.fns += p.fns.len() as u32;
        self.consts += p.consts.len() as u32;
        self.adts += p.adts.len() as u32;
        self.variants += p.variants.len() as u32;
        self.aliases += p.aliases.len() as u32;
        self.traits += p.traits.len() as u32;
        self.atys += p.atys.len() as u32;
        self.titems += p.titems.len() as u32;
        self.impls += p.impls.len() as u32;
        self.timpls += p.trait_impls;
        self.assoc += p.assoc.len() as u32;
        self.imports += p.imports.len() as u32;
        self.steps += p.steps.len() as u32;
    }
    /// Makes the tables as long as this.
    fn lengthen(&self, g: &G) {
        g.fns.set_len(self.fns as usize);
        g.consts.set_len(self.consts as usize);
        g.adts.set_len(self.adts as usize);
        g.variants.set_len(self.variants as usize);
        g.aliases.set_len(self.aliases as usize);
        g.traits.set_len(self.traits as usize);
        g.atys.set_len(self.atys as usize);
        g.titems.set_len(self.titems as usize);
        g.impls.set_len(self.impls as usize);
        g.timpls.set_len(self.timpls as usize);
        g.assoc.set_len(self.assoc as usize);
        g.imports.set_len(self.imports as usize);
        g.steps.set_len(self.steps as usize);
    }
    /// The final number of trait `i` of a piece.
    #[inline]
    fn trait_at(&self, i: u32) -> TraitId {
        TraitId::at(self.traits + i)
    }
    /// Whose an associated type is: a chunk knows only those of its own traits.
    fn giver(&self, x: GiverBits) -> GiverBits {
        x.as_trait().map_or(x, |tr| Giver::Trait(self.trait_at(tr.bits())).into())
    }
    fn item(&self, x: Def) -> Def {
        x.nth(match dk(x) {
            d::FN => self.fns,
            d::CONST => self.consts,
            _ => 0,
        })
    }
    fn name(&self, g: &G, mods: &Mods, x: &Name) -> Entered {
        let module = mods.module(x.module);
        let ty = match dk(x.ty) {
            d::TYPE => g.intern_app(AdtId::at(self.adts + x.ty.number()), &[]).def(),
            of => x.ty.nth(match of {
            d::MOD => mods.base,
            d::ALIAS => self.aliases,
            d::TRAIT => self.traits,
            _ => 0,
        }),
        };
        let val = x.val.nth(match dk(x.val) {
            d::FN => self.fns,
            d::CONST => self.consts,
            d::CTOR => self.adts,
            _ => 0,
        });
        Entered { module, sym: x.sym, ty, val, vis: mods.vis(g, x.vis, module), tok: x.tok }
    }
}
/// Reports the names in `bad` that are defined twice. Which definition of a name came first is not known:
/// that depended on the threads.
#[cold]
fn twice(g: &G, list: &[(usize, Piece)], bases: &[Base], mods: &[Mods], bad: &[(Owner, u32)]) {
    let mut all: Vec<((Owner, u32, usize), Def, u32)> = vec![];
    for ((c, p), b) in list.iter().zip(bases) {
        for x in &p.names {
            let n = b.name(g, &mods[*c], x);
            for (ns, x) in [n.ty, n.val].into_iter().enumerate() {
                if x.is_some() {
                    all.push(((n.module.into(), n.sym, ns), x, n.tok));
                }
            }
        }
        for i in 0..p.variants.len() as u32 {
            // The last such name that is not within brackets.
            let v = &g.variants[VariantId::at(b.variants + i)];
            let a = &g.adts[v.adt];
            let (mut q, mut at) = (a.tok + 1, a.tok);
            while g.tok(q).kind() != k::RC {
                let t = g.tok(q);
                if t == tok(k::IDENT, v.name) {
                    at = q;
                }
                q += if opens(t) { t.payload() } else { 0 } + 1;
            }
            all.push(((Owner::of_type(a.ty), v.name, 1), VariantId::at(b.variants + i).def(), at));
        }
        for x in &p.titems {
            let y = b.item(x.def).nth(if dk(x.def) == d::ATYPE { b.atys } else { 0 });
            all.push((
                (Owner::of_trait(b.trait_at(x.tr.bits())), x.name, (dk(y) != d::ATYPE) as usize),
                y,
                match dk(y) {
                    d::FN => g.fns[FnId::of(y)].sig,
                    d::CONST => g.consts[ConstId::of(y)].tok,
                    _ => g.atys[ATyId::of(y)].tok,
                } - 1,
            ));
        }
    }
    let mut twice = vec![];
    for &(o, sym) in bad {
        for ns in 0..2 {
            let l: Vec<_> = all.iter().filter(|x| x.0 == (o, sym, ns)).collect();
            let e = g.names.get(o, sym);
            // One from an earlier round stays.
            let old = !l.iter().any(|x| x.1 == if ns == 0 { e.ty } else { e.val });
            twice.extend(l.iter().skip(1 - old as usize).map(|x| (g.order(g.srcpos(x.2)), x.2, sym)));
        }
    }
    if twice.is_empty() {
        let (o, sym) = bad[0];
        let q = all.iter().find(|x| (x.0 .0, x.0 .1) == (o, sym)).map_or(0, |x| x.2);
        fail(q, format!("the name `{}` is defined multiple times", g.name(sym)))
    }
    twice.sort_unstable();
    twice.dedup();
    for (_, q, sym) in twice {
        // rustc shows the whole head, with `pub`.
        let is_word = g.tok(q - 1).kind() == k::KW;
        let q = if is_word { crate::attr::head_of(g, q) } else { q };
        CompileError::new(q, format!("the name `{}` is defined multiple times", g.name(sym))).raise();
    }
}
