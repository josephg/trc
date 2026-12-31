//! What rustc knows of a crate, a line for each thing, in the form in which derust prints the same:
//!
//!     driver FILE.rs [ARGUMENTS OF RUSTC]            its declarations, as `-Z core=declared`
//!     RUSTC_WRAPPER=driver FACTS=NAME,.. FACTS_OUT=FOLDER cargo check      builds as usual, and writes for each of these
//!                                                    crates what every expression is, as `-Z core=facts`, with a line
//!                                                    `body FILE FROM-TO PATH` before those of each body
#![feature(rustc_private)]
#![allow(internal_features, unused_imports)]
#![forbid(unsafe_code)]
extern crate rustc_abi;
extern crate rustc_driver;
extern crate rustc_driver_impl;
extern crate rustc_hir;
extern crate rustc_infer;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_span;
extern crate rustc_trait_selection;
extern crate rustc_type_ir;

use rustc_driver::{Callbacks, Compilation};
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeVisitableExt};
use rustc_span::Span;
use std::collections::{HashMap, HashSet};

mod expressions;
mod terms;
use terms::Out;

struct Declared;
impl Callbacks for Declared {
    fn after_expansion<'tcx>(&mut self, _: &rustc_interface::interface::Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let mut out = Out::new(tcx);
        for id in tcx.hir_crate_items(()).definitions() {
            let d = id.to_def_id();
            let said = |out: &mut Out<'tcx>, what: &str, at: Span, last: Vec<u32>, word: &str| {
                if at.from_expansion() || tcx.def_span(d).from_expansion() { return }
                let place = tcx.sess.source_map().lookup_char_pos(at.lo());
                let place = format!("{what} {}:{}", place.line, place.col.0 + 1);
                // Of an alias rustc asks for its bounds only with a feature.
                let clauses = if what == "alias" { &[][..] } else { tcx.explicit_clauses_of(d).clauses };
                let mut all: Vec<String> = clauses.iter().map(|(c, _)| { let n = out.pred(c.as_predicate()); out.shown(n) }).collect();
                all.sort();
                for one in all { println!("{place} {one}") }
                for n in last { println!("{place} {word} {}", out.shown(n)) }
            };
            match tcx.def_kind(d) {
                DefKind::Fn | DefKind::AssocFn => {
                    let n = out.sig(tcx.fn_sig(d).instantiate_identity().skip_norm_wip());
                    said(&mut out, "fn", tcx.def_ident_span(d).unwrap(), vec![n], "sig")
                }
                DefKind::Struct | DefKind::Enum | DefKind::Union => {
                    let fields = tcx.adt_def(d).all_fields().map(|f| out.ty(tcx.type_of(f.did).instantiate_identity().skip_norm_wip())).collect();
                    said(&mut out, "type", tcx.def_ident_span(d).unwrap(), fields, "field")
                }
                DefKind::Impl { of_trait } => {
                    let hir = tcx.hir_expect_item(id).expect_impl();
                    let (at, n) = if of_trait {
                        let n = out.trait_ref(tcx.impl_trait_ref(d).instantiate_identity().skip_norm_wip(), tcx.impl_polarity(d) == ty::ImplPolarity::Negative);
                        (hir.of_trait.unwrap().trait_ref.path.span, n)
                    } else {
                        (hir.self_ty.span, out.ty(tcx.type_of(d).instantiate_identity().skip_norm_wip()))
                    };
                    said(&mut out, "impl", at, vec![n], "head")
                }
                DefKind::TyAlias => {
                    let (_, _, hir) = tcx.hir_expect_item(id).expect_ty_alias();
                    let n = out.ty(tcx.type_of(d).instantiate_identity().skip_norm_wip());
                    said(&mut out, "alias", hir.span, vec![n], "is")
                }
                _ => {}
            }
        }
        Compilation::Stop
    }
}
/// rustc itself says how a crate is called, for the first of the two runs of a crate whose facts are wanted.
struct Expressions(String);
impl Callbacks for Expressions {
    fn after_analysis<'tcx>(&mut self, _: &rustc_interface::interface::Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        std::fs::write(&self.0, expressions::all(tcx)).expect("the folder is there");
        Compilation::Stop
    }
}
fn main() {
    let mut arguments: Vec<String> = std::env::args().collect();
    let Ok(folder) = std::env::var("FACTS_OUT") else {
        arguments.push("--cap-lints=allow".into());
        return rustc_driver_impl::compiler_entrypoint(&arguments, &mut Declared);
    };
    // As a wrapper: the first argument is rustc.
    arguments.remove(0);
    let of = |flag: &str| arguments.windows(2).find(|two| two[0] == flag).map(|two| two[1].clone());
    let wanted = std::env::var("FACTS").unwrap_or_default();
    let name = of("--crate-name").filter(|name| wanted.split(',').any(|wanted| wanted == name) && of("--out-dir").is_some());
    let done = std::process::Command::new(&arguments[0]).args(&arguments[1..]).status().expect("rustc runs");
    if let Some(name) = name.filter(|_| done.success()) {
        let arguments: Vec<String> = arguments.into_iter().filter(|x| !x.starts_with("--json") && !x.starts_with("--error-format")).collect();
        let arguments = [&arguments[..], &["--cap-lints=allow".into()]].concat();
        return rustc_driver_impl::compiler_entrypoint(&arguments, &mut Expressions(format!("{folder}/{name}")));
    }
    std::process::exit(done.code().unwrap_or(1))
}
