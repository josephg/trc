//! Writes down what a crate's bodies are checked against: its items, its bodies by their place in the text, and what rustc
//! says of each expression. The driver of `designs/joined-tuned/lab/dump`, without the phases that only the solver's lab needs.
//! It tells which bodies and expressions it left out, and why.
//! Runs as RUSTC_WRAPPER: compiles the crate as usual, then again for each phase, stopping before any output.
//!   world   traits, impls, types, names
//!   std     the same of all crates of the toolchain
//!   bodies  the crate once more from its expanded text, with its bodies
#![feature(rustc_private)]
#![allow(internal_features, rustc::all, unused_imports)]
#![forbid(unsafe_code)]
extern crate rustc_abi; extern crate rustc_attr_ir; extern crate rustc_data_structures; extern crate rustc_driver; extern crate rustc_driver_impl; extern crate rustc_hir; extern crate rustc_hir_analysis; extern crate rustc_hir_typeck;
extern crate rustc_infer; extern crate rustc_interface; extern crate rustc_metadata; extern crate rustc_middle; extern crate rustc_span; extern crate rustc_trait_selection; extern crate rustc_type_ir;
use rustc_middle::ty::util::IntTypeExt as _;
use rustc_driver::{Callbacks, Compilation};
use rustc_hir::{def::DefKind, def_id::DefId};
use rustc_middle::ty::{self, Ty, TyCtxt, TypeVisitableExt};
use rustc_type_ir::{CallerBoundsIterator as _, Interner as _};
use std::collections::{HashMap, HashSet};
mod terms; use terms::*; mod bodies;

fn list(v: &[u32]) -> String { let mut s = v.len().to_string(); for x in v { s.push_str(&format!(" {x}")) } s }
fn path(name: &str, kind: &str) -> String { format!("{}/{name}.{kind}", std::env::var("LAB_OUT").unwrap()) }

// ---- world

fn world<'tcx>(o: &mut Out<'tcx>, krates: &[rustc_hir::def_id::CrateNum]) {
    let tcx = o.tcx;
    for &k in krates {
        for &t in tcx.traits(k) { o.meet('t', t); }
        for &i in tcx.trait_impls_in_crate(k) { if matches!(tcx.def_kind(i), DefKind::Impl { of_trait: true }) { one_impl(o, i) } }
    }
    while let Some((k, d)) = o.met.pop() { describe(o, k, d) }
}
fn generics(tcx: TyCtxt<'_>, d: DefId) -> String {
    let g = tcx.generics_of(d); let mut s: String = (0..g.count()).map(|i| match g.param_at(i, tcx).kind { ty::GenericParamDefKind::Lifetime => 'r', ty::GenericParamDefKind::Type { .. } => 't', ty::GenericParamDefKind::Const { .. } => 'c' }).collect();
    s.push('.'); s
}
fn clauses<'tcx>(o: &mut Out<'tcx>, d: DefId) -> String { let v: Vec<u32> = o.tcx.clauses_of(d).instantiate_identity(o.tcx).into_iter().map(|(c, _)| o.pred(c.skip_norm_wip().as_predicate())).collect(); list(&v) }
fn one_impl<'tcx>(o: &mut Out<'tcx>, i: DefId) {
    let tcx = o.tcx; let h = tcx.impl_trait_header(i); let t = h.trait_ref.instantiate_identity().skip_norm_wip(); if t.references_error() { return }
    let head = o.trait_ref(t, tcx.impl_polarity(i) == ty::ImplPolarity::Negative); let n = o.def(i); let cl = clauses(o, i);
    let mut items = vec![];
    for a in tcx.associated_items(t.def_id).in_definition_order() {
        if a.is_type() || matches!(tcx.def_kind(a.def_id), DefKind::AssocConst { .. }) {
            let Some(leaf) = leaf(tcx, t.def_id, i, a.def_id) else { continue };
            let from = match leaf.defining_node { rustc_middle::traits::specialization_graph::Node::Impl(x) => x, rustc_middle::traits::specialization_graph::Node::Trait(_) => t.def_id };
            let v = if !leaf.item.defaultness(tcx).has_value() { 0 } else if a.is_type() { o.ty(tcx.type_of(leaf.item.def_id).instantiate_identity().skip_norm_wip()) } else { 0 };
            let (a, f) = (o.meet('p', a.def_id), o.def(from)); items.push(format!("{a} {v} {} {f}", leaf.is_final() as u8));
        }
    }
    // the wider impls that this one specialises
    let wider: Vec<u32> = tcx.trait_impls_in_crate(i.krate).iter().filter(|&&j| j != i && tcx.impl_trait_id(j) == t.def_id && ty::fast_reject::DeepRejectCtxt::relate_infer_infer(tcx).args_may_unify(t.args, tcx.impl_trait_ref(j).skip_binder().args) && tcx.specializes((i, j))).map(|&j| o.def(j)).collect(); let parent = list(&wider);
    let flags = tcx.impl_is_default(i) as u8 | (tcx.impl_self_is_guaranteed_unsized(i) as u8) << 1;
    let g = generics(tcx, i); o.line(format!("impl {n} {flags} {g} {head} {parent} {cl} {} {}", items.len(), items.join(" ")));
}
fn leaf<'tcx>(tcx: TyCtxt<'tcx>, t: DefId, i: DefId, a: DefId) -> Option<rustc_middle::traits::specialization_graph::LeafDef> { tcx.trait_def(t).ancestors(tcx, i).ok()?.leaf_def(tcx, a) }
fn bounds<'tcx>(o: &mut Out<'tcx>, b: ty::EarlyBinder<'tcx, ty::Clauses<'tcx>>) -> String { let v: Vec<u32> = b.instantiate_identity().skip_norm_wip().iter().map(|c| o.pred(c.as_predicate())).collect(); list(&v) }
fn describe<'tcx>(o: &mut Out<'tcx>, k: char, d: DefId) {
    let tcx = o.tcx; let n = o.def(d);
    match k {
        't' => {
            let td = tcx.trait_def(d); let mut f = String::new();
            for (c, b) in [('a', td.has_auto_impl), ('c', tcx.trait_is_coinductive(d)), ('u', td.safety.is_unsafe()), ('m', td.is_marker), ('f', td.is_fundamental), ('d', tcx.is_dyn_compatible(d)), ('i', tcx.is_implicit_trait(d, ty::IncludeSizedImplicitBounds::Yes)), ('l', tcx.is_trait_alias(d))] { if b { f.push(c) } }
            let lang = tcx.as_lang_item(d).map_or("-".into(), |l| format!("{l:?}"));
            let v: Vec<u32> = tcx.explicit_super_clauses_of(d).iter_identity_copied().map(|c| c.skip_norm_wip()).map(|(c, _)| o.pred(c.as_predicate())).collect(); let cl = clauses(o, d);
            let mut a = vec![]; let mut names = vec![]; for i in tcx.associated_items(d).in_definition_order() { if let Some(s) = i.opt_name() { names.push(s.to_string()) } if i.is_type() || matches!(tcx.def_kind(i.def_id), DefKind::AssocConst { .. }) { a.push(o.meet('p', i.def_id)) } }
            let g = generics(tcx, d); o.line(format!("trait {n} {f}. {lang} {g} {} {cl} {} {} {}", list(&v), list(&a), names.len(), names.join(" ")));
        }
        'p' => { if !matches!(tcx.def_kind(d), DefKind::AssocTy | DefKind::AssocConst { .. }) { return } let Some(t) = tcx.trait_of_assoc(d) else { return }; let t = o.meet('t', t); let ty = tcx.def_kind(d) == DefKind::AssocTy;
            let (a, b) = if ty { (bounds(o, tcx.item_self_bounds(d)), bounds(o, tcx.item_non_self_bounds(d))) } else { ("0".into(), "0".into()) };
            let own: Vec<u32> = tcx.clauses_of(d).instantiate_own(tcx, ty::GenericArgs::identity_for_item(tcx, d)).map(|(c, _)| o.pred(c.skip_norm_wip().as_predicate())).collect();
            let g = generics(tcx, d); let lang = tcx.as_lang_item(d).map_or("-".into(), |l| format!("{l:?}")); o.line(format!("assoc {n} {t} {} {lang} {g} {a} {b} {}", ty as u8, list(&own))) }
        'a' => {
            let a = tcx.adt_def(d); let f: Vec<u32> = a.all_fields().map(|f| { let t = tcx.type_of(f.did).instantiate_identity().skip_norm_wip(); o.ty(t) }).collect();
            let last: Vec<u32> = if a.is_struct() { a.non_enum_variant().tail_opt().map(|f| { let t = tcx.type_of(f.did).instantiate_identity().skip_norm_wip(); o.ty(t) }).into_iter().collect() } else { vec![] };
            let s = [ty::SizedTraitKind::Sized, ty::SizedTraitKind::MetaSized].map(|k| a.sizedness_constraint(tcx, k).map_or(0, |t| o.ty(t.instantiate_identity().skip_norm_wip())));
            let mut fl = String::new(); for (c, b) in [('p', a.is_phantom_data()), ('s', a.is_struct()), ('e', a.is_enum()), ('u', a.is_union()), ('f', a.is_fundamental()), ('m', a.is_manually_drop()), ('x', a.all_fields().any(|f| f.safety.is_unsafe()))] { if b { fl.push(c) } }
            let disc = if a.is_enum() { o.ty(a.repr().discr_type().to_ty(tcx)) } else { 0 };
            let g = generics(tcx, d); let cl = clauses(o, d); o.line(format!("adt {n} {fl}. {g} {} {} {} {disc} {} {cl}", s[0], s[1], list(&last), list(&f)));
        }
        'o' => { let (a, b) = (bounds(o, tcx.item_self_bounds(d)), bounds(o, tcx.item_non_self_bounds(d)));
            let h = if d.is_local() || !matches!(tcx.opaque_ty_origin(d), rustc_hir::OpaqueTyOrigin::FnReturn { in_trait_or_impl: Some(rustc_hir::RpitContext::Trait), .. }) { let t = tcx.type_of_opaque(d).instantiate_identity().skip_norm_wip(); o.ty(t) } else { 0 }; let g = generics(tcx, d); let cl = clauses(o, d); o.line(format!("opaque {n} {g} {h} {a} {b} {cl}")) }
        'f' => { let s = tcx.fn_sig(d).instantiate_identity().skip_norm_wip(); let ok = s.is_fn_trait_compatible() && (matches!(tcx.def_kind(d), DefKind::Ctor(..)) || tcx.codegen_fn_attrs(d).target_features.is_empty()); let s = o.sig(s); let cl = clauses(o, d); let g = generics(tcx, d); o.line(format!("fn {n} {} {g} {s} {cl}", ok as u8)) }
        'k' => { let c = tcx.coroutine_for_closure(d); let m = o.meet('g', c); o.line(format!("coc {n} {m}")) }
        'g' => {
            let kind = match tcx.coroutine_kind(d) { Some(k) => format!("{k:?}").replace(char::is_whitespace, ""), None => "-".into() }; let mov = tcx.coroutine_movability(d) == rustc_hir::Movability::Movable;
            let w = tcx.coroutine_hidden_types(d).instantiate_identity().skip_norm_wip(); let (_, v): (usize, Vec<u32>) = o.in_binder(|o| w.skip_binder().types.iter().map(|t| o.ty(t)).collect());
            o.line(format!("cor {n} {kind} {} {} {}", mov as u8, tcx.is_lang_item(d, rustc_attr_ir::lang_items::LangItem::Sized) as u8, list(&v)))
        }
        _ => {}
    }
}

fn env_line<'tcx>(o: &mut Out<'tcx>, done: &mut HashSet<DefId>, d: DefId) -> u32 {
    let n = o.def(d); if done.insert(d) { let f = o.fresh.take(); let v: Vec<u32> = o.tcx.param_env(d).caller_bounds().all_clauses(o.tcx).iter().map(|c| o.pred(c.as_predicate())).collect(); o.fresh = f; o.line(format!("env {n} {}", list(&v))) } n
}
/// Checks the items first, as rustc does; one that fails for good must not take the others with it.
fn check(tcx: TyCtxt<'_>) { let _ = rustc_span::fatal_error::catch_fatal_errors(|| rustc_hir_analysis::check_crate(tcx)); }

// ---- running

struct Cb(String);
impl Callbacks for Cb {
    fn after_expansion<'tcx>(&mut self, _: &rustc_interface::interface::Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let name = std::env::var("LAB_NAME").unwrap();
        match &*self.0 {
            "world" => {
                check(tcx); let mut o = Out::new(tcx);
                let crates: Vec<_> = tcx.crates(()).iter().copied().collect();
                let mut vis = String::new(); for k in std::iter::once(rustc_hir::def_id::LOCAL_CRATE).chain(crates.iter().copied()) { vis.push_str(&format!(" {:016x}", tcx.stable_crate_id(k).as_u64())) } o.line(format!("sees{vis}"));
                bodies::items(&mut o, rustc_hir::def_id::LOCAL_CRATE); world(&mut o, &[rustc_hir::def_id::LOCAL_CRATE]);
                std::fs::write(path(&name, "world"), o.text).unwrap();
            }
            "std" => { let mut o = Out::new(tcx); let mut v: Vec<_> = tcx.crates(()).iter().copied().filter(|k| format!("{:?}", tcx.used_crate_source(*k)).contains("/rustlib/")).collect(); v.sort(); world(&mut o, &v); for k in v { bodies::items(&mut o, k) } while let Some((k, d)) = o.met.pop() { describe(&mut o, k, d) } std::fs::write(path(&name, "world"), o.text).unwrap(); }
            "bodies" => { check(tcx); let mut o = Out::new(tcx); bodies::items(&mut o, rustc_hir::def_id::LOCAL_CRATE); world(&mut o, &[rustc_hir::def_id::LOCAL_CRATE]); /* the only crate of the toolchain that `std` does not lead to */ for &k in tcx.crates(()) { if tcx.crate_name(k).as_str() == "proc_macro" { bodies::items(&mut o, k); world(&mut o, &[k]) } } std::fs::write(path(&name, "world"), o.text).unwrap(); bodies::bodies(tcx, &name) }
            other => panic!("no phase {other}"),
        }
        Compilation::Stop
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(p) = std::env::var("LAB_PHASE") { return rustc_driver_impl::compiler_entrypoint(&a, &mut Cb(p)) }
    let run = |c: &mut std::process::Command| c.status().unwrap();
    let s = run(std::process::Command::new(&a[0]).args(&a[1..])); if !s.success() { std::process::exit(s.code().unwrap_or(1)) }
    let Some(name) = a.windows(2).find(|w| w[0] == "--crate-name").map(|w| w[1].clone()) else { return };
    if a.iter().any(|x| x.starts_with("--emit") && x.contains("link")) || !a.iter().any(|x| x.starts_with("--emit")) || name == "build_script_build" { return }
    let name = format!("{name}@{}", std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    let asked = std::env::var("LAB_CRATES").unwrap_or_default().split(',').any(|c| c == name || name.split('@').next() == Some(c));
    let me = std::env::current_exe().unwrap();
    let phase = |p: &str, name: &str, a: &[String]| { let mut c = std::process::Command::new(&me); c.args(a).arg("--cap-lints=allow").env("LAB_PHASE", p).env("LAB_NAME", name).env("RUSTC_BOOTSTRAP", "1"); if !run(&mut c).success() { eprintln!("warning: phase {p} of {name} failed") } };
    let again = std::env::var("LAB_AGAIN").is_ok();
    if !again { phase("world", &name, &a) }
    if !again && name.starts_with("all@") { phase("std", "std", &a) }
    if !asked { return }
    // the crate as one file, with all macros expanded, is what bodies are read from
    let text = path(&name, "rs"); let src = a.iter().position(|x| x.ends_with(".rs")).expect("a source file");
    if !std::path::Path::new(&text).exists() {
        let mut c = std::process::Command::new(&a[0]); let mut skip = false;
        for x in &a[1..] { if std::mem::take(&mut skip) { continue } if x == "--out-dir" { skip = true; continue } if x.starts_with("--emit") || x.starts_with("--json") || x.starts_with("--error-format") { continue } c.arg(x); }
        let out = c.arg("-Zunpretty=expanded").env("RUSTC_BOOTSTRAP", "1").output().unwrap(); std::fs::write(&text, out.stdout).unwrap(); run(std::process::Command::new("python3").arg(std::env::var("LAB_MEND").unwrap()).arg(&text));
    }
    let mut b = a.clone(); b[src] = text; b.retain(|x| !x.starts_with("--json") && !x.starts_with("--error-format"));
    let own = format!("{name}+own"); let mut c = std::process::Command::new(&me); c.args(&b).arg("--cap-lints=allow").arg("--error-format=short").env("LAB_PHASE", "bodies").env("LAB_NAME", &own).env("RUSTC_BOOTSTRAP", "1").stderr(std::fs::File::create(path(&name, "err")).unwrap());
    if let Ok(f) = std::env::var("LAB_FEATURES") { c.arg(format!("-Zcrate-attr=feature({f})")); }
    if !run(&mut c).success() { eprintln!("warning: bodies of {name} failed") }
}
