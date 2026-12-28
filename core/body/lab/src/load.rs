//! Fills the world from the files of `dump/`: everything about items, the bodies of one crate, and what rustc says of
//! them.

use crate::world::{Scope, World};
use derust_body::items::*;
use derust_body::token::{closing, lex, Kind, Mark, Symbol, Symbols};
use derust_body::types::{AssocId, Ty, D};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::Path;
use traits::solve::{Asker, Mode, Rules};
use traits::term::{Terms, K, T};
use traits::world::{head, ByItem, Lang as TraitLang, Sch};

/// What rustc says of one body. Places are offsets in the text.
#[derive(Default)]
pub struct Said {
    pub exprs: Vec<(u32, u32, Ty, Box<str>)>,
    pub binds: Vec<(u32, u32, Ty)>,
    pub calls: Vec<(u32, u32, D, Vec<Ty>)>,
    /// Kind, and each capture as text.
    pub closures: Vec<(u32, u32, D, Box<str>, Vec<String>)>,
    pub odd: Vec<Box<str>>,
    /// Where the body is in the text.
    pub at: (u32, u32),
}

#[derive(Default)]
struct RawBody {
    d: D,
    lo: u32,
    hi: u32,
    kind: u8,
    this: Option<Ty>,
    module: D,
    up: D,
    generics: Generics,
    names: Vec<Box<str>>,
    params: Vec<(u32, u32, Ty)>,
    ret: Option<Ty>,
    used: Vec<(Space, Box<str>, String, Vec<D>, Option<Ty>)>,
    traits: Vec<(Box<str>, Vec<D>)>,
    said: Said,
    const_params: Vec<(u32, Ty)>,
    own: Vec<D>,
}

#[derive(Default)]
struct Raw {
    fns: Vec<(D, Vec<String>, D)>,
    adts: Vec<(D, Vec<String>, Vec<D>, Vec<Ty>)>,
    traits: Vec<(D, Vec<String>, Vec<D>)>,
    inherents: Vec<(D, Vec<String>, Ty, Vec<Ty>, Vec<(Box<str>, char, D, bool)>)>,
    consts: Vec<(D, char, Ty, D, Generics)>,
    aliases: Vec<(D, Ty, Generics)>,
    within: Vec<(D, Space, Box<str>, String, Vec<D>, Option<Ty>)>,
    bodies: Vec<RawBody>,
    edition: u32,
    promotable: FxHashSet<D>,
    qualities: FxHashMap<D, Qualities>,
    defaults: FxHashMap<(D, u32), Ty>,
    seen: FxHashSet<(u8, D)>,
}

fn generics(outer: &str, kinds: &str, unnamed: usize) -> Generics {
    Generics {
        kinds: kinds.trim_end_matches('.').bytes().collect(),
        outer: outer.parse().unwrap_or(0),
        unnamed,
    }
}

impl Raw {
    fn line(&mut self, what: &str, look: &mut dyn FnMut(&str) -> (D, T), line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let w = |i: usize| words.get(i).copied().unwrap_or("");
        let owned = |from: usize| words[from.min(words.len())..].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let num = |i: usize| w(i).parse::<u32>().unwrap_or(0);
        match what {
            "fun" => {
                let d = look(w(1)).0;
                if self.seen.insert((0, d)) {
                    let up = look(w(3).trim_start_matches(['t', 'i'])).0;
                    self.fns.push((d, owned(0), up));
                }
            }
            "adtx" => {
                let d = look(w(1)).0;
                if self.seen.insert((1, d)) {
                    let (mut ds, mut tys, mut i) = (Vec::new(), Vec::new(), 6);
                    for _ in 0..num(5) {
                        ds.push(look(w(i + 1)).0);
                        ds.push(look(w(i + 3)).0);
                        let fields = num(i + 4) as usize;
                        i += 5;
                        for _ in 0..fields {
                            tys.push(look(w(i + 2)).1);
                            i += 3;
                        }
                    }
                    self.adts.push((d, owned(0), ds, tys));
                }
            }
            "traitx" => {
                let d = look(w(1)).0;
                if self.seen.insert((2, d)) {
                    let ds = (0..num(4) as usize).map(|i| look(w(5 + 3 * i + 2)).0).collect();
                    self.traits.push((d, owned(0), ds));
                }
            }
            "inh" => {
                let d = look(w(1)).0;
                if self.seen.insert((3, d)) {
                    let clauses = num(4) as usize;
                    let list = (0..clauses).map(|i| look(w(5 + i)).1).collect();
                    let at = 5 + clauses;
                    let items = (0..num(at) as usize)
                        .map(|i| at + 1 + 4 * i)
                        .map(|i| {
                            (w(i).into(), w(i + 1).chars().next().unwrap_or('?'), look(w(i + 2)).0, w(i + 3) == "1")
                        })
                        .collect();
                    self.inherents.push((d, owned(0), look(w(3)).1, list, items));
                }
            }
            "con" => {
                let d = look(w(1)).0;
                if self.seen.insert((4, d)) {
                    self.consts.push((
                        d,
                        w(3).chars().next().unwrap_or('c'),
                        look(w(4)).1,
                        look(w(5)).0,
                        generics("0", w(6), 0),
                    ))
                }
            }
            "promotable" => {
                self.promotable.insert(look(w(1)).0);
            }
            "qualities" => {
                let has = Qualities { cell: w(2) == "1", drops: w(3) == "1" };
                self.qualities.insert(look(w(1)).0, has);
            }
            "dfl" => {
                self.defaults.entry((look(w(1)).0, num(2))).or_insert(look(w(3)).1);
            }
            "tya" => {
                let d = look(w(1)).0;
                if self.seen.insert((5, d)) {
                    self.aliases.push((d, look(w(2)).1, generics(w(3), w(4), 0)))
                }
            }
            "edition" => self.edition = num(1),
            "body" => {
                let this = (w(5) != "0").then(|| look(w(5)).1);
                self.bodies.push(RawBody {
                    d: look(w(1)).0,
                    lo: num(2),
                    hi: num(3),
                    kind: w(4).as_bytes()[0],
                    this,
                    module: look(w(6)).0,
                    up: look(w(7)).0,
                    generics: generics(w(8), w(9), 0),
                    names: words[10.min(words.len())..].iter().map(|s| (*s).into()).collect(),
                    ..RawBody::default()
                });
            }
            _ => {
                let Some(body) = self.bodies.last_mut() else { return };
                match what {
                    "param" => body.params.push((num(1), num(2), look(w(3)).1)),
                    "own" => body.own = (0..num(1) as usize).map(|i| look(w(2 + i)).0).collect(),
                    "cpt" => body.const_params.push((num(1), look(w(2)).1)),
                    "ret" => body.ret = Some(look(w(1)).1),
                    "n" | "m" => {
                        let i = if what == "n" { 1 } else { 2 };
                        let space = if w(i) == "t" { Space::Types } else { Space::Values };
                        let kind = w(i + 2).to_string();
                        let (mut ds, mut ty) = (Vec::new(), None);
                        match &*kind {
                            "z" | "Z" => ty = Some(look(w(i + 3)).1),
                            "p" | "P" | "N" => {}
                            _ => {
                                for j in i + 3..words.len() {
                                    ds.push(look(w(j)).0)
                                }
                            }
                        }
                        let kind = if matches!(&*kind, "p" | "P" | "N") {
                            format!("{kind} {}", w(i + 3))
                        } else {
                            kind
                        };
                        if what == "n" {
                            body.used.push((space, w(2).into(), kind, ds, ty))
                        } else {
                            let module = look(w(1)).0;
                            self.within.push((module, space, w(3).into(), kind, ds, ty));
                        }
                    }
                    "ts" => body
                        .traits
                        .push((w(1).into(), (0..num(2) as usize).map(|i| look(w(3 + i)).0).collect())),
                    "e" => body.said.exprs.push((num(1), num(2), look(w(3)).1, w(4).into())),
                    "b" => body.said.binds.push((num(1), num(2), look(w(3)).1)),
                    "c" => body.said.calls.push((
                        num(1),
                        num(2),
                        look(w(3)).0,
                        (0..num(4) as usize).map(|i| look(w(5 + i)).1).collect(),
                    )),
                    "k" => body.said.closures.push((
                        num(1),
                        num(2),
                        look(w(3)).0,
                        w(4).into(),
                        owned(6).into_iter().filter(|c| !c.is_empty()).collect(),
                    )),
                    "odd" => body.said.odd.push(w(1).into()),
                    _ => {}
                }
            }
        }
    }
}

/// The world of one crate, from `dir`: std, all other crates, and its own text.
pub fn load(dir: &Path, krate: &str) -> Result<(World, Vec<Said>), String> {
    let fail = |e: std::io::Error| e.to_string();
    let mut w = traits::world::World::new();
    let mut raw = Raw::default();
    let own = format!("{krate}+own");
    // Only what the crate itself sees is of interest: the first line of its own file says which crates.
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(fail)?
        .map(|e| e.expect("a file").path())
        .filter(|p| p.extension().is_some_and(|e| e == "world"))
        .collect();
    files.retain(|p| {
        p.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s != krate && !s.ends_with("+own"))
    });
    files.sort_by_key(|p| (!p.ends_with("std.world"), p.clone()));
    files.insert(0, dir.join(format!("{own}.world")));
    files.push(dir.join(format!("{own}.bodies")));
    let sees = std::fs::read_to_string(dir.join(format!("{krate}.world"))).map_err(fail)?;
    let sees: FxHashSet<u64> = sees
        .lines()
        .find_map(|l| l.strip_prefix("sees "))
        .ok_or("no line `sees`")?
        .split(' ')
        .filter_map(|h| u64::from_str_radix(h, 16).ok())
        .collect();
    for path in files {
        // A file of a crate that is not seen adds nothing.
        let is_own = path.to_str().is_some_and(|p| p.contains("+own"));
        if !is_own && !path.ends_with("std.world") {
            let first = std::fs::read_to_string(&path).map_err(fail)?;
            let me = first
                .lines()
                .find_map(|l| l.strip_prefix("sees "))
                .and_then(|l| u64::from_str_radix(l.split(' ').next()?, 16).ok());
            if !me.is_some_and(|me| sees.contains(&me)) {
                continue;
            }
        }
        w.read(&path, |_, what, look, line| raw.line(what, look, line)).map_err(fail)?;
    }
    fill(w, raw, std::fs::read_to_string(dir.join(format!("{krate}.rs"))).map_err(fail)?, &sees)
}

/// Bounds without `T: Sized`, `T: Destruct` and lifetimes, and the parameters that must be `Sized`.
fn needs(w: &traits::world::World, clauses: &[Sch]) -> (Vec<Sch>, Vec<u32>) {
    let (mut needs, mut sized) = (Vec::new(), Vec::new());
    for clause in clauses {
        let node = w.g.node(clause.e);
        match node.k {
            K::Trait(d) => match w.traits.get(&d).map(|t| t.lang) {
                Some(TraitLang::Sized) => {
                    if let K::Param(n) = w.g.node(node.kids[0]).k {
                        sized.push(n)
                    } else {
                        needs.push(*clause)
                    }
                }
                // Every type has these.
                Some(TraitLang::MetaSized | TraitLang::Destruct) => {}
                _ => needs.push(*clause),
            },
            K::Eq | K::For(_) => needs.push(*clause),
            _ => {}
        }
    }
    (needs, sized)
}

fn fill(
    mut w: traits::world::World,
    mut raw: Raw,
    text: String,
    sees: &FxHashSet<u64>,
) -> Result<(World, Vec<Said>), String> {
    let mut symbols = Symbols::default();
    let mut paths: FxHashMap<&str, D> = FxHashMap::default();
    for (i, def) in w.defs.iter().enumerate() {
        paths.entry(&def.path).or_insert(D(i as u32));
    }
    // The lab's data are older than these two rows, and are left as they are: here they stand by path.
    if raw.promotable.is_empty() && raw.qualities.is_empty() {
        for line in include_str!("../qualities.txt").lines() {
            let words: Vec<&str> = line.split(' ').collect();
            match (words[0], words.get(1).and_then(|path| paths.get(path))) {
                ("promotable", Some(d)) => {
                    raw.promotable.insert(*d);
                }
                ("qualities", Some(d)) => {
                    raw.qualities
                        .insert(*d, Qualities { cell: words[2] == "1", drops: words[3] == "1" });
                }
                _ => {}
            }
        }
    }
    let lang = Lang::by_path(|name| paths.get(name).copied()).map_err(|name| format!("no {name}"))?;
    // Crates by the solver's numbers.
    let mut seen = vec![false; w.crates.len()];
    for (hash, n) in &w.crates {
        if sees.contains(hash) {
            seen[*n as usize] = true
        }
    }
    let erased = w.erased;
    let erase = |w: &traits::world::World, ty: Ty| Terms::new(&w.g).erase(ty);
    // Also those that the signature's own `for` binds.
    let open = |w: &traits::world::World, ty: Ty| {
        let mut ts = Terms::new(&w.g);
        let ty = ts.erase(ty);
        ts.open(ty, &vec![erased; 64])
    };

    let mut adts = ByItem::<Adt>::default();
    let mut constructors: FxHashMap<D, (AdtId, u32)> = FxHashMap::default();
    let mut variant_of: FxHashMap<D, u32> = FxHashMap::default();
    for (d, words, ds, tys) in raw.adts {
        let mut variants = Vec::new();
        let (mut i, mut ty) = (6, tys.into_iter());
        for v in 0..words[5].parse::<u32>().unwrap_or(0) {
            let count: usize = words[i + 4].parse().map_err(|_| format!("fields of {words:?}"))?;
            let shape = match &*words[i + 2] {
                "t" => Shape::Tuple,
                "u" => Shape::Unit,
                _ => Shape::Named,
            };
            let name = symbols.intern(&words[i]);
            let (vd, ctor) = (ds[2 * v as usize], ds[2 * v as usize + 1]);
            variant_of.insert(vd, v);
            i += 5;
            let mut fields = Vec::new();
            for _ in 0..count {
                fields.push(Field {
                    name: symbols.intern(&words[i]),
                    public: words[i + 1] == "1",
                    ty: erase(&w, ty.next().expect("one for each field")),
                });
                i += 3;
            }
            let constructor = (shape == Shape::Tuple).then(|| {
                constructors.insert(ctor, (AdtId(d.0), v));
                FnId(ctor.0)
            });
            variants.push(Variant { name, shape, fields, constructor });
        }
        let g: Vec<&str> = words[4].split(',').collect();
        let needs = needs(&w, w.adts.get(&d).map_or(&[], |a| &a.clauses)).0;
        adts.insert(
            d,
            Adt {
                name: symbols.intern(&words[2]),
                generics: generics(g[0], g[1], 0),
                is_enum: words[3] == "e",
                is_union: words[3] == "u",
                krate: w.defs[d.0 as usize].krate,
                variants,
                needs,
                inhabited: false,
            },
        );
    }

    inhabit(&w, &mut adts);
    let mut fns = ByItem::<Func>::default();
    let func = |w: &traits::world::World,
                d: D,
                name: Symbol,
                container: Container,
                has_self: bool,
                public: bool,
                generics: Generics| {
        let item = w.fns.get(&d)?;
        let node = w.g.node(item.sig.x);
        let K::FnPtr(how, _) = node.k else { return None };
        let how = w.g.texts.lock().expect("nobody else is here").1[how as usize].clone();
        let mut tys: Vec<Ty> = node.kids.iter().map(|ty| open(w, *ty)).collect();
        let ret = tys.pop()?;
        let (needs, sized) = needs(w, &item.clauses);
        // How exactly is told when all types and traits are there.
        let receiver = if has_self { Receiver::Other } else { Receiver::None };
        Some(Func {
            name,
            generics,
            params: tys,
            ret,
            receiver,
            container,
            public,
            variadic: how.split(',').nth(1) == Some("1"),
            is_promotable: raw.promotable.contains(&d),
            needs,
            sized,
        })
    };
    for (d, words, up) in raw.fns {
        let container = match words[3].as_bytes()[0] {
            b't' => Container::Trait(TraitId(up.0)),
            b'i' => Container::Impl(ImplId(up.0)),
            _ => Container::None,
        };
        let g = generics(&words[9], &words[10], words[7].parse().unwrap_or(0));
        if let Some(f) = func(&w, d, symbols.intern(&words[2]), container, words[4] == "1", words[6] == "1", g) {
            fns.insert(d, f);
        }
    }
    for (d, (adt, variant)) in &constructors {
        let item = &adts[&D(adt.0)];
        let g = Generics { kinds: item.generics.kinds.clone(), outer: 0, unnamed: 0 };
        if let Some(f) =
            func(&w, *d, item.variants[*variant as usize].name, Container::Constructor(*adt, *variant), false, true, g)
        {
            fns.insert(*d, f);
        }
    }

    let mut traits = ByItem::<Trait>::default();
    let mut consts = ByItem::<Const>::default();
    for (d, words, ds) in raw.traits {
        let g: Vec<&str> = words[3].split(',').collect();
        let mut item = Trait {
            name: symbols.intern(&words[2]),
            generics: generics(g[0], g[1], 0),
            fns: Vec::new(),
            consts: Vec::new(),
            assocs: Vec::new(),
            supers: Vec::new(),
        };
        for (i, of) in ds.into_iter().enumerate() {
            let name = symbols.intern(&words[5 + 3 * i]);
            match &*words[5 + 3 * i + 1] {
                "f" => item.fns.push((name, FnId(of.0))),
                "t" => item.assocs.push((name, AssocId(of.0))),
                _ => item.consts.push((name, ConstId(of.0))),
            }
        }
        let params: Vec<Ty> = item
            .generics
            .kinds
            .iter()
            .enumerate()
            .map(|(n, k)| {
                if *k == b'r' {
                    erased
                } else {
                    w.g.mk(K::Param(n as u32), &[])
                }
            })
            .collect();
        let own = w.g.mk(K::Trait(d), &params);
        let mut asker = Asker::new(&w, Rules::Old, Mode::Check);
        for goal in asker.supertraits(own) {
            let node = w.g.node(goal);
            let (inner, count) = if let K::For(n) = node.k {
                (node.kids[0], n)
            } else {
                (goal, 0)
            };
            let inner = asker.ts.open(inner, &vec![erased; count as usize]);
            if let K::Trait(of) = w.g.node(inner).k {
                item.supers.push((TraitId(of.0), inner))
            }
        }
        traits.insert(d, item);
    }
    for (d, kind, ty, up, generics) in raw.consts {
        let container = if up == D(0) {
            Container::None
        } else if traits.contains_key(&up) {
            Container::Trait(TraitId(up.0))
        } else {
            Container::Impl(ImplId(up.0))
        };
        consts.insert(d, Const { ty: erase(&w, ty), generics, is_static: kind != 'c', container });
    }
    let mut aliases = ByItem::<Alias>::default();
    for (d, ty, generics) in raw.aliases {
        aliases.insert(d, Alias { ty: erase(&w, ty), generics })
    }

    let defaults = raw
        .defaults
        .iter()
        .map(|((d, param), ty)| ((d.0, *param), erase(&w, *ty)))
        .collect();
    let mut inherents = ByItem::<Inherent>::default();
    let mut inherent: FxHashMap<(Head, Symbol), Vec<Member>> = FxHashMap::default();
    for (d, words, ty, clauses, items) in raw.inherents {
        let ty = erase(&w, ty);
        let Some(of) = head(&Terms::new(&w.g), ty) else {
            continue;
        };
        let krate = w.defs[d.0 as usize].krate;
        if !seen.get(krate as usize).copied().unwrap_or(false) {
            continue;
        }
        let clauses: Vec<Sch> = clauses.into_iter().map(|c| Sch { e: erase(&w, c), x: c }).collect();
        inherents.insert(
            d,
            Inherent {
                generics: generics("0", &words[2], 0),
                self_ty: ty,
                needs: needs(&w, &clauses).0,
                krate,
            },
        );
        for (name, kind, of_item, public) in items {
            // What is private in another crate does not exist here.
            if !public && Some(&krate) != w.defs.get(raw.bodies.first().map_or(0, |b| b.d.0) as usize).map(|d| &d.krate)
            {
                continue;
            }
            let list = inherent.entry((of, symbols.intern(&name))).or_default();
            match kind {
                'f' => list.push(Member::Fn(FnId(of_item.0))),
                'c' => list.push(Member::Const(ConstId(of_item.0))),
                _ => {}
            }
        }
    }

    // How each method takes its `Self`.
    let mut odd_methods: FxHashSet<Symbol> = FxHashSet::default();
    let methods = traits
        .iter()
        .flat_map(|(_, of)| {
            of.fns
                .iter()
                .map(|f| (f.1, of.supers.first().map(|own| w.g.node(own.1).kids[0])))
        })
        .chain(inherent.values().flatten().filter_map(|member| {
            if let Member::Fn(id) = member {
                Some((*id, None))
            } else {
                None
            }
        }));
    for (id, own) in methods {
        let Some(func) = fns.get_mut(&D(id.0)) else { continue };
        let own = own.or_else(|| {
            if let Container::Impl(of) = func.container {
                inherents.get(&D(of.0)).map(|i| i.self_ty)
            } else {
                None
            }
        });
        if func.receiver == Receiver::None {
            continue;
        }
        let (Some(own), Some(&param)) = (own, func.params.first()) else {
            continue;
        };
        let node = w.g.node(param);
        func.receiver = match node.k {
            _ if param == own => Receiver::Value,
            K::Ref(mutable) if node.kids[1] == own => Receiver::Ref { mutable },
            _ => Receiver::Other,
        };
        if func.receiver == Receiver::Other {
            odd_methods.insert(func.name);
        }
    }

    // Names.
    let def = |w: &traits::world::World, kind: &str, ds: &[D], ty: Option<Ty>| -> Option<Def> {
        let n = |i: usize| ds.get(i).copied();
        Some(match kind.split_once(' ') {
            Some(("p", name)) => Def::Type(w.prims[traits::term::PRIMS.iter().position(|p| *p == name)?]),
            Some(("P", n)) => Def::Param(n.parse().ok()?),
            Some(("N", n)) => Def::ConstParam(n.parse().ok()?),
            _ => match kind {
                "z" => Def::Type(erase(w, ty?)),
                "Z" => Def::SelfCtor(erase(w, ty?)),
                "M" => Def::Module(ModuleId(n(0)?.0)),
                "S" | "K" => Def::Adt(AdtId(n(0)?.0)),
                "V" => Def::Variant(AdtId(n(0)?.0), *variant_of.get(&n(1)?)?),
                "T" => Def::Trait(TraitId(n(0)?.0)),
                "A" => Def::Alias(AliasId(n(0)?.0)),
                "F" => Def::Fn(FnId(n(0)?.0)),
                "C" => Def::Const(ConstId(n(0)?.0)),
                _ => return None,
            },
        })
    };
    let mut modules: FxHashMap<(ModuleId, Space, Symbol), Def> = FxHashMap::default();
    for (module, space, name, kind, ds, ty) in &raw.within {
        if let Some(is) = def(&w, kind, ds, *ty) {
            modules.insert((ModuleId(module.0), *space, symbols.intern(name)), is);
        }
    }
    // One scope for each module, with all names that its bodies use; a body has one within it, for its parameters,
    // `Self`, and names that mean something else to it, as items in blocks do.
    let mut scopes: Vec<Scope> = Vec::new();
    let mut scope_of: FxHashMap<D, ScopeId> = FxHashMap::default();
    let mut toks = Vec::new();
    let mut bodies = Vec::new();
    let mut said = Vec::new();
    for body in raw.bodies {
        let outer = *scope_of.entry(body.module).or_insert_with(|| {
            scopes.push(Scope::default());
            ScopeId::new(scopes.len() - 1)
        });
        let mut own = Scope { parent: Some(outer), ..Scope::default() };
        let mut unknown = false;
        for (space, name, kind, ds, ty) in &body.used {
            let Some(is) = def(&w, kind, ds, *ty) else {
                unknown = true;
                continue;
            };
            let key = (*space, symbols.intern(name));
            if matches!(is, Def::Param(_) | Def::ConstParam(_) | Def::SelfCtor(_)) || &**name == "Self" {
                own.names.insert(key, is);
                continue;
            }
            let there = *scopes[outer.index()].names.entry(key).or_insert(is);
            if there != is {
                own.names.insert(key, is);
            }
        }
        for (name, list) in &body.traits {
            let key = symbols.intern(name);
            let list: Vec<TraitId> = list.iter().map(|d| TraitId(d.0)).collect();
            let there = scopes[outer.index()].traits.entry(key).or_insert_with(|| list.clone());
            if *there != list {
                own.traits.insert(key, list);
            }
        }
        if let Some(this) = body.this {
            own.names
                .entry((Space::Types, symbols.intern("Self")))
                .or_insert(Def::Type(erase(&w, this)));
        }
        scopes.push(own);
        let scope = ScopeId::new(scopes.len() - 1);
        let mut take = |lo: u32, hi: u32| {
            let from = toks.len() as u32;
            let ok = lex(&text[lo as usize..hi as usize], lo, &mut symbols, &mut toks);
            without_attributes(&mut toks, from as usize);
            (from..toks.len() as u32, ok)
        };
        let mut params = Vec::new();
        for (lo, hi, ty) in &body.params {
            params.push(Param { pattern: take(*lo, *hi).0, ty: open(&w, *ty) })
        }
        let (range, ok) = take(body.lo, body.hi);
        let mut told = body.said;
        told.at = (body.lo, body.hi);
        if let Err((_, why)) = ok {
            told.odd.push(why.into())
        }
        if unknown {
            told.odd.push("name".into())
        }
        // Which closure is which, by where its text begins.
        // rustc counts brackets around an expression as part of it, the reader does not.
        let begins = |at: u32| {
            let rest = &text[at as usize..];
            at + (rest.len() - rest.trim_start_matches(|c: char| c == '(' || c.is_whitespace()).len()) as u32
        };
        let closures = told.closures.iter().map(|k| (begins(k.0), k.2)).collect();
        for e in &mut told.exprs {
            e.2 = erase(&w, e.2)
        }
        for b in &mut told.binds {
            b.2 = erase(&w, b.2)
        }
        for c in &mut told.calls {
            for ty in &mut c.3 {
                *ty = erase(&w, *ty)
            }
        }
        // What rustc has only in its own form of the text: conditions with `let`, and the text of a `format_args!`.
        told.exprs.retain(|e| {
            !text[e.0 as usize..].starts_with("let ")
                && !(text[e.0 as usize..].starts_with(['"', 'r'])
                    && text[..e.0 as usize].trim_end().ends_with("format_args!("))
        });
        let env = w.item_envs.get(&body.d).copied().unwrap_or(0);
        let own_trait = w.impl_of.get(&body.up).and_then(|i| {
            let goal = w.impls[*i as usize].head.e;
            if let K::Trait(of) = w.g.node(goal).k {
                Some((TraitId(of.0), goal))
            } else {
                None
            }
        });
        let ret = body.ret.ok_or("a body without a result")?;
        bodies.push(Body {
            d: body.d,
            owner: if body.kind == b'f' { Owner::Fn } else { Owner::Const },
            scope,
            toks: range,
            params,
            ret: open(&w, ret),
            env,
            generics: body.generics,
            own_trait,
            own: body.own,
            const_params: body.const_params.iter().map(|c| (c.0, erase(&w, c.1))).collect(),
            closures,
        });
        said.push(told);
        let _ = body.names;
    }
    let krate = bodies.first().map_or(0, |b| w.defs[b.d.0 as usize].krate);
    w.lang.shrink_to_fit();
    let _ = (Kind::End, Mark(0));
    Ok((
        World {
            w,
            text,
            symbols,
            lang,
            krate,
            sees: seen,
            toks,
            scopes,
            modules,
            bodies,
            fns,
            adts,
            traits,
            inherents,
            consts,
            qualities: raw.qualities,
            aliases,
            inherent,
            odd_methods,
            defaults,
            edition: raw.edition,
        },
        said,
    ))
}

/// Finds the types of which there is a value for sure: some variant has only fields that are. In rounds, as they name
/// each other.
fn inhabit(w: &traits::world::World, adts: &mut ByItem<Adt>) {
    fn sure(w: &traits::world::World, adts: &ByItem<Adt>, ty: Ty) -> bool {
        let node = w.g.node(ty);
        match node.k {
            K::Prim(p) => p != traits::term::prim::NEVER,
            K::Ref(_) | K::Ptr(_) | K::Slice | K::Dyn | K::FnPtr(..) | K::FnDef(_) => true,
            K::Tuple => node.kids.iter().all(|ty| sure(w, adts, *ty)),
            K::Array => sure(w, adts, node.kids[0]),
            K::Adt(d) => adts.get(&d).is_some_and(|adt| adt.inhabited),
            _ => false,
        }
    }
    let mut open: Vec<D> = adts.iter().map(|(d, _)| *d).collect();
    loop {
        let found: Vec<D> = open
            .iter()
            .copied()
            .filter(|d| adts[d].variants.iter().any(|v| v.fields.iter().all(|f| sure(w, adts, f.ty))))
            .collect();
        if found.is_empty() {
            return;
        }
        open.retain(|d| !found.contains(d));
        for d in found {
            if let Some(adt) = adts.get_mut(&d) {
                adt.inhabited = true
            }
        }
    }
}

/// Attributes say nothing to a checker: what they configure out is gone already.
pub fn without_attributes(toks: &mut Vec<derust_body::token::Tok>, from: usize) {
    let (mut read, mut write) = (from, from);
    while read < toks.len() {
        let kind = |i: usize| toks.get(i).map_or(Kind::End, |t| t.kind);
        let open = if kind(read + 1) == Kind::Not {
            read + 2
        } else {
            read + 1
        };
        if kind(read) == Kind::Pound
            && kind(open) == Kind::OpenBracket
            && let Some(close) = closing(toks, open)
        {
            read = close + 1;
            continue;
        }
        toks[write] = toks[read];
        (read, write) = (read + 1, write + 1);
    }
    toks.truncate(write);
}
