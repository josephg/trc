//! Fills the world from the files of `dump/`: everything about items, the bodies of one crate, and what rustc says of
//! them.

use crate::world::{Scope, World};
use derust_body::items::*;
use derust_body::token::{closing, lex, Kind, Symbol, Symbols, Tok};
use derust_body::types::{AssocId, ClosureItem, OpaqueId, Ty};
use derust_traits::heads::Head;
use derust_traits::ids::{CoroutineId, Crates};
use derust_traits::items::{Items, LangTrait, Scheme};
use derust_traits::known::{Mode, Rules};
use derust_traits::solve::{Asker, Own};
use derust_traits::term::{Kind as TermKind, Mutability, Primitive};
use derust_traits::terms::Terms;
use derust_traits_world::{ItemNumber, Words};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::Path;

/// What rustc says of one body. Places are offsets in the text.
#[derive(Default)]
pub struct Said {
    pub exprs: Vec<(u32, u32, Ty, Box<str>)>,
    pub binds: Vec<(u32, u32, Ty)>,
    pub calls: Vec<(u32, u32, FnId, Vec<Ty>)>,
    /// Kind, and each capture as text.
    pub closures: Vec<(u32, u32, ClosureItem, Box<str>, Vec<String>)>,
    pub odd: Vec<Box<str>>,
    /// The types of `let` and `as` with their lifetimes, and how many are left out as they have a hole.
    pub written: Vec<Ty>,
    pub with_holes: usize,
    /// Where the body is in the text.
    pub at: (u32, u32),
}

#[derive(Default)]
struct RawBody {
    d: ItemNumber,
    lo: u32,
    hi: u32,
    kind: u8,
    this: Option<Ty>,
    module: ItemNumber,
    up: ItemNumber,
    generics: Generics,
    names: Vec<Box<str>>,
    /// With the type as rustc has it for the body, and as it is written.
    params: Vec<(u32, u32, Scheme)>,
    ret: Option<Scheme>,
    used: Vec<(Space, Box<str>, String, Vec<ItemNumber>, Option<Ty>)>,
    traits: Vec<(Box<str>, Vec<ItemNumber>)>,
    said: Said,
    const_params: Vec<ConstParam>,
    own: Vec<ItemNumber>,
}

#[derive(Default)]
struct Raw {
    fns: Vec<(ItemNumber, Vec<String>, ItemNumber)>,
    adts: Vec<(ItemNumber, Vec<String>, Vec<ItemNumber>, Vec<Ty>)>,
    traits: Vec<(ItemNumber, Vec<String>, Vec<ItemNumber>)>,
    inherents: Vec<(ItemNumber, Vec<String>, Ty, Vec<Ty>, Vec<(Box<str>, char, ItemNumber, bool)>)>,
    consts: Vec<(ItemNumber, char, Ty, ItemNumber, Generics)>,
    aliases: Vec<(ItemNumber, Ty, Generics)>,
    /// Parameters of aliases that are constants, with their types.
    alias_consts: Vec<(ItemNumber, ConstParam)>,
    within: Vec<(ItemNumber, Space, Box<str>, String, Vec<ItemNumber>, Option<Ty>)>,
    bodies: Vec<RawBody>,
    edition: u32,
    promotable: FxHashSet<ItemNumber>,
    qualities: FxHashMap<ItemNumber, Qualities>,
    /// With the feature that it needs.
    unstable: Vec<(ItemNumber, Box<str>)>,
    features: Vec<String>,
    defaults: FxHashMap<(ItemNumber, u32), Ty>,
    seen: FxHashSet<(u8, ItemNumber)>,
}

fn param_kind(letter: char) -> ParamKind {
    match letter {
        'r' => ParamKind::Lifetime,
        't' => ParamKind::Type,
        'c' => ParamKind::Const,
        _ => panic!("a parameter of the kind {letter}"),
    }
}
fn generics(outer: &str, kinds: &str, unnamed: usize) -> Generics {
    Generics {
        kinds: kinds.trim_end_matches('.').chars().map(param_kind).collect(),
        outer: outer.parse().unwrap_or(0),
        unnamed,
        consts: Box::default(),
    }
}

impl Raw {
    fn line(&mut self, what: &str, numbered: &Words) {
        let words: Vec<&str> = numbered.line.split(' ').collect();
        // What is not there is number 0, which stands for nobody.
        let or_none = |word: &str| if word.parse::<u32>().is_ok() { word } else { "0" }.to_string();
        let item = |word: &str| numbered.item_at(&or_none(word));
        let term = |word: &str| numbered.term_at(&or_none(word));
        let w = |i: usize| words.get(i).copied().unwrap_or("");
        // The lab's data are older than the second one.
        let both = |erased: usize, written: usize| Scheme {
            erased: term(w(erased)),
            written: term(if w(written).is_empty() { w(erased) } else { w(written) }),
        };
        let owned = |from: usize| words[from.min(words.len())..].iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let num = |i: usize| w(i).parse::<u32>().unwrap_or(0);
        match what {
            "fun" => {
                let d = item(w(1));
                if self.seen.insert((0, d)) {
                    let up = item(w(3).trim_start_matches(['t', 'i']));
                    self.fns.push((d, owned(0), up));
                }
            }
            "adtx" => {
                let d = item(w(1));
                if self.seen.insert((1, d)) {
                    let (mut ds, mut tys, mut i) = (Vec::new(), Vec::new(), 6);
                    for _ in 0..num(5) {
                        ds.push(item(w(i + 1)));
                        ds.push(item(w(i + 3)));
                        let fields = num(i + 4) as usize;
                        i += 5;
                        for _ in 0..fields {
                            tys.push(term(w(i + 2)));
                            i += 3;
                        }
                    }
                    self.adts.push((d, owned(0), ds, tys));
                }
            }
            "traitx" => {
                let d = item(w(1));
                if self.seen.insert((2, d)) {
                    let ds = (0..num(4) as usize).map(|i| item(w(5 + 3 * i + 2))).collect();
                    self.traits.push((d, owned(0), ds));
                }
            }
            "inh" => {
                let d = item(w(1));
                if self.seen.insert((3, d)) {
                    let clauses = num(4) as usize;
                    let list = (0..clauses).map(|i| term(w(5 + i))).collect();
                    let at = 5 + clauses;
                    let items = (0..num(at) as usize)
                        .map(|i| at + 1 + 4 * i)
                        .map(|i| (w(i).into(), w(i + 1).chars().next().unwrap_or('?'), item(w(i + 2)), w(i + 3) == "1"))
                        .collect();
                    self.inherents.push((d, owned(0), term(w(3)), list, items));
                }
            }
            "con" => {
                let d = item(w(1));
                if self.seen.insert((4, d)) {
                    self.consts.push((
                        d,
                        w(3).chars().next().unwrap_or('c'),
                        term(w(4)),
                        item(w(5)),
                        generics("0", w(6), 0),
                    ))
                }
            }
            "promotable" => {
                self.promotable.insert(item(w(1)));
            }
            "unstable" => self.unstable.push((item(w(1)), w(2).into())),
            "features" => self.features = owned(1),
            "qualities" => {
                let has = Qualities { cell: w(2) == "1", drops: w(3) == "1" };
                self.qualities.insert(item(w(1)), has);
            }
            "dfl" => {
                self.defaults.entry((item(w(1)), num(2))).or_insert(term(w(3)));
            }
            "tya" => {
                let d = item(w(1));
                if self.seen.insert((5, d)) {
                    self.aliases.push((d, term(w(2)), generics(w(3), w(4), 0)))
                }
            }
            "tyac" => self
                .alias_consts
                .push((item(w(1)), ConstParam { number: num(2), ty: term(w(3)) })),
            "edition" => self.edition = num(1),
            "body" => {
                let this = (w(5) != "0").then(|| term(w(5)));
                self.bodies.push(RawBody {
                    d: item(w(1)),
                    lo: num(2),
                    hi: num(3),
                    kind: w(4).as_bytes()[0],
                    this,
                    module: item(w(6)),
                    up: item(w(7)),
                    generics: generics(w(8), w(9), 0),
                    names: words[10.min(words.len())..].iter().map(|s| (*s).into()).collect(),
                    ..RawBody::default()
                });
            }
            _ => {
                let Some(body) = self.bodies.last_mut() else { return };
                match what {
                    "param" => body.params.push((num(1), num(2), both(3, 5))),
                    "own" => body.own = (0..num(1) as usize).map(|i| item(w(2 + i))).collect(),
                    "cpt" => body.const_params.push(ConstParam { number: num(1), ty: term(w(2)) }),
                    "ret" => body.ret = Some(both(1, 2)),
                    "n" | "m" => {
                        let i = if what == "n" { 1 } else { 2 };
                        let space = if w(i) == "t" { Space::Types } else { Space::Values };
                        let kind = w(i + 2).to_string();
                        let (mut ds, mut ty) = (Vec::new(), None);
                        match &*kind {
                            "z" | "Z" => ty = Some(term(w(i + 3))),
                            "p" | "P" | "N" => {}
                            _ => {
                                for j in i + 3..words.len() {
                                    ds.push(item(w(j)))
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
                            let module = item(w(1));
                            self.within.push((module, space, w(3).into(), kind, ds, ty));
                        }
                    }
                    "ts" => body
                        .traits
                        .push((w(1).into(), (0..num(2) as usize).map(|i| item(w(3 + i))).collect())),
                    "e" => body.said.exprs.push((num(1), num(2), term(w(3)), w(4).into())),
                    "b" => body.said.binds.push((num(1), num(2), term(w(3)))),
                    "c" => body.said.calls.push((
                        num(1),
                        num(2),
                        FnId(item(w(3)).0),
                        (0..num(4) as usize).map(|i| term(w(5 + i))).collect(),
                    )),
                    "k" => body.said.closures.push((
                        num(1),
                        num(2),
                        ClosureItem(item(w(3)).0),
                        w(4).into(),
                        owned(6).into_iter().filter(|c| !c.is_empty()).collect(),
                    )),
                    "u" => body.said.written.push(term(w(1))),
                    "uh" => body.said.with_holes = num(1) as usize,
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
    let mut w = derust_traits_world::World::new();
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
        w.read(&path, |_, what, words| raw.line(what, words)).map_err(fail)?;
    }
    w.work_out_variances();
    fill(w, raw, std::fs::read_to_string(dir.join(format!("{krate}.rs"))).map_err(fail)?, &sees)
}

fn is_about_lifetimes(w: &derust_traits_world::World, clause: Scheme) -> bool {
    matches!(w.terms().kind(clause.written), TermKind::Outlives | TermKind::TypeOutlives)
}
/// The lifetimes that have a name in a body: those of its item and of what that stands in, and those that only its
/// signature names, which have numbers from `World` and the number of the item that is their name.
fn lifetimes(w: &derust_traits_world::World, body: &RawBody) -> Vec<(String, Ty)> {
    let mut found = Vec::new();
    let named = body.names.iter().zip(&body.generics.kinds).zip(0..);
    for ((name, _), n) in named.filter(|((_, kind), _)| **kind == ParamKind::Lifetime) {
        found.push((name.to_string(), w.terms().make(TermKind::Named(n), &[])))
    }
    let terms = Terms::new(w.terms());
    for ty in body.params.iter().map(|param| param.2).chain(body.ret) {
        terms.visit(ty.written, &mut |term| {
            if let Some(name) = w.name_of_lifetime(term) {
                found.push((name.to_string(), term))
            }
            true
        })
    }
    found
}

/// Bounds without `T: Sized`, `T: Destruct` and lifetimes, and the parameters that must be `Sized`.
fn needs(w: &derust_traits_world::World, clauses: &[Scheme]) -> (Vec<Scheme>, Vec<u32>) {
    let (mut needs, mut sized) = (Vec::new(), Vec::new());
    for clause in clauses {
        match w.terms().kind(clause.erased) {
            TermKind::Trait(id) => match w.trait_(id).and_then(|t| t.lang) {
                Some(LangTrait::Sized) => {
                    if let TermKind::Param(n) = w.terms().kind(w.terms().children(clause.erased)[0]) {
                        sized.push(n)
                    } else {
                        needs.push(*clause)
                    }
                }
                // Every type has these.
                Some(LangTrait::MetaSized | LangTrait::Destruct) => {}
                _ => needs.push(*clause),
            },
            TermKind::Equal | TermKind::ForAll(_) => needs.push(*clause),
            _ => {}
        }
    }
    (needs, sized)
}

fn fill(
    mut w: derust_traits_world::World,
    mut raw: Raw,
    text: String,
    sees: &FxHashSet<u64>,
) -> Result<(World, Vec<Said>), String> {
    let mut symbols = Symbols::default();
    let mut paths: FxHashMap<String, ItemNumber> = FxHashMap::default();
    for (item, path) in w.paths() {
        if !paths.contains_key(path) {
            paths.insert(path.to_string(), item);
        }
    }
    // The lab's data are older than these two rows, and are left as they are: here they stand by path.
    if raw.promotable.is_empty() && raw.qualities.is_empty() {
        for line in include_str!("../qualities.txt").lines() {
            let words: Vec<&str> = line.split(' ').collect();
            match (words[0], words.get(1).and_then(|path| paths.get(*path))) {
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
    let lang = Lang::by_path(|name| paths.get(name).map(|item| item.0)).map_err(|name| format!("no {name}"))?;
    let own_crate = w.krate_of(raw.bodies.first().map_or(ItemNumber(0), |b| b.d));
    // Crates by the solver's numbers.
    let seen: Crates = sees.iter().filter_map(|hash| w.crate_with(*hash)).collect();
    let erased = w.terms().erased();
    let erase = |w: &derust_traits_world::World, ty: Ty| Terms::new(w.terms()).erase(ty);
    let scheme = |w: &derust_traits_world::World, ty: Ty| Scheme { erased: erase(w, ty), written: ty };
    // Also those that the signature's own `for` binds.
    let open = |w: &derust_traits_world::World, ty: Ty| {
        let mut ts = Terms::new(w.terms());
        let ty = ts.erase(ty);
        ts.open(ty, &vec![erased; 64])
    };

    let mut adts = FxHashMap::<AdtId, Adt>::default();
    let mut constructors: FxHashMap<FnId, (AdtId, u32)> = FxHashMap::default();
    let mut variant_of: FxHashMap<ItemNumber, u32> = FxHashMap::default();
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
                    // What is private is so in all of its crate here.
                    within: (words[i + 1] != "1").then(|| ModuleId(w.krate_of(d).0)),
                    ty: scheme(&w, ty.next().expect("one for each field")),
                });
                i += 3;
            }
            let constructor = (shape == Shape::Tuple).then(|| {
                constructors.insert(FnId(ctor.0), (AdtId(d.0), v));
                FnId(ctor.0)
            });
            // The data are of valid programs: what only invalid ones run into is not in them.
            variants.push(Variant { name, shape, is_numbered: false, is_open: false, fields, constructor });
        }
        let g: Vec<&str> = words[4].split(',').collect();
        let clauses: &[Scheme] = w.adt(AdtId(d.0)).map_or(&[], |a| &a.clauses);
        let needs = needs(&w, clauses).0;
        let consts = const_params(w.terms(), clauses);
        adts.insert(
            AdtId(d.0),
            Adt {
                is_open: false,
                is_non_exhaustive: false,
                name: symbols.intern(&words[2]),
                generics: Generics { consts, ..generics(g[0], g[1], 0) },
                is_enum: words[3] == "e",
                is_union: words[3] == "u",
                krate: w.krate_of(d),
                variants,
                needs,
                inhabited: false,
            },
        );
    }

    inhabit(&w, &mut adts);
    let mut fns = FxHashMap::<FnId, Func>::default();
    let func = |w: &derust_traits_world::World,
                id: FnId,
                name: Symbol,
                container: Container,
                has_self: bool,
                is_public: bool,
                mut generics: Generics| {
        let item = w.signature(id)?;
        let TermKind::FnPointer(header, _) = w.terms().kind(item.signature.written) else {
            return None;
        };
        generics.consts = const_params(w.terms(), &item.clauses);
        let mut tys: Vec<Ty> = w
            .terms()
            .children(item.signature.written)
            .iter()
            .map(|ty| open(w, *ty))
            .collect();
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
            within: (!is_public).then(|| ModuleId(w.krate_of(ItemNumber(id.0)).0)),
            variadic: header.variadic,
            is_promotable: raw.promotable.contains(&ItemNumber(id.0)),
            consts_as_args: Box::default(),
            is_unsafe: false,
            has_features: false,
            was_safe: false,
            unstable: None,
            needs,
            sized,
        })
    };
    for (d, words, up) in raw.fns {
        let container = match words[3].as_bytes()[0] {
            b't' => Container::Trait(TraitId(up.0)),
            b'i' => Container::Impl(w.number_impl(up)),
            _ => Container::None,
        };
        let g = generics(&words[9], &words[10], words[7].parse().unwrap_or(0));
        if let Some(f) = func(&w, FnId(d.0), symbols.intern(&words[2]), container, words[4] == "1", words[6] == "1", g)
        {
            fns.insert(FnId(d.0), f);
        }
    }
    for (id, (adt, variant)) in &constructors {
        let item = &adts[adt];
        let g = Generics { kinds: item.generics.kinds.clone(), ..Generics::default() };
        if let Some(f) =
            func(&w, *id, item.variants[*variant as usize].name, Container::Constructor(*adt, *variant), false, true, g)
        {
            fns.insert(*id, f);
        }
    }

    let mut traits = FxHashMap::<TraitId, Trait>::default();
    let mut consts = FxHashMap::<ConstId, Const>::default();
    for (d, words, ds) in raw.traits {
        let g: Vec<&str> = words[3].split(',').collect();
        let mut item = Trait {
            name: symbols.intern(&words[2]),
            generics: Generics {
                consts: w
                    .trait_(TraitId(d.0))
                    .map_or(Box::default(), |t| const_params(w.terms(), &t.clauses)),
                ..generics(g[0], g[1], 0)
            },
            fns: Vec::new(),
            consts: Vec::new(),
            assocs: Vec::new(),
            supers: Vec::new(),
            supers_for: Vec::new(),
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
                if *k == ParamKind::Lifetime {
                    erased
                } else {
                    w.terms().make(TermKind::Param(n as u32), &[])
                }
            })
            .collect();
        let own = w.terms().make(TermKind::Trait(TraitId(d.0)), &params);
        let mut asker = Asker::new(&w, Rules::Old, Mode::Check);
        for goal in asker.supertraits(own) {
            let count = match w.terms().kind(goal) {
                TermKind::ForAll(n) => n,
                _ => 0,
            };
            let inner = asker.terms.inside_for(goal);
            let inner = asker.terms.open(inner, &vec![erased; count as usize]);
            if let TermKind::Trait(of) = w.terms().kind(inner) {
                item.supers.push((of, inner))
            }
        }
        traits.insert(TraitId(d.0), item);
    }
    for (d, kind, ty, up, generics) in raw.consts {
        let container = if up == ItemNumber(0) {
            Container::None
        } else if traits.contains_key(&TraitId(up.0)) {
            Container::Trait(TraitId(up.0))
        } else {
            Container::Impl(w.number_impl(up))
        };
        consts.insert(
            ConstId(d.0),
            Const {
                ty: scheme(&w, ty),
                generics,
                is_static: kind != 'c', // The data don't say which are `mut`.
                is_mut: kind != 'c',
                is_unsafe: false,
                container,
                within: None,
                unstable: None,
            },
        );
    }
    let mut aliases = FxHashMap::<AliasId, Alias>::default();
    for (d, ty, mut generics) in raw.aliases {
        let own = raw.alias_consts.iter().filter(|(alias, ..)| *alias == d);
        generics.consts = own.map(|(_, param)| *param).collect();
        aliases.insert(AliasId(d.0), Alias { ty: scheme(&w, ty), generics });
    }

    let defaults = raw
        .defaults
        .iter()
        .map(|((d, param), ty)| ((*d, *param), scheme(&w, *ty)))
        .collect();
    let mut inherents = FxHashMap::<ImplId, Inherent>::default();
    let mut inherent: FxHashMap<(Head, Symbol), Vec<Member>> = FxHashMap::default();
    for (d, words, ty, clauses, items) in raw.inherents {
        let ty = scheme(&w, ty);
        let Some(of) = Head::of(&Terms::new(w.terms()), ty.erased) else {
            continue;
        };
        let krate = w.krate_of(d);
        if !seen.contains(krate) {
            continue;
        }
        let clauses: Vec<Scheme> = clauses
            .into_iter()
            .map(|c| Scheme { erased: erase(&w, c), written: c })
            .collect();
        inherents.insert(
            w.number_impl(d),
            Inherent {
                generics: Generics { consts: const_params(w.terms(), &clauses), ..generics("0", &words[2], 0) },
                self_ty: ty,
                needs: needs(&w, &clauses).0,
                outlives: clauses
                    .iter()
                    .copied()
                    .filter(|clause| is_about_lifetimes(&w, *clause))
                    .collect(),
                krate,
            },
        );
        for (name, kind, of_item, public) in items {
            // What is private in another crate does not exist here.
            if !public && krate != own_crate {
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
                .map(|f| (f.1, of.supers.first().map(|own| w.terms().children(own.1)[0])))
        })
        .chain(inherent.values().flatten().filter_map(|member| {
            if let Member::Fn(id) = member {
                Some((*id, None))
            } else {
                None
            }
        }));
    for (id, own) in methods {
        let Some(func) = fns.get_mut(&id) else { continue };
        let own = own.or_else(|| {
            if let Container::Impl(of) = func.container {
                inherents.get(&of).map(|i| i.self_ty.erased)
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
        func.receiver = match w.terms().kind(param) {
            _ if param == own => Receiver::Value,
            TermKind::Ref(mutability) if w.terms().children(param)[1] == own => {
                Receiver::Ref { mutable: mutability == Mutability::Mut }
            }
            _ => Receiver::Other,
        };
        if func.receiver == Receiver::Other {
            odd_methods.insert(func.name);
        }
    }

    // Names.
    let def = |w: &derust_traits_world::World, kind: &str, ds: &[ItemNumber], ty: Option<Ty>| -> Option<Def> {
        let n = |i: usize| ds.get(i).copied();
        Some(match kind.split_once(' ') {
            Some(("p", name)) => {
                let ty = w.terms().primitive(Primitive::ALL.into_iter().find(|p| p.name() == name)?);
                Def::Type(Scheme { erased: ty, written: ty })
            }
            Some(("P", n)) => Def::Param(n.parse().ok()?),
            Some(("N", n)) => Def::ConstParam(n.parse().ok()?),
            _ => match kind {
                "z" => Def::Type(scheme(w, ty?)),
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
    let mut scope_of: FxHashMap<ItemNumber, ScopeId> = FxHashMap::default();
    let mut toks = Vec::new();
    let mut bodies = Vec::new();
    let mut items_of_bodies = Vec::new();
    let mut lifetimes_in: Vec<(ScopeId, String, Ty)> = Vec::new();
    let mut said = Vec::new();
    for body in raw.bodies {
        let outer = *scope_of.entry(body.module).or_insert_with(|| {
            scopes.push(Scope::default());
            ScopeId::new(scopes.len() - 1)
        });
        let mut own = Scope { parent: Some(outer), ..Scope::default() };
        let mut unknown = false;
        // A name that means two things in one body, each in a block of its own: a scope here has no blocks. So the name
        // of a variable behind the block of an item would be that item.
        let (mut meant, mut twice) = (FxHashMap::default(), false);
        for (space, name, kind, ds, ty) in &body.used {
            let Some(is) = def(&w, kind, ds, *ty) else {
                unknown = true;
                continue;
            };
            let key = (*space, symbols.intern(name));
            if let (Def::Fn(_) | Def::Const(_), Some(before)) = (is, meant.insert(key, is)) {
                twice |= before != is
            }
        }
        for (lo, hi, _) in &body.said.binds {
            let item = match symbols
                .find(&text[*lo as usize..*hi as usize])
                .map(|name| meant.get(&(Space::Values, name)))
            {
                Some(Some(Def::Fn(id))) => ItemNumber(id.0),
                Some(Some(Def::Const(id))) => ItemNumber(id.0),
                _ => continue,
            };
            let within = w.path(item).strip_prefix(w.path(body.d));
            let is_own = within.is_some_and(|rest| rest.starts_with("::"));
            let declared = |word| {
                text[body.lo as usize..*lo as usize].contains(&format!("{word} {}", &text[*lo as usize..*hi as usize]))
            };
            twice |= is_own && ["fn", "const", "static"].into_iter().any(declared)
        }
        for (space, name, kind, ds, ty) in &body.used {
            let Some(is) = def(&w, kind, ds, *ty) else { continue };
            let key = (*space, symbols.intern(name));
            if matches!(is, Def::Param(_) | Def::ConstParam(_) | Def::SelfCtor(_)) || &**name == "Self" {
                own.names.insert(key, is);
                continue;
            }
            let known = scopes[outer.index()].names.entry(key).or_insert(is);
            // A plain type and the module of its name: the reader knows the type without being told.
            if let (Def::Type(_), Def::Module(_)) = (*known, is) {
                *known = is
            }
            if let (Def::Module(_), Def::Type(_)) = (*known, is) {
                continue;
            }
            let there = *known;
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
                .or_insert(Def::Type(scheme(&w, this)));
        }
        scopes.push(own);
        let scope = ScopeId::new(scopes.len() - 1);
        lifetimes_in.extend(lifetimes(&w, &body).into_iter().map(|(name, is)| (scope, name, is)));
        let mut take = |lo: u32, hi: u32| {
            let from = toks.len() as u32;
            let ok = lex(&text[lo as usize..hi as usize], lo, &mut symbols, &mut toks);
            without_attributes(&mut toks, from as usize);
            (from..toks.len() as u32, ok)
        };
        let mut params = Vec::new();
        for (lo, hi, ty) in &body.params {
            params.push(Param { pattern: take(*lo, *hi).0, ty: Scheme { erased: open(&w, ty.erased), ..*ty } })
        }
        let (range, ok) = take(body.lo, body.hi);
        let mut told = body.said;
        told.at = (body.lo, body.hi);
        if let Err((_, why)) = ok {
            told.odd.push(why.into())
        }
        // rustc calls the whole declaration the body of an intrinsic that has none.
        let first = toks.get(range.start as usize).map(|tok: &Tok| tok.kind);
        if body.kind == b'f' && first != Some(Kind::OpenBrace) {
            told.odd.push("intrinsic".into())
        }
        if unknown {
            told.odd.push("name".into())
        }
        if twice {
            told.odd.push("a name with two meanings".into())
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
        let env = w.env_of(body.d);
        let own_trait = w.impl_id(body.up).and_then(|id| {
            let goal = w.impl_(id).head.erased;
            match w.terms().kind(goal) {
                TermKind::Trait(of) => Some((of, goal)),
                _ => None,
            }
        });
        let own = body.own.iter().map(|item| match w.opaque(OpaqueId(item.0)) {
            Some(_) => Own::Opaque(OpaqueId(item.0)),
            None => Own::Coroutine(CoroutineId(item.0)),
        });
        let ret = body.ret.ok_or("a body without a result")?;
        bodies.push(Body {
            is_unsafe: true,
            owner: if body.kind == b'f' { Owner::Fn } else { Owner::Const },
            scope,
            toks: range,
            params,
            ret: Scheme { erased: open(&w, ret.erased), ..ret },
            coroutine: None,
            env,
            outlives: w.outlives_of(body.d).to_vec(),
            generics: Generics {
                consts: body
                    .const_params
                    .iter()
                    .map(|c| ConstParam { ty: erase(&w, c.ty), ..*c })
                    .collect(),
                ..body.generics
            },
            own_trait,
            own: own.collect(),
            aliases: Default::default(),
            closures,
        });
        items_of_bodies.push(body.d);
        said.push(told);
        let _ = body.names;
    }
    // Behind all others, so that the numbers of symbols, which stand in instructions, are those of the text.
    for (scope, name, lifetime) in lifetimes_in {
        scopes[scope.index()]
            .names
            .insert((Space::Lifetimes, symbols.intern(&name)), Def::Lifetime(lifetime));
    }
    for (item, feature) in raw.unstable {
        let feature = Some(symbols.intern(&feature));
        if let Some(func) = fns.get_mut(&FnId(item.0)) {
            func.unstable = feature
        } else if let Some(constant) = consts.get_mut(&ConstId(item.0)) {
            constant.unstable = feature
        }
    }
    let features = raw.features.iter().map(|name| symbols.intern(name)).collect();
    Ok((
        World {
            coroutines: Default::default(),
            w,
            text,
            symbols,
            lang,
            krate: own_crate,
            sees: seen,
            toks,
            scopes,
            modules,
            bodies,
            items_of_bodies,
            fns,
            adts,
            traits,
            inherents,
            consts,
            qualities: raw.qualities.into_iter().map(|(item, has)| (ConstId(item.0), has)).collect(),
            aliases,
            inherent,
            odd_methods,
            defaults,
            edition: raw.edition,
            features,
        },
        said,
    ))
}

/// Finds the types of which there is a value for sure: some variant has only fields that are. In rounds, as they name
/// each other.
fn inhabit(w: &derust_traits_world::World, adts: &mut FxHashMap<AdtId, Adt>) {
    fn sure(w: &derust_traits_world::World, adts: &FxHashMap<AdtId, Adt>, ty: Ty) -> bool {
        let children = w.terms().children(ty);
        match w.terms().kind(ty) {
            TermKind::Primitive(p) => p != Primitive::Never,
            TermKind::Ref(_) | TermKind::Pointer(_) | TermKind::Slice | TermKind::Dyn => true,
            TermKind::FnPointer(..) | TermKind::Function(_) => true,
            TermKind::Tuple => children.iter().all(|ty| sure(w, adts, *ty)),
            TermKind::Array => sure(w, adts, children[0]),
            TermKind::Adt(id) => adts.get(&id).is_some_and(|adt| adt.inhabited),
            _ => false,
        }
    }
    let mut open: Vec<AdtId> = adts.keys().copied().collect();
    loop {
        let found: Vec<AdtId> = open
            .iter()
            .copied()
            .filter(|d| {
                adts[d]
                    .variants
                    .iter()
                    .any(|v| v.fields.iter().all(|f| sure(w, adts, f.ty.erased)))
            })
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
