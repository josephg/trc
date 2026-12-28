//! What a name that is not found could be if it were imported: `help: consider importing this struct`. Which paths are
//! shown, in which order, and the words are those of `lookup_import_candidates` and `show_candidates` of rustc (MIT or
//! Apache-2.0). Only for errors.
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::typenames::Kind;
use crate::{attr, stability, wording};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// A module or an enum that can be named from outside, with its path.
pub struct Place {
    def: Def,
    path: String,
    /// The modules in which the names of the path are visible.
    seen_in: Vec<ModId>,
    is_hidden: bool,
    is_stable: bool,
}
impl Place {
    /// If it is no enum.
    fn module(&self) -> Option<ModId> {
        (dk(self.def) == d::MOD).then(|| ModId::of(self.def))
    }
}

/// Where a `Place` is in `all_places`: of which root, and which one of these.
#[derive(Clone, Copy)]
struct Spot {
    root: usize,
    index: usize,
}

/// Which modules of other crates may show a name. An error may ask for the paths of all types that implement a trait,
/// and there are many modules in a large project.
pub struct Showing {
    /// Those that have an entry for the name.
    by_name: HashMap<u32, Vec<Spot>>,
    /// Those that show what they import with a `*`, too.
    with_globs: Vec<Spot>,
    /// What `visible_path` has found.
    known: Mutex<HashMap<Def, Option<String>>>,
}

impl Showing {
    fn of(g: &G) -> &Showing {
        g.lenient.showing.get_or_init(|| {
            let (mut spots, mut with_globs) = (HashMap::new(), vec![]);
            let of_root = |(root, places): (usize, &'_ Vec<Place>)| {
                (0..places.len()).map(move |index| Spot { root, index }).collect::<Vec<_>>()
            };
            for spot in all_places(g).iter().enumerate().flat_map(of_root) {
                let place = &all_places(g)[spot.root][spot.index];
                // What this crate imports is no other name for it.
                let module = place.module().filter(|m| *m < g.root.peek());
                let Some(module) = module else { continue };
                spots.entry(module).or_insert_with(Vec::new).push(spot);
                if g.modules[module].globs != 0 {
                    with_globs.push(spot);
                }
            }
            let mut by_name: HashMap<u32, Vec<Spot>> = HashMap::new();
            g.names.each(|e| {
                let name = e.sym();
                // One with a `*` is there already.
                let owner = e.owner().as_module().filter(|m| spots.contains_key(m));
                if let Some(owner) = owner.filter(|m| g.modules[*m].globs == 0) {
                    let spots = &spots[&owner];
                    by_name.entry(name).or_default().extend(spots);
                }
            });
            Showing { by_name, with_globs, known: Mutex::default() }
        })
    }
    /// The modules in which it is worth to look for `name`.
    fn places<'a>(&'a self, g: &'a G, name: u32) -> impl Iterator<Item = &'a Place> {
        let direct = self.by_name.get(&name).into_iter().flatten();
        direct.chain(&self.with_globs).map(|spot| &all_places(g)[spot.root][spot.index])
    }
}

struct Candidate {
    def: Def,
    path: String,
    is_accessible: bool,
    is_hidden: bool,
    is_stable: bool,
    is_reexport: bool,
}

/// The proposals for the name at `tok`, of which the first line says that there is no such thing.
#[cold]
pub fn proposals(g: &G, msg: &str, tok: u32) -> Vec<Remark> {
    let Some(what) = msg.strip_prefix("cannot find ").and_then(|rest| rest.split(" `").next()) else {
        return vec![];
    };
    // The token itself may be gone: a type that is not known is replaced once that is told.
    let name = msg.split('`').nth(1).and_then(|name| g.syms.find(name));
    let Some(name) = name.filter(|_| tok < crate::X0) else {
        return vec![];
    };
    let module = module_around(g, tok, false);
    let ns = !matches!(what, "type" | "trait" | "struct, variant or union type") as usize;
    let found = candidates(g, name, ns, module, tok, |def| fits(g, what, def));
    let paths = sorted(&found, true);
    if paths.is_empty() {
        return inaccessible(g, &found);
    }
    let only = (paths.len() == 1).then(|| found.iter().find(|x| x.path == paths[0]).unwrap());
    let mut kinds: Vec<&str> = found
        .iter()
        .filter(|x| paths.contains(&x.path))
        .map(|x| kind(g, x.def))
        .collect();
    kinds.dedup();
    let kind = if kinds.len() == 1 { kinds[0] } else { "item" };
    let text = match only {
        Some(only) if only.is_reexport => format!("consider importing this {kind} through its public re-export"),
        Some(_) => format!("consider importing this {kind}"),
        None => format!("consider importing one of these {kind}{}", if kind.ends_with('s') { "es" } else { "s" }),
    };
    let place = place_of_use(g, module, tok);
    let space = if g.tok(keyword(g, place)) == kw(s::USE) {
        ""
    } else {
        "\n"
    };
    let ways = paths
        .iter()
        .map(|path| vec![Edit::before(place, format!("use {path};\n{space}"))])
        .collect();
    let mut helps = vec![Remark {
        level: "help",
        text,
        ways,
        applicability: Applicability::MaybeIncorrect,
        ..Remark::default()
    }];
    let mut start = tok;
    while g.tok(start - 1) == k::PATH && matches!(g.tok(start - 2).kind(), k::IDENT | k::KW) {
        start -= 2;
    }
    if start != tok {
        let text = format!("if you import `{}`, refer to it directly", g.name(name));
        let edit = Edit { from: start, to: tok, is_behind: false, with: String::new() };
        helps.push(Remark { level: "help", text, ways: vec![vec![edit]], ..Remark::default() });
    }
    helps
}

/// Could `def` be what is needed, a `what`?
pub fn fits(g: &G, what: &str, def: Def) -> bool {
    let has_list = |def: Def| match dk(def) {
        d::VARIANT => g.variants[VariantId::of(def)].kind == Form::Tuple,
        d::CTOR => g.adts[AdtId::of(def)].kind == Form::Tuple,
        _ => false,
    };
    match what {
        "trait" => dk(def) == d::TRAIT,
        "type" => matches!(dk(def), d::TYPE | d::ALIAS | d::TRAIT),
        "struct, variant or union type" => match dk(def) {
            d::TYPE => g.adt(def.ty()).is_some_and(|adt| !adt.is_enum()),
            other => matches!(other, d::VARIANT | d::ALIAS),
        },
        "function, tuple struct or tuple variant" => dk(def) == d::FN || has_list(def),
        "tuple struct or tuple variant" => has_list(def),
        "unit struct, unit variant or constant" => {
            dk(def) == d::CONST || matches!(dk(def), d::VARIANT | d::CTOR) && !has_list(def)
        }
        "value" | "function" => match dk(def) {
            d::VARIANT => g.variants[VariantId::of(def)].kind != Form::Named,
            other => matches!(other, d::FN | d::CONST | d::CTOR),
        },
        _ => false,
    }
}

pub fn kind(g: &G, def: Def) -> &'static str {
    match wording::kind_of_def(g, def) {
        "tuple struct constructor" => "tuple struct",
        kind => kind,
    }
}

/// The module that `tok` is in. `block`: or a block with items of its own.
pub fn module_around(g: &G, tok: u32, block: bool) -> ModId {
    let mut open = crate::around::opener(g, tok);
    let mut found = None;
    while found.is_none() && !matches!(g.tok(open).kind(), k::EOF) {
        if block && g.tok(open).kind() == k::LC {
            let is_it = |m: &ModId| g.modules[*m].block && g.modules[*m].tok == open;
            found = g.own_modules().find(is_it);
        }
        if found.is_none() && g.tok(open).kind() == k::LC && g.tok(open - 2) == kw(s::MOD) {
            found = g.all(&g.modules).find(|m| g.modules[*m].tok == open - 1);
        }
        open = crate::around::opener(g, open);
    }
    let of_file = || {
        let named = g.cut(tok)?.file.at;
        let is_it = |m: &ModId| named != 0 && !g.modules[*m].block && g.modules[*m].tok == named;
        g.own_modules().find(is_it)
    };
    found.or_else(of_file).unwrap_or(g.root.peek())
}

/// May `tr` be named in `module`?
pub fn is_accessible(g: &G, tr: TraitId, module: ModId) -> bool {
    let of = &g.traits[tr];
    let (_, seen_in) = g.lookup_vis(of.module, of.name, 0, of.module);
    // A crate with `#![no_std]` may not see all of the library.
    let (unseen, home) = (*g.unseen, g.crate_of(of.module));
    let is_loaded = |root: Option<ModId>, by: &AtomicBool| root != Some(home) || by.load(Relaxed);
    let is_there = !unseen.name || is_loaded(unseen.std, &g.std) && is_loaded(unseen.alloc, &g.allocs);
    let has_path = || g.own(of.tok) || visible_path(g, mkdef(d::TRAIT, tr.bits()), of.name).is_some();
    is_there && g.is_visible(seen_in, module) && has_path()
}

/// The first token of the module around `tok` behind its inner attributes.
fn first_item(g: &G, module: ModId, tok: u32) -> u32 {
    let mut open = crate::around::opener(g, tok);
    while !matches!(g.tok(open).kind(), k::EOF) {
        if g.tok(open).kind() == k::LC && g.tok(open - 2) == kw(s::MOD) && g.modules[module].tok == open - 1 {
            break;
        }
        open = crate::around::opener(g, open);
    }
    let mut first = open + 1;
    while g.tok(first) == k::HASH && g.tok(first + 1) == k::BANG {
        first = g.behind_tree(first + 2);
    }
    first
}

/// Before which token a `use` is written: the first one that is there, or the first item.
fn place_of_use(g: &G, module: ModId, tok: u32) -> u32 {
    let first = first_item(g, module, tok);
    let mut item = first;
    while !matches!(g.tok(item).kind(), k::EOF | k::RC) {
        if g.tok(keyword(g, item)) == kw(s::USE) {
            return item;
        }
        item = unless_wrong(|| g.skip_item(item)).unwrap_or(item).max(item + 1);
    }
    first
}

/// The first token of the item at `item` behind its attributes and its `pub`.
fn keyword(g: &G, item: u32) -> u32 {
    let mut head = item;
    while g.tok(head) == k::HASH {
        head = g.behind_tree(head + 1);
    }
    match g.tok(head) == kw(s::PUB) {
        true if g.tok(head + 1).kind() == k::LP => g.behind_tree(head + 1),
        true => head + 1,
        false => head,
    }
}

/// Where `def` is defined. None if its text is not known.
pub fn place_of(g: &G, def: Def, label: String) -> Option<Labelled> {
    let def = if dk(def) == d::CTOR {
        g.adts[AdtId::of(def)].ty.def()
    } else {
        def
    };
    let tok = stability::def_at(g, def).filter(|tok| g.old_spot(*tok).is_none())?;
    if dk(def) == d::VARIANT {
        return Some(Labelled { tok, extent: Extent::Token, label });
    }
    let head = attr::head_of(g, tok);
    // As `guess_head_span` of rustc does: up to a `{`, or all.
    let end = unless_wrong(|| g.skip_item(head))?;
    let ends_head = |q: &u32| matches!(g.tok(*q).kind(), k::LC | k::SEMI);
    let body = (tok..end).find(ends_head).filter(|q| g.tok(*q).kind() == k::LC);
    let extent = if let (d::FN, Some(body)) = (dk(def), body) {
        // With its `where`.
        Extent::UpTo(body)
    } else if g.tok(end - 1) == k::SEMI {
        Extent::Item
    } else {
        Extent::Head
    };
    Some(Labelled { tok: head, extent, label })
}

/// How `traits`, which have a method `name` that is called at `tok`, get into scope there.
pub fn to_import(g: &G, traits: &[TraitId], name: &str, tok: u32) -> Vec<Remark> {
    let module = module_around(g, tok, false);
    let (mut open, mut closed) = (vec![], vec![]);
    for tr in traits {
        let of = &g.traits[*tr];
        let def = mkdef(d::TRAIT, tr.bits());
        if !g.own(of.tok) {
            // Until 2018 a crate that `extern crate` names is in this one.
            let is_old = g.edition_of(attr_token(g)) < "2018";
            let is_library = |path: &str| ["std::", "core::", "alloc::"].iter().any(|start| path.starts_with(start));
            let path = visible_path(g, def, of.name).map(|path| {
                if is_old && !is_library(&path) {
                    format!("crate::{path}")
                } else {
                    path
                }
            });
            open.extend(path.map(|path| (g.name(of.name), path)));
            continue;
        }
        let mut path = g.name(of.name).to_string();
        let mut around = of.module;
        let mut is_named = true;
        while around != g.root.peek() && around != ModId::TOP {
            let within = &g.modules[around];
            is_named &= !within.block;
            path = format!("{}::{path}", g.name(within.name));
            around = within.parent;
        }
        let (_, seen_in) = g.lookup_vis(of.module, of.name, 0, of.module);
        let is_open = is_named && g.is_visible(seen_in, module);
        let paths = if is_open { &mut open } else { &mut closed };
        paths.push((g.name(of.name), format!("crate::{path}")));
    }
    let mut remarks = vec![];
    if !closed.is_empty() {
        closed.sort();
        let mut text = if let [only] = &closed[..] {
            format!("trait `{}` which provides `{name}` is implemented but not reachable", only.1)
        } else {
            format!("the following traits which provide `{name}` are implemented but not reachable:")
        };
        for (_, path) in closed.iter().filter(|_| closed.len() > 1) {
            text += &format!("\n{path}");
        }
        remarks.push(Remark { level: "help", text, ..Remark::default() });
    }
    if open.is_empty() || tok >= crate::X0 {
        return remarks;
    }
    let text = if let [only] = &open[..] {
        let of = only.0;
        format!("trait `{of}` which provides `{name}` is implemented but not in scope; perhaps you want to import it")
    } else {
        format!(
            "the following traits which provide `{name}` are implemented but not in scope; perhaps you want to import \
             one of them"
        )
    };
    let place = first_item(g, module, tok);
    let has_late = open.iter().find(|x| x.0 == "TryInto").map(|x| x.1.clone());
    let mut uses: Vec<String> = open.into_iter().map(|x| format!("use {};\n", x.1)).collect();
    uses.sort();
    remarks.push(Remark {
        level: "help",
        text,
        ways: uses.into_iter().map(|with| vec![Edit::before(place, with)]).collect(),
        applicability: Applicability::MaybeIncorrect,
        ..Remark::default()
    });
    if let Some(path) = has_late {
        let text = format!("'{path}' is included in the prelude starting in Edition 2021");
        remarks.push(Remark { level: "note", text, ..Remark::default() });
    }
    remarks
}

/// The same, but of a constant without its value.
pub fn place_without_value(g: &G, def: Def) -> Option<Labelled> {
    let place = place_of(g, def, String::new())?;
    let extent = if dk(def) == d::CONST {
        Extent::Definition
    } else {
        place.extent
    };
    Some(Labelled { extent, ..place })
}

/// Notes about what there is but cannot be used.
fn inaccessible(g: &G, found: &[Candidate]) -> Vec<Remark> {
    let place = |x: &Candidate, label: String| place_of(g, x.def, label);
    let paths = sorted(found, false);
    let of_path = |path: &String| found.iter().find(|x| x.path == *path).unwrap();
    let (text, places): (String, Vec<_>) = if let [path] = &paths[..] {
        let only = of_path(path);
        let text = format!("{} `{path}` exists but is inaccessible", kind(g, only.def));
        (text, place(only, "not accessible".into()).into_iter().collect())
    } else if !paths.is_empty() {
        let first = kind(g, of_path(&paths[0]).def);
        let is_same = paths.iter().all(|path| kind(g, of_path(path).def) == first);
        let kind = if is_same { first } else { "item" };
        let text = format!("these {kind}{} exist but are inaccessible", if kind.ends_with('s') { "es" } else { "s" });
        let labelled = |path: &String| place(of_path(path), format!("`{path}`: not accessible"));
        (text, paths.iter().filter_map(labelled).collect())
    } else {
        return vec![];
    };
    vec![Remark { level: "note", text, places, all_primary: true, ..Remark::default() }]
}

/// The paths in the order in which they are shown.
fn sorted(found: &[Candidate], accessible: bool) -> Vec<String> {
    let mut paths: Vec<String> = found
        .iter()
        .filter(|x| x.is_accessible == accessible && !(accessible && x.is_hidden))
        .map(|x| x.path.clone())
        .collect();
    paths.sort();
    paths.dedup();
    let of = |start: &str| -> Vec<String> { paths.iter().filter(|path| path.starts_with(start)).cloned().collect() };
    let (own, std, core) = (of("crate::"), of("std::"), of("core::"));
    let is_other = |path: &&String| !["crate::", "std::", "core::"].iter().any(|start| path.starts_with(start));
    let others: Vec<String> = paths.iter().filter(is_other).cloned().collect();
    // Those of `core` are the same if there are as many.
    let core = if core.len() == std.len() { vec![] } else { core };
    [own, std, core, others].concat()
}

fn candidates(g: &G, name: u32, ns: usize, from: ModId, tok: u32, fits: impl Fn(Def) -> bool) -> Vec<Candidate> {
    let mut all = vec![];
    for places in all_places(g) {
        let mut found: Vec<Candidate> = vec![];
        for place in places {
            let is_reachable = place.seen_in.iter().all(|m| g.is_visible(*m, from));
            let module = place.module();
            let (def, seen_in) = match module {
                Some(m) if m == from => continue,
                Some(m) => g.lookup_vis(m, name, ns, from),
                None => (variant_of(g, place.def, name), from),
            };
            let is_accessible = is_reachable && g.is_visible(seen_in, from);
            if def.is_none()
                || dk(def) == d::IMPORT
                || !fits(def)
                || !is_accessible && di(place.def) < g.root.peek().row()
            {
                continue;
            }
            let is_own = of_module(g, def).is_none_or(|of| of >= g.root.peek());
            found.retain(|x: &Candidate| x.def != def || x.is_accessible || !is_accessible);
            let is_stable = is_own || place.is_stable && !stability::unstable_item(g, def, tok);
            if let Some(i) = found.iter().position(|x| x.def == def) {
                if !is_stable || found[i].is_stable {
                    continue;
                }
                found.remove(i);
            }
            found.push(Candidate {
                def,
                path: joined(&place.path, g.name(name)),
                is_accessible,
                is_hidden: place.is_hidden || !is_own && is_hidden(g, def),
                is_stable,
                is_reexport: module.is_some_and(|m| m >= g.root.peek() && of_module(g, def).is_some_and(|of| of != m)),
            });
        }
        // The tests of rustc run as with a nightly one, which has all features.
        let has_all = crate::UNSTABLE.load(std::sync::atomic::Ordering::Relaxed);
        all.extend(found.into_iter().filter(|x| x.is_stable || has_all));
    }
    all
}

fn joined(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.into()
    } else {
        format!("{path}::{name}")
    }
}

/// The variant `name` of an enum.
fn variant_of(g: &G, of: Def, name: u32) -> Def {
    let e = g.names.get(Owner::of_type(of.ty()), name);
    if dk(e.val) == d::VARIANT {
        e.val
    } else {
        Def::NONE
    }
}

/// The module that something is written in.
fn of_module(g: &G, def: Def) -> Option<ModId> {
    let i = di(def);
    Some(match dk(def) {
        d::MOD => g.modules[ModId::of(def)].parent,
        d::TYPE => g.adt(def.ty())?.module,
        d::CTOR => g.adts[AdtId::of(def)].module,
        d::ALIAS => g.aliases[AliasId::of(def)].module,
        d::TRAIT => g.traits[TraitId::new(i)].module,
        d::FN => g.fns[FnId::new(i)].module,
        d::CONST => g.consts[ConstId::new(i)].module,
        d::VARIANT => g.adts[g.variants[VariantId::of(def)].adt].module,
        _ => return None,
    })
}

fn is_hidden(g: &G, def: Def) -> bool {
    let has =
        |at: (u32, u32)| (at.0..at.1).any(|q| g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == "hidden");
    let Some(q) = stability::def_at(g, def) else {
        return false;
    };
    let of_file = || stability::inner_attr(g, stability::file_begin(g, q)?, "doc");
    stability::item_attr(g, q, "doc").or_else(of_file).is_some_and(has)
}

/// Of this crate and of each that it knows by name all modules and enums that can be reached. They are
/// found once for all errors.
fn all_places(g: &G) -> &[Vec<Place>] {
    g.lenient.importable.get_or_init(|| {
        let children = children(g);
        // Until 2018 paths begin there by themselves.
        let has_crate = g.edition_of(attr_token(g)) >= "2018";
        let named = |name: &str| {
            let root = g.syms.find(name).map_or(Def::NONE, |name| g.names.get(ModId::TOP, name).ty);
            (dk(root) == d::MOD).then(|| (ModId::of(root), name.to_string()))
        };
        if !has_crate {
            // The `extern crate std` that is in each crate then, and what comes from there by a shorter way.
            return vec![places(
                g,
                &children,
                vec![(g.root.peek(), String::new())],
                named("std").into_iter().collect(),
            )];
        }
        let mut roots = vec![(g.root.peek(), "crate".to_string())];
        let user = g.crates.last();
        for (name, id) in user.iter().flat_map(|user| &user.externs) {
            if let Some(of) = g.crates.iter().find(|of| of.id == *id) {
                roots.push((of.root, name.to_string()));
            }
        }
        roots.extend(["std", "core"].into_iter().filter_map(named));
        roots.into_iter().map(|root| places(g, &children, vec![root], vec![])).collect()
    })
}

/// A name in a module that stands for a module or an enum: what it is, the name, and where it is visible.
type Child = (Def, u32, ModId);

fn children(g: &G) -> HashMap<ModId, Vec<Child>> {
    let mut all: HashMap<ModId, Vec<Child>> = HashMap::new();
    g.names.each(|e| {
        let (Some(owner), name) = (e.owner().as_module(), e.sym()) else {
            return;
        };
        let is_enum = || dk(e.ty) == d::TYPE && g.adt(e.ty.ty()).is_some_and(|adt| adt.is_enum());
        // Those for a crate itself are written otherwise.
        if owner != ModId::TOP && name < SCOPE && e.ty.is_some() && (dk(e.ty) == d::MOD || is_enum()) {
            all.entry(owner).or_default().push((e.ty, name, e.tvis));
        }
    });
    for (owner, of) in &mut all {
        // First what is written there, then what is imported.
        of.sort_by_key(|child| (of_module(g, child.0) != Some(*owner), dk(child.0) != d::MOD, di(child.0)));
    }
    all
}

/// The module of a crate that all others are in, and the path to it.
type Root = (ModId, String);

/// What can be reached from `roots`, and last from `imported`, in the order in which rustc comes by.
fn places(g: &G, children: &HashMap<ModId, Vec<Child>>, roots: Vec<Root>, imported: Vec<Root>) -> Vec<Place> {
    let mut seen: HashSet<Def> = roots.iter().chain(&imported).map(|root| root.0.def()).collect();
    let place =
        |(root, path): Root| Place { def: root.def(), path, seen_in: vec![], is_hidden: false, is_stable: true };
    let mut open: Vec<Place> = roots.into_iter().map(place).collect();
    let mut imported: Vec<Place> = imported.into_iter().map(place).collect();
    let mut done = vec![];
    while let Some(place) = open.pop().or_else(|| imported.pop()) {
        let of = di(place.def);
        // Its `use` may have led to another crate.
        let is_own = of >= g.root.peek().row();
        let none = vec![];
        let within = if let Some(module) = place.module() {
            children.get(&module).unwrap_or(&none)
        } else {
            &none
        };
        for &(def, name, visible) in within {
            // Since 2018 each is a root of its own.
            let is_crate = dk(def) == d::MOD
                && g.crates.iter().any(|x| x.root == ModId::of(def))
                && !(is_own && g.edition_of(attr_token(g)) < "2018");
            if !is_own && !g.is_visible(visible, g.root.peek()) || is_crate || !seen.insert(def) {
                continue;
            }
            let is_import = of_module(g, def).map(ModId::row) != Some(of);
            let mut seen_in = place.seen_in.clone();
            seen_in.extend(is_own.then_some(visible));
            let child = Place {
                def,
                path: joined(&place.path, g.name(name)),
                seen_in,
                is_hidden: place.is_hidden || !is_own && is_hidden(g, def),
                is_stable: is_own || place.is_stable && !stability::unstable_item(g, def, attr_token(g)),
            };
            // Of another crate it is not known here how a name got into a module.
            if is_own && is_import { &mut imported } else { &mut open }.push(child);
        }
        done.push(place);
    }
    done
}

/// A token of the crate that is compiled.
fn attr_token(g: &G) -> u32 {
    g.crates.last().map_or(0, |of| of.tok)
}

/// The path of `def`, a type or trait of another crate with this name, by which this crate can name it.
pub fn visible_path(g: &G, def: Def, name: u32) -> Option<String> {
    let known = &Showing::of(g).known;
    if let Some(path) = known.lock().unwrap().get(&def) {
        return path.clone();
    }
    let path = shortest_path(g, name, 0, |found| found == def);
    known.lock().unwrap().insert(def, path.clone());
    path
}

fn shortest_path(g: &G, name: u32, ns: usize, is_it: impl Fn(Def) -> bool) -> Option<String> {
    let mut paths: Vec<String> = vec![];
    for place in Showing::of(g).places(g, name) {
        let (found, seen_in) = g.lookup_vis(ModId::of(place.def), name, ns, g.root.peek());
        if is_it(found) && g.is_visible(seen_in, g.root.peek()) {
            paths.push(joined(&place.path, g.name(name)));
        }
    }
    // The nearest one, and of these the one that comes first.
    paths
        .into_iter()
        .min_by_key(|path| (path.starts_with("core::"), path.matches("::").count(), path.clone()))
}

/// Calls `add` with the name and the definition of each type, trait, module and fn that another crate shows, and of
/// what is in those traits and enums.
pub fn each_foreign_name(g: &G, add: &mut dyn FnMut(Kind, u32, Def)) {
    let direct: Vec<ModId> = all_places(g)
        .iter()
        .flatten()
        .filter(|place| dk(place.def) == d::MOD && ModId::of(place.def) < g.root.peek())
        // What only core shows does not count: that is a crate behind the library that is named.
        .filter(|place| place.path != "core" && !place.path.starts_with("core::"))
        .map(|place| ModId::of(place.def))
        .collect();
    let direct: HashSet<ModId> = direct.into_iter().collect();
    g.names.each(|e| {
        let name = e.sym();
        if !e.owner().as_module().is_some_and(|m| direct.contains(&m)) || name >= SCOPE {
            return;
        }
        if g.is_visible(e.tvis, g.root.peek()) && matches!(dk(e.ty), d::TYPE | d::TRAIT | d::MOD) {
            add(Kind::Type, name, e.ty);
            each_name_in(g, e.ty, add);
        }
        if g.is_visible(e.vvis, g.root.peek()) && matches!(dk(e.val), d::FN | d::CONST) {
            add(Kind::Value, name, e.val);
        }
    });
}

/// The same for what the trait or enum `of` holds.
fn each_name_in(g: &G, of: Def, add: &mut dyn FnMut(Kind, u32, Def)) {
    if dk(of) == d::TRAIT {
        let of = &g.traits[TraitId::at(di(of) as u32)];
        for i in of.f0.run(of.nf) {
            add(Kind::Value, g.fns[i].name, i.def());
        }
        for c in of.c0.run(of.nc) {
            add(Kind::Value, g.consts[c].name, c.def());
        }
        for i in of.t0.run(of.nt) {
            add(Kind::Type, g.atys[i].name, i.def());
        }
    } else if let Some(adt) = Some(of)
        .filter(|of| dk(*of) == d::TYPE)
        .and_then(|of| g.adt(of.ty()))
        .filter(|adt| adt.is_enum())
    {
        for i in adt.variants.run(adt.nvariants) {
            let name = g.variants[i].name;
            add(Kind::Type, name, i.def());
            add(Kind::Value, name, i.def());
        }
    }
}

/// The path by which this crate can name fn `f` of another one.
pub fn visible_fn(g: &G, f: &Func) -> Option<String> {
    let is_it = |def: Def| dk(def) == d::FN && std::ptr::eq(&g.fns[FnId::of(def)], f);
    shortest_path(g, f.name, 1, is_it)
}
