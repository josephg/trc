//! What rustc has read of the declarations of a crate, a line for each thing, in the form of `-Z core=declared`:
//!
//!     declared FILE.rs [ARGUMENTS OF RUSTC]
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

#[path = "../dump/terms.rs"]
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
fn main() {
    let mut arguments: Vec<String> = std::env::args().collect();
    arguments.push("--cap-lints=allow".into());
    rustc_driver_impl::compiler_entrypoint(&arguments, &mut Declared)
}
