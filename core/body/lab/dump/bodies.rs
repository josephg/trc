//! What a checker of bodies needs beyond the solver's world: names, functions, fields, inherent impls; the bodies of
//! one crate by their place in the text; and what rustc says of each expression. One line per thing, as in `terms.rs`.
use crate::*;
use rustc_hir::{
    self as hir,
    def::{CtorKind, CtorOf, Res},
    intravisit::{self, Visitor as _},
    HirId,
};
use rustc_middle::hir::place::ProjectionKind;
use rustc_middle::ty::adjustment::{Adjust, AutoBorrow, AutoBorrowMutability, DerefAdjustKind, PointerCoercion};
use rustc_span::{
    def_id::{CrateNum, DefIndex, LOCAL_CRATE},
    Span,
};
use std::collections::BTreeMap;

fn names(tcx: TyCtxt<'_>, d: DefId) -> String {
    let g = tcx.generics_of(d);
    let n: Vec<String> = (0..g.count())
        .map(|i| g.param_at(i, tcx).name.to_string().replace(' ', "_"))
        .collect();
    format!("{} {} {}", g.parent_count, generics(tcx, d), n.join(" "))
}
fn open(tcx: TyCtxt<'_>, d: DefId) -> u8 {
    tcx.visibility(d).is_public() as u8
}
/// The feature that others need for it. `lookup_stability` looks at the impl or trait around it as well.
fn unstable(o: &mut Out<'_>, d: DefId, n: u32) {
    if let Some(is) = o.tcx.lookup_stability(d).filter(|s| s.is_unstable()) {
        o.line(format!("unstable {n} {}", is.feature))
    }
}
fn identity<'tcx>(o: &mut Out<'tcx>, d: DefId) -> u32 {
    let t = o.tcx.type_of(d).instantiate_identity().skip_norm_wip();
    o.ty(t)
}

/// Every item of a crate that a body can name.
pub fn items<'tcx>(o: &mut Out<'tcx>, k: CrateNum) {
    let tcx = o.tcx;
    let all: Vec<DefId> = if k == LOCAL_CRATE {
        tcx.iter_local_def_id().map(|d| d.to_def_id()).collect()
    } else {
        (0..rustc_metadata::creader::CStore::from_tcx(tcx).num_def_ids_untracked(k))
            .map(|i| DefId { krate: k, index: DefIndex::from_usize(i) })
            .collect()
    };
    for d in all {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| item(o, d)));
    }
}
fn item<'tcx>(o: &mut Out<'tcx>, d: DefId) {
    let tcx = o.tcx;
    if matches!(tcx.def_kind(d), DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::Trait | DefKind::TyAlias) {
        for p in &tcx.generics_of(d).own_params {
            if let Some(v) = p.default_value(tcx) {
                let v = v.instantiate_identity().skip_norm_wip();
                let t = o.args(tcx.mk_args(&[v]))[0];
                let n = o.def(d);
                o.line(format!("dfl {n} {} {t}", p.index))
            }
        }
    }
    match tcx.def_kind(d) {
        DefKind::Fn | DefKind::AssocFn => {
            let n = o.meet('f', d);
            let (mut c, mut has_self, mut default) = ("0".to_string(), 0, 0);
            if let Some(a) = tcx.opt_associated_item(d) {
                has_self = a.is_method() as u8;
                let p = tcx.parent(d);
                let m = o.def(p);
                c = format!(
                    "{}{m}",
                    if matches!(tcx.def_kind(p), DefKind::Trait) {
                        't'
                    } else {
                        'i'
                    }
                );
                default = a.defaultness(tcx).has_value() as u8
            }
            let own = tcx.generics_of(d).own_params.iter().filter(|p| p.kind.is_synthetic()).count();
            let intrinsic = tcx.intrinsic(d).is_some() as u8;
            o.line(format!(
                "fun {n} {} {c} {has_self} {default} {} {own} {intrinsic} {}",
                tcx.item_name(d),
                open(tcx, d),
                names(tcx, d)
            ));
            if tcx.lookup_const_stability(d).is_some_and(|s| s.promotable) {
                o.line(format!("promotable {n}"))
            }
            unstable(o, d, n)
        }
        DefKind::Struct | DefKind::Enum | DefKind::Union => {
            let n = o.meet('a', d);
            let a = tcx.adt_def(d);
            let mut s = format!(
                "adtx {n} {} {} {} {}",
                tcx.item_name(d),
                if a.is_enum() {
                    'e'
                } else if a.is_union() {
                    'u'
                } else {
                    's'
                },
                names(tcx, d).replace(' ', ","),
                a.variants().len()
            );
            for v in a.variants() {
                let (k, c) = match v.ctor {
                    Some((CtorKind::Fn, c)) => ('t', o.meet('f', c)),
                    Some((CtorKind::Const, _)) => ('u', 0),
                    None => ('n', 0),
                };
                let vd = o.def(v.def_id);
                s.push_str(&format!(" {} {vd} {k} {c} {}", v.name, v.fields.len()));
                for f in &v.fields {
                    s.push_str(&format!(" {} {} {}", f.name, open(tcx, f.did), identity(o, f.did)))
                }
            }
            o.line(s);
        }
        DefKind::Trait => {
            let n = o.meet('t', d);
            let v: Vec<String> = tcx
                .associated_items(d)
                .in_definition_order()
                .filter_map(|i| {
                    let name = i.opt_name()?;
                    let m = o.def(i.def_id);
                    Some(format!("{name} {} {m}", assoc_kind(tcx, i.def_id)))
                })
                .collect();
            o.line(format!(
                "traitx {n} {} {} {} {}",
                tcx.item_name(d),
                names(tcx, d).replace(' ', ","),
                v.len(),
                v.join(" ")
            ))
        }
        DefKind::Impl { of_trait: false } => {
            let n = o.def(d);
            let t = identity(o, d);
            let c = clauses(o, d);
            let v: Vec<String> = tcx
                .associated_items(d)
                .in_definition_order()
                .filter_map(|i| {
                    let name = i.opt_name()?;
                    let m = o.def(i.def_id);
                    Some(format!("{name} {} {m} {}", assoc_kind(tcx, i.def_id), open(tcx, i.def_id)))
                })
                .collect();
            o.line(format!("inh {n} {} {t} {c} {} {}", generics(tcx, d), v.len(), v.join(" ")));
        }
        DefKind::Const { .. } | DefKind::AssocConst { .. } | DefKind::Static { .. } => {
            let n = o.def(d);
            let t = identity(o, d);
            let kind = match tcx.def_kind(d) {
                DefKind::Static { mutability, .. } => {
                    if mutability.is_mut() {
                        'm'
                    } else {
                        's'
                    }
                }
                _ => 'c',
            };
            let up = tcx.opt_associated_item(d).map_or(0, |_| {
                let p = tcx.parent(d);
                o.def(p)
            });
            o.line(format!("con {n} {} {kind} {t} {up} {}", tcx.item_name(d), generics(tcx, d)));
            unstable(o, d, n);
            // One of a trait is judged by its type, and so is each whose type tells enough.
            let of_trait = tcx.opt_associated_item(d).is_some() && tcx.def_kind(tcx.parent(d)) == DefKind::Trait;
            let ty = tcx.type_of(d).instantiate_identity().skip_norm_wip();
            let env = ty::TypingEnv::non_body_analysis(tcx, d);
            if kind == 'c' && !of_trait && (!ty.is_freeze(tcx, env) || ty.needs_drop(tcx, env)) {
                let has = tcx.mir_const_qualif(d);
                o.line(format!("qualities {n} {} {}", has.has_mut_interior as u8, has.needs_drop as u8))
            }
        }
        DefKind::TyAlias => {
            let n = o.def(d);
            let t = identity(o, d);
            o.line(format!("tya {n} {t} {}", names(tcx, d)));
            // Of other items their clauses say it.
            for p in &tcx.generics_of(d).own_params {
                if let ty::GenericParamDefKind::Const { .. } = p.kind {
                    let t = identity(o, p.def_id);
                    o.line(format!("tyac {n} {} {t}", p.index))
                }
            }
        }
        _ => {}
    }
}
fn assoc_kind(tcx: TyCtxt<'_>, d: DefId) -> char {
    match tcx.def_kind(d) {
        DefKind::AssocFn => 'f',
        DefKind::AssocTy => 't',
        _ => 'c',
    }
}

/// The bodies of this crate, whose text is one file: rustc's own output of the expanded crate.
pub fn bodies(tcx: TyCtxt<'_>, name: &str) {
    let mut o = Out::new(tcx);
    let sm = tcx.sess.source_map();
    o.line(format!("edition {}", tcx.sess.edition()));
    let mut features: Vec<String> = tcx
        .features()
        .enabled_features_iter_stable_order()
        .map(|f| f.0.to_string())
        .collect();
    // The crates below std need no feature for each other.
    if tcx.sess.opts.unstable_opts.force_unstable_if_unmarked {
        features.push("rustc_private".into())
    }
    o.line(format!("features {}", features.join(" ")));
    // What is left out, and why; and in the bodies that are written, expressions of which nothing is said, by the macro
    // they come from.
    let mut left: BTreeMap<String, usize> = BTreeMap::new();
    let mut silent: BTreeMap<String, usize> = BTreeMap::new();
    let mut written = 0;
    for b in tcx.hir_body_owners() {
        let kind = tcx.def_kind(b);
        if !matches!(
            kind,
            DefKind::Fn
                | DefKind::AssocFn
                | DefKind::Const { .. }
                | DefKind::AssocConst { .. }
                | DefKind::Static { .. }
        ) {
            *left
                .entry(format!(
                    "part of another body or of a type: {}",
                    format!("{kind:?}").split([' ', '{']).next().unwrap()
                ))
                .or_default() += 1;
            continue;
        }
        let ok = rustc_span::fatal_error::catch_fatal_errors(|| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tcx.typeck(b).tainted_by_errors.is_none()))
        });
        if !matches!(ok, Ok(Ok(true))) {
            *left.entry("rustc finds an error in it".into()).or_default() += 1;
            continue;
        }
        let Some(body) = tcx.hir_maybe_body_owned_by(b) else {
            *left.entry("without a body".into()).or_default() += 1;
            continue;
        };
        let d = b.to_def_id();
        let base = sm.lookup_byte_offset(body.value.span.lo()).sf.start_pos.0;
        let at = |s: Span| format!("{} {}", s.lo().0 - base, s.hi().0 - base);
        if body.value.span.from_expansion() {
            *left.entry(format!("from {}", origin(body.value.span))).or_default() += 1;
            continue;
        }
        written += 1;
        let mut envs = HashSet::new();
        let e = env_line(&mut o, &mut envs, d);
        let this = {
            let p = tcx.parent(d);
            match tcx.def_kind(p) {
                DefKind::Impl { .. } => identity(&mut o, p),
                _ => 0,
            }
        };
        let within = tcx.parent_module_from_def_id(b);
        let m = o.def(within.to_def_id());
        let up = {
            let p = tcx.parent(d);
            if matches!(tcx.def_kind(p), DefKind::Impl { .. } | DefKind::Trait) {
                o.def(p)
            } else {
                0
            }
        };
        o.line(format!(
            "body {e} {} {} {this} {m} {up} {}",
            at(body.value.span),
            match kind {
                DefKind::Fn | DefKind::AssocFn => 'f',
                DefKind::Static { .. } => 's',
                _ => 'c',
            },
            names(tcx, d)
        ));
        {
            let own: Vec<u32> = tcx
                .opaque_types_and_coroutines_defined_by(b)
                .iter()
                .map(|d| o.def(d.to_def_id()))
                .collect();
            o.line(format!("own {}", list(&own)));
        }
        let g = tcx.generics_of(d);
        for i in 0..g.count() {
            let p = g.param_at(i, tcx);
            if let ty::GenericParamDefKind::Const { .. } = p.kind {
                let t = identity(&mut o, p.def_id);
                o.line(format!("cpt {i} {t}"))
            }
        }
        let r = tcx.typeck(b);
        if matches!(kind, DefKind::Fn | DefKind::AssocFn) {
            let s = r.liberated_fn_sigs()[tcx.local_def_id_to_hir_id(b)];
            // The same with its lifetimes.
            let written = tcx.liberate_late_bound_regions(d, tcx.fn_sig(d).instantiate_identity().skip_norm_wip());
            for ((p, t), written) in body.params.iter().zip(s.inputs()).zip(written.inputs()) {
                let t = o.ty(*t);
                let written = o.ty(*written);
                let a = if p.pat.span.from_expansion() {
                    "0 0".into()
                } else {
                    at(p.pat.span)
                };
                let imp = matches!(p.pat.kind, hir::PatKind::Binding(_, _, i, None)
                    if i.name == rustc_span::symbol::kw::SelfLower
                        && sm.span_to_snippet(p.span).is_ok_and(|s| s.contains('&'))) as u8;
                o.line(format!("param {a} {t} {imp} {written}"))
            }
            let (t, written) = (o.ty(s.output()), o.ty(written.output()));
            o.line(format!("ret {t} {written}"))
        } else {
            let t = tcx.type_of(d).instantiate_identity().skip_norm_wip();
            let t = o.ty(t);
            o.line(format!("ret {t}"))
        }
        let mut v = See {
            module: within.to_def_id(),
            o: &mut o,
            tcx,
            r,
            base,
            said: HashSet::new(),
            silent: &mut silent,
        };
        for p in body.params {
            v.visit_pat(p.pat)
        }
        v.visit_expr(body.value);
        // Types as they are written, of `let` and `as`. One in which a type is left out is only counted.
        let mut holes = 0;
        for (_, user) in r.user_provided_types().items_in_stable_order() {
            let ty::UserTypeKind::Ty(t) = user.value.kind else {
                continue;
            };
            let t = rustc_type_ir::TypeFoldable::fold_with(t, &mut LeftOut(tcx));
            if t.has_type_flags(ty::TypeFlags::HAS_CANONICAL_BOUND) {
                holes += 1;
                continue;
            }
            let t = o.ty(t);
            o.line(format!("u {t}"))
        }
        if holes > 0 {
            o.line(format!("uh {holes}"))
        }
        o.line("end".into());
    }
    let mut n = 0;
    while let Some((k, d)) = o.met.pop() {
        n += 1;
        if n > 2_000_000 {
            break;
        }
        describe(&mut o, k, d)
    }
    std::fs::write(path(name, "bodies"), o.text).unwrap();
    let mut told = format!(
        "{written} bodies written, {} left out, {} expressions within them not told\n",
        left.values().sum::<usize>(),
        silent.values().sum::<usize>()
    );
    for (what, all) in [("left out", left), ("not told, from", silent)] {
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (why, n) in all {
            told.push_str(&format!("  {n:6} {what}: {why}\n"))
        }
    }
    std::fs::write(path(name, "counts"), told).unwrap();
}

/// Erases the lifetimes that are left out in a type as it is written.
struct LeftOut<'tcx>(TyCtxt<'tcx>);
impl<'tcx> ty::TypeFolder<TyCtxt<'tcx>> for LeftOut<'tcx> {
    fn cx(&self) -> TyCtxt<'tcx> {
        self.0
    }
    fn fold_region(&mut self, r: ty::Region<'tcx>) -> ty::Region<'tcx> {
        match r.kind() {
            ty::ReBound(ty::BoundVarIndexKind::Canonical, _) => self.0.lifetimes.re_erased,
            _ => r,
        }
    }
}

/// The macro or the like that a piece of text comes from.
fn origin(s: Span) -> String {
    s.ctxt().outer_expn_data().kind.descr()
}

struct See<'a, 'tcx> {
    module: DefId,
    silent: &'a mut BTreeMap<String, usize>,
    o: &'a mut Out<'tcx>,
    tcx: TyCtxt<'tcx>,
    r: &'tcx ty::TypeckResults<'tcx>,
    base: u32,
    said: HashSet<String>,
}
impl<'tcx> See<'_, 'tcx> {
    fn at(&self, s: Span) -> Option<String> {
        if s.from_expansion() || s.is_dummy() {
            return None;
        }
        Some(format!("{} {}", s.lo().0.checked_sub(self.base)?, s.hi().0 - self.base))
    }
    fn once(&mut self, s: String) {
        if self.said.insert(s.clone()) {
            self.o.line(s)
        }
    }
    fn res(&mut self, r: Res) -> Option<(char, String)> {
        Some(match r {
            Res::PrimTy(p) => ('t', format!("p {}", p.name())),
            Res::SelfTyParam { .. } => ('t', "P 0".into()),
            Res::SelfTyAlias { alias_to, .. } => ('t', format!("z {}", identity(self.o, alias_to))),
            Res::SelfCtor(d) => ('v', format!("Z {}", identity(self.o, d))),
            Res::Def(k, d) => {
                let tcx = self.tcx;
                let n = self.o.def(d);
                match k {
                    DefKind::Mod => ('t', format!("M {n}")),
                    DefKind::Struct | DefKind::Enum | DefKind::Union => ('t', format!("S {n}")),
                    DefKind::Variant => {
                        let p = self.o.def(tcx.parent(d));
                        ('t', format!("V {p} {n}"))
                    }
                    DefKind::Trait | DefKind::TraitAlias => ('t', format!("T {n}")),
                    DefKind::TyAlias => ('t', format!("A {n}")),
                    DefKind::ForeignTy => ('t', format!("X {n}")),
                    DefKind::TyParam => {
                        ('t', format!("P {}", tcx.generics_of(tcx.parent(d)).param_def_id_to_index(tcx, d)?))
                    }
                    DefKind::ConstParam => {
                        ('v', format!("N {}", tcx.generics_of(tcx.parent(d)).param_def_id_to_index(tcx, d)?))
                    }
                    DefKind::Fn | DefKind::AssocFn => ('v', format!("F {n}")),
                    DefKind::Const { .. } | DefKind::Static { .. } | DefKind::AssocConst { .. } => {
                        ('v', format!("C {n}"))
                    }
                    DefKind::AssocTy => ('t', format!("Q {n}")),
                    DefKind::Ctor(CtorOf::Struct, _) => {
                        let p = self.o.def(tcx.parent(d));
                        ('v', format!("K {p}"))
                    }
                    DefKind::Ctor(CtorOf::Variant, _) => {
                        let v = tcx.parent(d);
                        let (v, p) = (self.o.def(v), self.o.def(tcx.parent(v)));
                        ('v', format!("V {p} {v}"))
                    }
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
    fn traits(&mut self, id: HirId, name: rustc_span::Symbol) {
        let Some(v) = self.tcx.in_scope_traits(id) else { return };
        let mut l: Vec<u32> = vec![];
        for c in v {
            if let Some(i) = self.tcx.associated_items(c.def_id).filter_by_name_unhygienic(name).next() {
                let _ = i;
                let d = self.o.def(c.def_id); // in the prelude and imported once more

                if !l.contains(&d) {
                    l.push(d)
                }
            }
        }
        self.once(format!("ts {name} {}", list(&l)));
    }
    fn adjusts(&mut self, e: &hir::Expr<'tcx>) -> String {
        let mut s = String::new();
        for a in self.r.expr_adjustments(e) {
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
impl<'tcx> intravisit::Visitor<'tcx> for See<'_, 'tcx> {
    type NestedFilter = rustc_middle::hir::nested_filter::OnlyBodies;
    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> {
        self.tcx
    }
    fn visit_anon_const(&mut self, _: &'tcx hir::AnonConst) {}
    fn visit_inline_const(&mut self, c: &'tcx hir::ConstBlock) {
        self.o.line("odd constblock".into());
        let _ = c;
    }
    fn visit_path(&mut self, p: &hir::Path<'tcx>, _: HirId) {
        let mut up: Option<Res> = None;
        for (i, s) in p.segments.iter().enumerate() {
            let last = i + 1 == p.segments.len();
            let res = match (s.ident.name, up) {
                // rustc does not say what these are.
                (rustc_span::symbol::kw::Super, None) => Res::Def(DefKind::Mod, self.tcx.parent(self.module)),
                (rustc_span::symbol::kw::Super, Some(Res::Def(DefKind::Mod, m))) => {
                    Res::Def(DefKind::Mod, self.tcx.parent(m))
                }
                _ if last => p.res,
                _ => s.res,
            };
            if s.ident.name == rustc_span::symbol::kw::PathRoot {
                continue;
            }
            if let Some((space, r)) = self.res(res) {
                match up {
                    None => self.once(format!("n {space} {} {r}", s.ident.name)),
                    Some(Res::Def(DefKind::Mod, m)) => {
                        let m = self.o.def(m);
                        self.once(format!("m {m} {space} {} {r}", s.ident.name))
                    }
                    _ => {}
                }
            }
            up = Some(res);
        }
        intravisit::walk_path(self, p)
    }
    fn visit_qpath(&mut self, q: &'tcx hir::QPath<'tcx>, id: HirId, sp: Span) {
        if let hir::QPath::TypeRelative(_, s) = q {
            self.traits(id, s.ident.name)
        }
        let _ = sp;
        intravisit::walk_qpath(self, q, id)
    }
    fn visit_pat(&mut self, p: &'tcx hir::Pat<'tcx>) {
        // In `(a, b) = c` rustc makes variables of its own, at the places of `a` and `b`.
        if let hir::PatKind::Binding(_, _, name, _) = p.kind
            && self
                .tcx
                .sess
                .source_map()
                .span_to_snippet(name.span)
                .is_ok_and(|s| s.trim_start_matches("r#") == name.name.as_str())
            && let Some(a) = self.at(name.span)
            && let Some(t) = self.r.node_type_opt(p.hir_id)
        {
            let t = self.o.ty(t);
            self.o.line(format!("b {a} {t}"))
        }
        intravisit::walk_pat(self, p)
    }
    fn visit_expr(&mut self, e: &'tcx hir::Expr<'tcx>) {
        if let hir::ExprKind::MethodCall(s, ..) = e.kind {
            self.traits(e.hir_id, s.ident.name)
        }
        if let hir::ExprKind::InlineAsm(_) = e.kind {
            self.o.line("odd asm".into())
        }
        if self.at(e.span).is_none() {
            *self.silent.entry(origin(e.span)).or_default() += 1
        }
        if let Some(a) = self.at(e.span)
            && !matches!(e.kind, hir::ExprKind::DropTemps(_))
        {
            if let Some(t) = self.r.expr_ty_opt(e) {
                let t = self.o.ty(t);
                let j = self.adjusts(e);
                let k = match e.kind {
                    hir::ExprKind::Match(_, _, hir::MatchSource::Normal) => 'e',
                    hir::ExprKind::Match(..) | hir::ExprKind::Loop(..) | hir::ExprKind::Block(..) => 'd',
                    _ => 'e',
                };
                self.o.line(format!("{k} {a} {t} {j}"))
            }
            if let Some(d) = self.r.type_dependent_def_id(e.hir_id)
                && !matches!(e.kind, hir::ExprKind::Path(_) | hir::ExprKind::Struct(..))
                && let Some(g) = self.r.node_args_opt(e.hir_id)
            {
                let n = self.o.def(d);
                let g = self.o.args(g);
                self.o.line(format!("c {a} {n} {}", list(&g)))
            }
        }
        if let hir::ExprKind::Closure(c) = e.kind {
            let d = c.def_id;
            let n = self.o.def(d.to_def_id());
            if !matches!(c.kind, hir::ClosureKind::Closure) {
                self.o.line("odd async".into())
            } else {
                let kind = match self.r.node_type(e.hir_id).kind() {
                    ty::Closure(_, a) => format!("{:?}", a.as_closure().kind()),
                    _ => "?".into(),
                };
                let caps: Vec<String> = self
                    .r
                    .closure_min_captures_flattened(d)
                    .map(|c| {
                        let by = match c.info.capture_kind {
                            ty::UpvarCapture::ByValue => "v".to_string(),
                            ty::UpvarCapture::ByUse => "u".into(),
                            ty::UpvarCapture::ByRef(b) => format!("{b:?}").chars().next().unwrap().to_string(),
                        };
                        let way: String = c
                            .place
                            .projections
                            .iter()
                            .map(|p| match p.kind {
                                ProjectionKind::Deref => ".*".to_string(),
                                ProjectionKind::Field(f, v) => format!(".{}:{}", v.as_u32(), f.as_u32()),
                                _ => ".?".into(),
                            })
                            .collect();
                        format!("{by}{}{way}", c.var_ident.name)
                    })
                    .collect();
                if let Some(a) = self.at(e.span) {
                    self.o.line(format!("k {a} {n} {kind} {} {}", caps.len(), caps.join(" ")))
                }
            }
        }
        intravisit::walk_expr(self, e)
    }
}
