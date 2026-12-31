//! rustc's types and predicates as numbered terms, and `shown` as one line, in the form of `shown` in the compiler's
//! door/declared.rs. Bound lifetimes are numbered by first use, so equal binders are equal text.
use crate::*;
use rustc_middle::ty::{BoundVarIndexKind, GenericArgKind, IsRigid, TermKind};
use rustc_middle::ty::TypeVisitableExt;
use rustc_type_ir::Interner as _;

pub struct Out<'tcx> {
    pub tcx: TyCtxt<'tcx>,
    pub text: String,
    terms: HashMap<(String, Vec<u32>), u32>,
    nodes: Vec<(String, Vec<u32>)>,
    defs: HashMap<DefId, u32>,
    /// By the number of an item, less 1.
    names: Vec<String>,
    /// Items met and not yet described.
    pub met: Vec<(char, DefId)>,
    seen: HashSet<(char, DefId)>,
    binders: Vec<Vec<ty::BoundVar>>,
    /// `Some`: every erased lifetime becomes a lifetime variable of its own.
    pub fresh: Option<u32>,
}

impl<'tcx> Out<'tcx> {
    pub fn new(tcx: TyCtxt<'tcx>) -> Self {
        Out { tcx, text: String::new(), terms: HashMap::new(), nodes: vec![], defs: HashMap::new(), names: vec![], met: vec![], seen: HashSet::new(), binders: vec![], fresh: None }
    }
    pub fn line(&mut self, s: String) { self.text.push_str(&s); self.text.push('\n') }
    pub fn def(&mut self, d: DefId) -> u32 {
        if let Some(&n) = self.defs.get(&d) { return n }
        let n = self.defs.len() as u32 + 1; self.defs.insert(d, n); self.names.push(self.tcx.opt_item_name(d).map_or("?".to_string(), |s| s.to_string()));
        let h = self.tcx.def_path_hash(d).0; let (a, b) = h.split();
        let p = format!("{}{}", self.tcx.crate_name(d.krate), self.tcx.def_path(d).to_string_no_crate_verbose()).replace(char::is_whitespace, "");
        self.line(format!("D {n} {:016x}{:016x} {p}", a.as_u64(), b.as_u64())); n
    }
    /// A term as one line, with the names of items: for `declared`.
    pub fn shown(&self, n: u32) -> String {
        let (tag, kids) = &self.nodes[n as usize - 1];
        let (kind, rest) = tag.split_once(' ').unwrap_or((tag, ""));
        let name = |of: &str| { let n: usize = of.parse().unwrap(); self.names[n - 1].clone() };
        let head = match kind {
            "proj" if name(rest) == "?" => return "opq".into(),
            "adt" | "foreign" | "fnd" | "proj" | "inh" | "free" | "cu" | "cproj" | "tr" | "ntr" | "host" => format!("{kind} {}", name(rest)),
            "dt" | "dp" | "da" => { let (of, count) = rest.split_once(':').unwrap(); format!("{kind} {}:{count}", name(of)) }
            // Whose arguments are others here.
            "opq" => return "opq".into(),
            // Each side numbers these in its own way.
            "clo" | "coc" | "cor" => return "clo".into(),
            "PT" | "PC" => format!("P {rest}"),
            _ => tag.clone(),
        };
        if kids.is_empty() { return head }
        let mut parts: Vec<String> = kids.iter().map(|k| self.shown(*k)).collect();
        if kind == "dyn" { parts[1..].sort() }
        format!("{head}({})", parts.join(", "))
    }
    pub fn meet(&mut self, k: char, d: DefId) -> u32 { if self.seen.insert((k, d)) { self.met.push((k, d)) } self.def(d) }
    pub fn mk(&mut self, tag: impl Into<String>, kids: Vec<u32>) -> u32 {
        let key = (tag.into(), kids);
        if let Some(&n) = self.terms.get(&key) { return n }
        let n = self.nodes.len() as u32 + 1;
        let mut s = format!("T {n} {}", key.0); for k in &key.1 { s.push_str(&format!(" {k}")) }
        self.line(s); self.nodes.push(key.clone()); self.terms.insert(key, n); n
    }
    pub fn in_binder<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (usize, R) { self.bind(f) }
    fn bind<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (usize, R) { self.binders.push(vec![]); let r = f(self); (self.binders.pop().unwrap().len(), r) }
    fn bound(&mut self, i: BoundVarIndexKind, v: ty::BoundVar) -> (usize, usize) {
        let BoundVarIndexKind::Bound(i) = i else { panic!("canonical variable") }; let d = i.as_usize();
        let Some(at) = self.binders.len().checked_sub(1 + d) else { return (d - self.binders.len() + 100, v.as_usize()) };
        let b = &mut self.binders[at]; let n = b.iter().position(|x| *x == v).unwrap_or_else(|| { b.push(v); b.len() - 1 }); (d, n)
    }
    pub fn region(&mut self, r: ty::Region<'tcx>) -> u32 {
        let tag = match r.kind() {
            ty::ReEarlyParam(p) => format!("rp {}", p.index), ty::ReStatic => "rs".into(), ty::ReVar(v) => format!("rv {}", v.as_u32()),
            ty::ReBound(i, b) => { let (d, n) = self.bound(i, b.var); format!("rb {d}:{n}") }
            ty::ReLateParam(p) => match p.kind { ty::LateParamRegionKind::Named(d) => { let (a, b) = (self.def(p.scope), self.def(d)); format!("rl {a}:{b}") } ty::LateParamRegionKind::Anon(n) | ty::LateParamRegionKind::NamedAnon(n, _) => format!("rl {}:#{n}", self.def(p.scope)), ty::LateParamRegionKind::ClosureEnv => format!("rl {}:env", self.def(p.scope)) },
            ty::ReErased => match &mut self.fresh { Some(n) => { *n += 1; format!("rv {}", 1_000_000 + *n) } None => "re".into() },
            _ => "re".into(),
        }; self.mk(tag, vec![])
    }
    pub fn args(&mut self, a: ty::GenericArgs<'tcx>) -> Vec<u32> { a.iter().map(|x| match x.kind() { GenericArgKind::Lifetime(r) => self.region(r), GenericArgKind::Type(t) => self.ty(t), GenericArgKind::Const(c) => self.konst(c) }).collect() }
    pub fn term(&mut self, t: ty::Term<'tcx>) -> u32 { match t.kind() { TermKind::Ty(t) => self.ty(t), TermKind::Const(c) => self.konst(c) } }
    pub fn alias(&mut self, a: ty::AliasTerm<'tcx>) -> u32 {
        // a type alias that rustc has not looked through yet
        if let rustc_type_ir::AliasTermKind::FreeTy { def_id } = a.kind { let t = self.tcx.type_of(def_id).instantiate(self.tcx, a.args).skip_norm_wip(); return self.ty(t) }
        use rustc_type_ir::AliasTermKind::*; let k = self.args(a.args);
        let (tag, ch, d) = match a.kind { ProjectionTy { def_id } => ("proj", 'p', def_id), InherentTy { def_id } => ("inh", 'x', def_id), OpaqueTy { def_id } => ("opq", 'o', def_id), FreeTy { def_id } => ("free", 'x', def_id),
            AnonConst { def_id } => ("cu", 'x', def_id), ProjectionConst { def_id } => ("cproj", 'p', def_id), FreeConst { def_id } => ("cu", 'x', def_id), InherentConstSelf { def_id } => ("cu", 'x', def_id), InherentConstImpl { def_id } => ("cu", 'x', def_id) };
        let d = self.meet(ch, d); self.mk(format!("{tag} {d}"), k)
    }
    pub fn ty(&mut self, t: Ty<'tcx>) -> u32 {
        let (tag, kids) = match *t.kind() {
            ty::Bool | ty::Char | ty::Int(_) | ty::Uint(_) | ty::Float(_) | ty::Str | ty::Never => (format!("p {t}"), vec![]),
            ty::Adt(d, a) => { let k = self.args(a); (format!("adt {}", self.meet('a', d.did())), k) }
            ty::Foreign(d) => (format!("foreign {}", self.def(d)), vec![]),
            ty::Array(t, c) => ("array".into(), vec![self.ty(t), self.konst(c)]), ty::Slice(t) => ("slice".into(), vec![self.ty(t)]),
            ty::Pat(t, p) => (format!("pat {}", format!("{p:?}").replace(char::is_whitespace, "")), vec![self.ty(t)]),
            ty::RawPtr(t, m) => (format!("ptr {}", m.is_mut() as u8), vec![self.ty(t)]), ty::Ref(r, t, m) => (format!("ref {}", m.is_mut() as u8), vec![self.region(r), self.ty(t)]),
            ty::FnDef(d, a) => { let (_, k) = self.bind(|s| s.args(a.skip_binder())); (format!("fnd {}", self.meet('f', d)), k) }
            ty::FnPtr(..) => { return self.sig(t.fn_sig(self.tcx)) }
            ty::UnsafeBinder(b) => { let (n, k) = self.bind(|s| s.ty(b.skip_binder())); (format!("ub {n}"), vec![k]) }
            ty::Dynamic(ps, r) => { let mut k = vec![self.region(r)]; for p in ps { k.push(self.existential(p)) } ("dyn".into(), k) }
            ty::Closure(d, a) => { let k = self.args(a); (format!("clo {}", self.def(d)), k) }
            ty::CoroutineClosure(d, a) => { let k = self.args(a); (format!("coc {}", self.meet('k', d)), k) }
            ty::Coroutine(d, a) => { let k = self.args(a); (format!("cor {}", self.meet('g', d)), k) }
            ty::CoroutineWitness(d, a) => { let k = self.args(a); (format!("cow {}", self.meet('g', d)), k) }
            ty::Tuple(ts) => ("tup".into(), ts.iter().map(|t| self.ty(t)).collect()),
            ty::Alias(_, a) => return self.alias(a.into()),
            ty::Param(p) => (format!("PT {}", p.index), vec![]),
            ty::Bound(i, b) => { let (d, n) = self.bound(i, b.var); (format!("tb {d}:{n}"), vec![]) }
            ty::Infer(ty::TyVar(v)) => (format!("V {}", v.as_u32()), vec![]), ty::Infer(ty::IntVar(v)) => (format!("VI {}", v.as_u32()), vec![]), ty::Infer(ty::FloatVar(v)) => (format!("VF {}", v.as_u32()), vec![]),
            _ => ("err".into(), vec![]),
        }; self.mk(tag, kids)
    }
    pub fn sig(&mut self, s: ty::PolyFnSig<'tcx>) -> u32 {
        let s2 = s.skip_binder(); let (n, k) = self.bind(|o| s2.inputs_and_output.iter().map(|t| o.ty(t)).collect::<Vec<_>>());
        self.mk(format!("fnp {},{},{}:{n}", s2.safety().is_safe() as u8, s2.c_variadic() as u8, s2.abi().as_str().replace(' ', "_")), k)
    }
    fn existential(&mut self, p: ty::PolyExistentialPredicate<'tcx>) -> u32 {
        let (n, (tag, k)) = self.bind(|s| match p.skip_binder() {
            ty::ExistentialPredicate::Trait(t) => { let k = s.args(t.args); (format!("dt {}", s.meet('t', t.def_id)), k) }
            ty::ExistentialPredicate::Projection(p) => { let mut k = s.args(p.args); k.push(s.term(p.term)); (format!("dp {}", s.meet('p', p.def_id)), k) }
            ty::ExistentialPredicate::AutoTrait(d) => (format!("da {}", s.meet('t', d)), vec![]),
        }); self.mk(format!("{tag}:{n}"), k)
    }
    pub fn konst(&mut self, c: ty::Const<'tcx>) -> u32 {
        // a constant that depends on nothing is its value
        let c = if let ty::ConstKind::Alias(..) = c.kind() && !c.has_param() && !c.has_infer() && !c.has_escaping_bound_vars() && !c.has_placeholders() {
            let infcx = rustc_infer::infer::TyCtxtInferExt::infer_ctxt(self.tcx).build(ty::TypingMode::non_body_analysis());
            rustc_trait_selection::traits::try_evaluate_const(&infcx, c, ty::ParamEnv::empty(), |v| Ok::<_, std::convert::Infallible>(v.skip_norm_wip())).unwrap_or(c) } else { c };
        let (tag, kids) = match c.kind() {
            ty::ConstKind::Param(p) => (format!("PC {}", p.index), vec![]), ty::ConstKind::Infer(ty::InferConst::Var(v)) => (format!("VC {}", v.as_u32()), vec![]),
            ty::ConstKind::Value(v) => { let t = self.ty(v.ty); let s = match v.valtree.try_to_leaf() { Some(l) => format!("{:x}/{}", l.to_bits_unchecked(), l.size().bytes()), None => format!("{:?}", v.valtree).replace(char::is_whitespace, "") }; (format!("cv {s}"), vec![t]) }
            ty::ConstKind::Alias(_, a) => return self.alias(a.into()), _ => ("cerr".into(), vec![]),
        }; self.mk(tag, kids)
    }
    pub fn trait_ref(&mut self, t: ty::TraitRef<'tcx>, neg: bool) -> u32 { let k = self.args(t.args); let d = self.meet('t', t.def_id); self.mk(format!("{} {d}", if neg { "ntr" } else { "tr" }), k) }
    pub fn pred(&mut self, p: ty::Predicate<'tcx>) -> u32 {
        use rustc_type_ir::{ClauseKind::*, PredicateKind::*};
        let (n, t) = self.bind(|s| match p.kind().skip_binder() {
            Clause(Trait(t)) => s.trait_ref(t.trait_ref, t.polarity == ty::ClausePolarity::Negative),
            Clause(Projection(p)) => { let k = vec![s.alias(p.projection_term), s.term(p.term)]; s.mk("pj", k) }
            NormalizesTo(p) => { let k = vec![s.alias(p.alias), s.term(p.term)]; s.mk("pj", k) }
            Clause(RegionOutlives(o)) => { let k = vec![s.region(o.0), s.region(o.1)]; s.mk("ro", k) } Clause(TypeOutlives(o)) => { let k = vec![s.ty(o.0), s.region(o.1)]; s.mk("to", k) }
            Clause(ConstArgHasType(c, t)) => { let k = vec![s.konst(c), s.ty(t)]; s.mk("cht", k) } Clause(WellFormed(t)) => { let k = vec![s.term(t)]; s.mk("wf", k) }
            Clause(ConstEvaluatable(_)) => s.mk("cev", vec![]), Clause(HostEffect(h)) => { let k = s.args(h.trait_ref.args); let d = s.def(h.trait_ref.def_id); s.mk(format!("host {d}"), k) } Clause(UnstableFeature(_)) => s.mk("unst", vec![]),
            DynCompatible(d) => { let d = s.meet('t', d); s.mk(format!("dync {d}"), vec![]) }
            Subtype(p) => { let k = vec![s.ty(p.a), s.ty(p.b)]; s.mk("sub", k) } Coerce(p) => { let k = vec![s.ty(p.a), s.ty(p.b)]; s.mk("coe", k) }
            ConstEquate(a, b) => { let k = vec![s.konst(a), s.konst(b)]; s.mk("ceq", k) } Ambiguous => s.mk("amb", vec![]),
        }); if n > 0 { self.mk(format!("for {n}"), vec![t]) } else { t }
    }
}
