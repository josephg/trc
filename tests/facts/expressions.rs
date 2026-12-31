//! What rustc's checker has found of each expression, in the lines of the compiler's door/facts.rs.
//!
//! What a macro has written has no place of its own and is left out. `odd WHAT` says that a body has something that is
//! told otherwise here, so that it is not compared.
use crate::terms::Out;
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{self as hir};
use rustc_middle::hir::place::ProjectionKind;
use rustc_middle::ty::adjustment::{Adjust, AutoBorrow, AutoBorrowMutability, DerefAdjustKind, PointerCoercion};
use rustc_middle::ty::{self, TyCtxt};
use rustc_span::Span;

pub fn all(tcx: TyCtxt<'_>) -> String {
    let mut said = String::new();
    for owner in tcx.hir_body_owners() {
        // Those of closures belong to the body around them, and constants in types have none that is told apart.
        if tcx.is_typeck_child(owner.to_def_id()) || matches!(tcx.def_kind(owner), hir::def::DefKind::AnonConst) {
            continue;
        }
        let body = tcx.hir_body_owned_by(owner);
        let mut see = See { tcx, results: tcx.typeck(owner), out: Out::new(tcx), said: String::new() };
        let Some(at) = see.at(body.value.span) else { continue };
        see.line(format!("body {at} {}", tcx.def_path_str(owner)));
        see.visit_body(body);
        said.push_str(&see.said);
    }
    said
}
struct See<'tcx> {
    tcx: TyCtxt<'tcx>,
    results: &'tcx ty::TypeckResults<'tcx>,
    out: Out<'tcx>,
    said: String,
}
impl<'tcx> See<'tcx> {
    fn line(&mut self, line: String) {
        self.said.push_str(&line);
        self.said.push('\n');
    }
    fn at(&self, span: Span) -> Option<String> {
        if span.from_expansion() || span.is_dummy() {
            return None;
        }
        let file = self.tcx.sess.source_map().lookup_source_file(span.lo());
        let offset = |at| file.original_relative_byte_pos(at).0;
        Some(format!("{} {}-{}", file.name.prefer_local_unconditionally(), offset(span.lo()), offset(span.hi())))
    }
    fn shown(&mut self, ty: ty::Ty<'tcx>) -> String {
        let n = self.out.ty(ty);
        self.out.shown(n)
    }
    fn adjusts(&mut self, e: &hir::Expr<'tcx>) -> String {
        let mut s = String::new();
        for a in self.results.expr_adjustments(e) {
            s.push(match a.kind {
                Adjust::NeverToAny => 'N',
                Adjust::Deref(DerefAdjustKind::Builtin) => 'D',
                Adjust::Deref(DerefAdjustKind::Overloaded(d)) => {
                    if d.mutbl.is_mut() {
                        'O'
                    } else {
                        'o'
                    }
                }
                Adjust::Borrow(AutoBorrow::Ref(AutoBorrowMutability::Not)) => 'R',
                Adjust::Borrow(AutoBorrow::Ref(AutoBorrowMutability::Mut { allow_two_phase_borrow })) => {
                    if matches!(allow_two_phase_borrow, ty::adjustment::AllowTwoPhase::Yes) {
                        '2'
                    } else {
                        'M'
                    }
                }
                Adjust::Borrow(AutoBorrow::RawPtr(_)) => 'P',
                Adjust::Pointer(PointerCoercion::Unsize) => 'U',
                Adjust::Pointer(PointerCoercion::ReifyFnPointer(_)) => 'F',
                Adjust::Pointer(PointerCoercion::ClosureFnPointer(_)) => 'C',
                Adjust::Pointer(PointerCoercion::MutToConstPointer) => 'X',
                Adjust::Pointer(PointerCoercion::UnsafeFnPointer) => 'u',
                _ => '?',
            })
        }
        if s.is_empty() {
            "-".into()
        } else {
            s
        }
    }
}
impl<'tcx> Visitor<'tcx> for See<'tcx> {
    type NestedFilter = rustc_middle::hir::nested_filter::OnlyBodies;
    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> {
        self.tcx
    }
    fn visit_anon_const(&mut self, _: &'tcx hir::AnonConst) {}
    fn visit_inline_const(&mut self, _: &'tcx hir::ConstBlock) {
        self.line("odd const block".into())
    }
    fn visit_pat(&mut self, pat: &'tcx hir::Pat<'tcx>) {
        // In `(a, b) = c` rustc makes variables of its own, at the places of `a` and `b`.
        if let hir::PatKind::Binding(_, _, name, _) = pat.kind
            && let Ok(text) = self.tcx.sess.source_map().span_to_snippet(name.span)
            && text.trim_start_matches("r#") == name.name.as_str()
            && let Some(at) = self.at(name.span)
            && let Some(ty) = self.results.node_type_opt(pat.hir_id)
        {
            let from = at.rsplit_once('-').expect("as `at` has it").0;
            let ty = self.shown(ty);
            self.line(format!("b {from} {ty}"))
        }
        intravisit::walk_pat(self, pat)
    }
    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::InlineAsm(_) = expr.kind {
            self.line("odd asm".into())
        }
        if let Some(at) = self.at(expr.span)
            && !matches!(expr.kind, hir::ExprKind::DropTemps(_))
        {
            // Of `for`, `?`, `.await` and blocks rustc has expressions that nobody wrote at these places.
            let is_made = match expr.kind {
                hir::ExprKind::Match(_, _, source) => !matches!(source, hir::MatchSource::Normal),
                // `let P = x` in a condition is no expression with us.
                hir::ExprKind::Loop(..) | hir::ExprKind::Block(..) | hir::ExprKind::Let(..) => true,
                _ => false,
            };
            if let Some(ty) = self.results.expr_ty_opt(expr).filter(|_| !is_made) {
                let (ty, adjusts) = (self.shown(ty), self.adjusts(expr));
                self.line(format!("e {at} {adjusts} {ty}"))
            }
            if let Some(callee) = self.results.type_dependent_def_id(expr.hir_id)
                && !matches!(expr.kind, hir::ExprKind::Path(_) | hir::ExprKind::Struct(..))
                && let Some(args) = self.results.node_args_opt(expr.hir_id)
            {
                let args = self.out.args(args);
                let args: Vec<String> = args.iter().map(|n| self.out.shown(*n)).collect();
                self.line(format!("c {at} fnd {}({})", self.tcx.item_name(callee), args.join(", ")))
            }
        }
        if let hir::ExprKind::Closure(closure) = expr.kind {
            self.closure(expr, closure)
        }
        intravisit::walk_expr(self, expr)
    }
}
impl<'tcx> See<'tcx> {
    fn closure(&mut self, expr: &hir::Expr<'tcx>, closure: &hir::Closure<'tcx>) {
        if !matches!(closure.kind, hir::ClosureKind::Closure) {
            return self.line("odd async".into());
        }
        let Some(at) = self.at(expr.span) else { return };
        let ty::Closure(_, args) = self.results.node_type(expr.hir_id).kind() else { return };
        let mut captures: Vec<String> = vec![];
        for captured in self.results.closure_min_captures_flattened(closure.def_id) {
            let by = match captured.info.capture_kind {
                ty::UpvarCapture::ByValue | ty::UpvarCapture::ByUse => "v",
                ty::UpvarCapture::ByRef(ty::BorrowKind::Immutable) => "I",
                ty::UpvarCapture::ByRef(_) => "M",
            };
            let parts = captured.place.projections.iter().map(|part| match part.kind {
                ProjectionKind::Deref => ".*".to_string(),
                ProjectionKind::Field(field, variant) => format!(".{}:{}", variant.as_u32(), field.as_u32()),
                _ => ".?".into(),
            });
            captures.push(format!("{by}{}{}", captured.var_ident.name, parts.collect::<String>()))
        }
        captures.sort();
        self.line(format!("k {at} {:?} {}", args.as_closure().kind(), captures.join(" ")))
    }
}
