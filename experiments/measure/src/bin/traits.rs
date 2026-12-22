//! `traits CRATE_DIR..`: how a set of crates uses traits and generics, by syntax alone, per 1000 code lines.
//! Same files and exclusions as `measure` (SPEC 13.1). Names are resolved per crate and by last segment only: a trait or
//! type is *local* if the crate defines one of that name. `PER=1` adds one line per crate.
use quote::ToTokens;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path as P, PathBuf};
use syn::{
    punctuated::Punctuated,
    visit::{self, Visit},
    *,
};

/// Traits of std that crates implement or name in bounds. Everything else that is not local counts as foreign.
const STD: &str = "Add AddAssign AsMut AsRef BitAnd BitAndAssign BitOr BitOrAssign BitXor BitXorAssign Borrow BorrowMut BufRead \
 Clone Copy Debug Default Deref DerefMut Display Div DivAssign DoubleEndedIterator Drop Eq Error ExactSizeIterator Extend \
 Fn FnMut FnOnce From FromIterator FromStr FusedIterator Future Hash Hasher BuildHasher Index IndexMut Into IntoIterator Iterator \
 LowerHex UpperHex Mul MulAssign Neg Not Ord PartialEq PartialOrd Pointer Any Read Rem RemAssign Seek Send Shl ShlAssign Shr ShrAssign Sized \
 Sub SubAssign Sum Product Sync Termination ToOwned ToString TryFrom TryInto Unpin UnwindSafe RefUnwindSafe Write Octal Binary Wake Step \
 ToSocketAddrs Pattern SliceIndex RangeBounds GlobalAlloc Allocator TrustedLen Ident FromResidual";
const OPS: &str = "Add AddAssign BitAnd BitAndAssign BitOr BitOrAssign BitXor BitXorAssign Div DivAssign Mul MulAssign Neg Not Rem \
 RemAssign Shl ShlAssign Shr ShrAssign Sub SubAssign Index IndexMut Deref DerefMut PartialEq PartialOrd";
/// Methods of std traits, split by what they need: iterator adapters and consumers, and the others.
const ITER: &str = "next map filter filter_map flat_map flatten collect fold for_each enumerate zip chain rev skip take skip_while take_while \
 any all find find_map position peekable sum product count last nth cloned copied inspect step_by cycle scan map_while max_by_key min_by_key \
 max_by min_by partition try_fold try_for_each unzip by_ref next_back rposition size_hint reduce fuse into_iter extend rfind";
const OTHER: &str = "clone into try_into to_owned to_string as_ref as_mut borrow borrow_mut eq ne cmp partial_cmp hash finish fmt deref deref_mut \
 write_str write_fmt write write_all flush read read_exact read_to_end read_to_string fill_buf consume poll drop source index \
 index_mut add sub mul div call type_id build_hasher write_u8 write_u32 write_u64 write_usize hash_one build_hasher seek add_assign lt le gt ge not neg";
/// Std traits' fns called by path, as `T::default()`.
const PATHF: &str = "default from try_from from_iter from_str hash fmt clone eq cmp partial_cmp drop next into";

fn set(s: &'static str) -> HashSet<&'static str> {
    s.split_whitespace().collect()
}
fn is_test(a: &[Attribute]) -> bool {
    a.iter().any(|a| { let t = a.to_token_stream().to_string(); t == "# [test]" || (t.starts_with("# [cfg") && t.contains("test")) })
}
fn attrs(i: &Item) -> &[Attribute] {
    match i { Item::Mod(m) => &m.attrs, Item::Fn(m) => &m.attrs, Item::Impl(m) => &m.attrs, Item::Use(m) => &m.attrs, Item::Macro(m) => &m.attrs, Item::Struct(m) => &m.attrs, _ => &[] }
}
fn strip(v: &mut Vec<Item>) {
    v.retain(|i| !is_test(attrs(i)));
    for i in v { if let Item::Mod(m) = i { if let Some((_, c)) = &mut m.content { strip(c) } } }
}
fn walk(p: &P, v: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(p) else { return };
    for e in d {
        let p = e.unwrap().path();
        let n = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_dir() {
            if !["unicode_tables", "tests", "benches", "examples", "target"].contains(&n.as_str()) { walk(&p, v) }
        } else if n.ends_with(".rs") && n != "tests.rs" { v.push(p) }
    }
}
fn code_lines(ts: proc_macro2::TokenStream, l: &mut HashSet<usize>) {
    use proc_macro2::TokenTree::*;
    let v: Vec<_> = ts.into_iter().collect();
    let mut i = 0;
    while i < v.len() {
        match &v[i] {
            Punct(p) if p.as_char() == '#' => {
                let j = if matches!(v.get(i + 1), Some(Punct(q)) if q.as_char() == '!') { i + 2 } else { i + 1 };
                if let Some(Group(g)) = v.get(j) { if g.stream().to_string().starts_with("doc =") { i = j + 1; continue; } }
                l.insert(p.span().start().line);
            }
            Group(g) => { l.insert(g.span_open().start().line); l.insert(g.span_close().start().line); code_lines(g.stream(), l); }
            t => { for x in t.span().start().line..=t.span().end().line { l.insert(x); } }
        }
        i += 1;
    }
}
fn lines(t: impl ToTokens) -> usize {
    let mut l = HashSet::new();
    code_lines(t.to_token_stream(), &mut l);
    l.len()
}
fn last(p: &Path) -> String {
    p.segments.last().unwrap().ident.to_string()
}
fn strip_refs(mut t: &Type) -> &Type {
    loop { match t { Type::Reference(r) => t = &r.elem, Type::Paren(r) => t = &r.elem, Type::Group(r) => t = &r.elem, _ => return t } }
}
fn single(t: &Type) -> Option<String> {
    if let Type::Path(p) = strip_refs(t) { if p.qself.is_none() && p.path.segments.len() == 1 { return Some(last(&p.path)); } }
    None
}

#[derive(Default)]
struct Tr { provided: HashSet<String>, methods: HashSet<String>, impls: u32, blanket: bool }
/// What the crate defines.
#[derive(Default)]
struct Names {
    traits: HashMap<String, Tr>,
    types: HashMap<String, (usize, HashMap<String, String>)>,
    inherent: HashSet<String>,
    trait_methods: HashSet<String>,
    /// Free fns and associated fns with own type parameters: call sites.
    generic_fns: HashMap<String, u32>,
    fns: HashMap<String, u32>,
}
impl<'a> Visit<'a> for Names {
    fn visit_item_trait(&mut self, t: &'a ItemTrait) {
        let mut r = Tr::default();
        for i in &t.items { if let TraitItem::Fn(f) = i {
            let n = f.sig.ident.to_string();
            self.trait_methods.insert(n.clone());
            if f.default.is_some() { r.provided.insert(n.clone()); }
            r.methods.insert(n);
        } }
        self.traits.insert(t.ident.to_string(), r);
        visit::visit_item_trait(self, t);
    }
    fn visit_item_struct(&mut self, s: &'a ItemStruct) {
        let ps: Vec<String> = s.generics.type_params().map(|p| p.ident.to_string()).collect();
        // Fields whose type is a parameter.
        let f = s.fields.iter().filter_map(|f| Some((f.ident.as_ref()?.to_string(), single(&f.ty).filter(|t| ps.contains(t))?))).collect();
        self.types.insert(s.ident.to_string(), (ps.len(), f));
    }
    fn visit_item_enum(&mut self, s: &'a ItemEnum) {
        self.types.insert(s.ident.to_string(), (s.generics.type_params().count(), HashMap::new()));
    }
    fn visit_item_impl(&mut self, m: &'a ItemImpl) {
        if m.trait_.is_none() { for i in &m.items { if let ImplItem::Fn(f) = i { self.inherent.insert(f.sig.ident.to_string()); } } }
        visit::visit_item_impl(self, m);
    }
    fn visit_signature(&mut self, s: &'a Signature) {
        *self.fns.entry(s.ident.to_string()).or_default() += 1;
        if generic_sig(s) { self.generic_fns.insert(s.ident.to_string(), 0); }
        visit::visit_signature(self, s);
    }
}
fn has_impl(t: &Type) -> bool {
    struct V(bool);
    impl<'a> Visit<'a> for V { fn visit_type_impl_trait(&mut self, _: &'a TypeImplTrait) { self.0 = true; } }
    let mut v = V(false);
    v.visit_type(t);
    v.0
}
fn generic_sig(s: &Signature) -> bool {
    s.generics.type_params().next().is_some() || s.inputs.iter().any(|a| matches!(a, FnArg::Typed(t) if has_impl(&t.ty)))
}

#[derive(Default)]
struct C {
    c: BTreeMap<String, u64>,
    d: BTreeMap<&'static str, Vec<u32>>,
    n: Names,
    /// Type parameters in scope, with whether they are bounded by a `Fn` trait.
    scope: Vec<HashSet<String>>,
    /// Parameters of the fn whose type is a type parameter or `impl Trait`, after references.
    opaque: Vec<HashSet<String>>,
    /// Fields of `Self` whose type is a type parameter.
    fields: Vec<HashSet<String>>,
    infn: u32,
    /// Distinct argument lists without parameters, per local generic type.
    inst: HashMap<String, HashSet<String>>,
}
impl C {
    fn i(&mut self, k: &str) { self.a(k, 1) }
    fn a(&mut self, k: &str, n: usize) { *self.c.entry(k.to_string()).or_default() += n as u64 }
    fn p(&mut self, k: &'static str, v: usize) { self.d.entry(k).or_default().push(v as u32) }
    fn param(&self, n: &str) -> bool { self.scope.iter().any(|s| s.contains(n)) }
    fn origin(&self, n: &str) -> &'static str {
        if self.n.traits.contains_key(n) { "local" } else if set(STD).contains(n) { "std" } else { "foreign" }
    }
    fn bounds<'x>(&mut self, bs: impl Iterator<Item = &'x TypeParamBound>, at: &str) -> usize {
        let mut n = 0;
        for b in bs { if let TypeParamBound::Trait(t) = b {
            n += 1;
            let l = last(&t.path);
            self.i("bound");
            self.i(&format!("bound_at_{at}"));
            if matches!(t.modifier, TraitBoundModifier::Maybe(_)) { self.i("bound_kind_?Sized"); continue; }
            let k = match l.as_str() { "Fn" | "FnMut" | "FnOnce" => "fn", "Send" | "Sync" | "Unpin" | "Sized" => "marker", _ => self.origin(&l) };
            self.i(&format!("bound_kind_{k}"));
            if k == "std" { self.i(&format!("boundstd {l}")); }
        } }
        n
    }
    fn generics(&mut self, g: &Generics, k: &'static str) {
        let ps: Vec<&TypeParam> = g.type_params().collect();
        self.scope.push(ps.iter().map(|p| p.ident.to_string()).collect());
        if g.const_params().next().is_some() { self.i(&format!("{k}_const_generic")); }
        if ps.is_empty() { if g.lifetimes().next().is_some() { self.i(&format!("{k}_lifetime_only")); } }
        else {
            self.i(&format!("{k}_type_params"));
            self.p(match k { "fn" => "params_per_generic_fn", "impl" => "params_per_generic_impl", _ => "params_per_generic_type" }, ps.len());
        }
        let mut n: HashMap<String, usize> = HashMap::new();
        for p in &ps { *n.entry(p.ident.to_string()).or_default() += self.bounds(p.bounds.iter(), "param"); }
        if let Some(w) = &g.where_clause {
            let mut any = false;
            for p in &w.predicates { if let WherePredicate::Type(t) = p {
                any = true;
                self.i("where_predicate");
                let c = self.bounds(t.bounds.iter(), "where");
                match single(&t.bounded_ty) { Some(s) if n.contains_key(&s) => *n.get_mut(&s).unwrap() += c, _ => self.i("where_on_other_type") }
            } }
            if any { self.i(&format!("{k}_with_where")); }
        }
        for v in n.values() { self.p(match k { "fn" => "bounds_per_fn_param", "impl" => "bounds_per_impl_param", _ => "bounds_per_type_param" }, *v); }
    }
    fn func(&mut self, s: &Signature, b: Option<&Block>, place: &'static str) {
        let Some(b) = b else { return };
        self.i("fn");
        self.i(&format!("fn_{place}"));
        let l = lines(b);
        self.p(match place { "trait_impl" => "body_lines_trait_impl", "inherent" => "body_lines_inherent", "provided" => "body_lines_provided", _ => "body_lines_free" }, l);
        let own = s.generics.type_params().next().is_some();
        let imp = s.inputs.iter().any(|a| matches!(a, FnArg::Typed(t) if has_impl(&t.ty)));
        if own { self.i(&format!("fn_own_params_{place}")); }
        if imp { self.i("fn_impl_arg"); }
        if own || imp { self.i("fn_generic"); }
        let outer = self.scope.iter().rev().any(|s| !s.is_empty()) || place == "provided";
        if own || imp || outer { self.i("fn_instantiated"); self.a("lines_instantiated", lines(s) + l - 1); }
        self.a("lines_fn", lines(s) + l - 1);
        if matches!(&s.output, ReturnType::Type(_, t) if has_impl(t)) { self.i("fn_impl_result"); }
        if s.asyncness.is_some() { self.i("fn_async"); }
        if let ReturnType::Type(_, t) = &s.output {
            self.i(&match &**t { Type::Path(p) if ["Option", "Result", "Self", "bool"].contains(&last(&p.path).as_str()) => format!("result {}", last(&p.path)), Type::Reference(_) => "result &".to_string(), _ => "result other".to_string() });
        }
    }
    fn body(&mut self, s: &Signature, f: impl FnOnce(&mut Self)) {
        self.generics(&s.generics, "fn");
        let mut o = HashSet::new();
        for a in &s.inputs { if let FnArg::Typed(t) = a { if let Pat::Ident(p) = &*t.pat {
            let ty = strip_refs(&t.ty);
            if matches!(ty, Type::ImplTrait(_)) || single(ty).is_some_and(|n| self.param(&n)) { o.insert(p.ident.to_string()); }
        } } }
        self.opaque.push(o);
        self.infn += 1;
        f(self);
        self.infn -= 1;
        self.opaque.pop();
        self.scope.pop();
    }
    fn mac(&mut self, m: &Macro) {
        if let Ok(a) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for e in &a { self.visit_expr(unsafe { std::mem::transmute::<&Expr, &'static Expr>(e) }) }
        }
    }
    fn derives(&mut self, a: &[Attribute]) {
        let mut n = 0;
        for a in a { if a.path().is_ident("derive") {
            if let Ok(v) = a.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated) {
                for p in v { n += 1; self.i("derive"); self.i(&format!("derive {}", last(&p))); }
            }
        } }
        if n > 0 { self.i("type_with_derive"); }
    }
}
/// Primitive for certain, by syntax.
fn surely_prim(e: &Expr) -> bool {
    match e {
        Expr::Lit(l) => !matches!(l.lit, Lit::Str(_) | Lit::ByteStr(_)),
        Expr::Paren(p) => surely_prim(&p.expr),
        Expr::Cast(_) => true,
        Expr::Unary(u) => matches!(u.op, UnOp::Neg(_) | UnOp::Not(_)) && surely_prim(&u.expr),
        Expr::Binary(b) => surely_prim(&b.left) || surely_prim(&b.right),
        Expr::MethodCall(m) => ["len", "is_empty", "count", "is_some", "is_none", "is_ok"].contains(&m.method.to_string().as_str()),
        Expr::Path(p) => p.path.segments.len() == 2 && ["MAX", "MIN", "BITS"].contains(&last(&p.path).as_str()),
        _ => false,
    }
}
impl<'a> Visit<'a> for C {
    fn visit_attribute(&mut self, _: &'a Attribute) {}
    fn visit_item_struct(&mut self, s: &'a ItemStruct) {
        self.i("struct"); self.derives(&s.attrs); self.generics(&s.generics, "struct");
        visit::visit_item_struct(self, s); self.scope.pop();
    }
    fn visit_item_enum(&mut self, s: &'a ItemEnum) {
        self.i("enum"); self.derives(&s.attrs); self.generics(&s.generics, "enum");
        visit::visit_item_enum(self, s); self.scope.pop();
    }
    fn visit_item_trait(&mut self, t: &'a ItemTrait) {
        self.i("trait");
        self.generics(&t.generics, "trait");
        let sup = self.bounds(t.supertraits.iter(), "supertrait");
        self.p("supertraits_per_trait", sup);
        if t.items.is_empty() { self.i("trait_empty"); }
        let mut n = [0; 4];
        for i in &t.items { match i {
            TraitItem::Fn(f) => {
                n[f.default.is_some() as usize] += 1;
                let r = match f.sig.inputs.first() { Some(FnArg::Receiver(r)) => if r.reference.is_none() { "self" } else if r.mutability.is_some() { "&mut self" } else { "&self" }, _ => "none" };
                self.i(&format!("trait_receiver {r}"));
                self.func(&f.sig, f.default.as_ref(), "provided");
                self.body(&f.sig, |s| visit::visit_trait_item_fn(s, f));
            }
            TraitItem::Type(a) => { n[2] += 1; self.bounds(a.bounds.iter(), "assoc_type"); if !a.generics.params.is_empty() { self.i("gat"); } }
            TraitItem::Const(_) => n[3] += 1,
            _ => {}
        } }
        self.a("trait_required", n[0]); self.a("trait_provided", n[1]); self.a("trait_assoc_type", n[2]); self.a("trait_assoc_const", n[3]);
        self.p("methods_per_trait", n[0] + n[1]);
        if n[1] > 0 { self.i("trait_with_provided"); }
        if n[2] > 0 { self.i("trait_with_assoc_type"); }
        if n[3] > 0 { self.i("trait_with_assoc_const"); }
        self.scope.pop();
    }
    fn visit_item_impl(&mut self, m: &'a ItemImpl) {
        let ps: HashSet<String> = m.generics.type_params().map(|p| p.ident.to_string()).collect();
        let me = strip_refs(&m.self_ty);
        let place = if m.trait_.is_some() { "trait_impl" } else { "inherent" };
        self.i(place);
        if !ps.is_empty() { self.i(&format!("{place}_generic")); }
        let head = match &*m.self_ty { Type::Path(p) => {
            let l = last(&p.path);
            if ps.contains(&l) { "blanket" } else if self.n.types.contains_key(&l) || l == "Self" { "local type" }
            else if ["bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"].contains(&l.as_str()) { "primitive" } else { "foreign type" }
        } Type::Reference(_) => "reference", Type::Tuple(_) => "tuple", Type::Array(_) | Type::Slice(_) => "array or slice", _ => "other" };
        if let Some((_, t, _)) = &m.trait_ {
            self.i(&format!("impl_for {head}"));
            let l = last(t);
            let o = self.origin(&l);
            self.i(&format!("impl_of_{o}"));
            if set(OPS).contains(l.as_str()) { self.i("impl_of_operator"); }
            if o == "std" { self.i(&format!("implstd {l}")); }
            let args = matches!(&t.segments.last().unwrap().arguments, PathArguments::AngleBracketed(_));
            if args { self.i(&format!("impl_of_{o}_with_args")); }
            let mut names = HashSet::new();
            let (mut fns, mut tys, mut cs) = (0, 0, 0);
            for i in &m.items { match i { ImplItem::Fn(f) => { fns += 1; names.insert(f.sig.ident.to_string()); } ImplItem::Type(_) => tys += 1, ImplItem::Const(_) => cs += 1, _ => {} } }
            self.a("impl_assoc_type", tys); self.a("impl_assoc_const", cs); self.p("fns_per_trait_impl", fns);
            if o == "local" {
                let t = self.n.traits.get_mut(&l).unwrap();
                t.impls += 1;
                if head == "blanket" { t.blanket = true; }
                let (p, over) = (t.provided.len(), t.provided.intersection(&names).count());
                self.a("provided_seen_by_impls", p); self.a("provided_overridden", over);
            }
        } else { self.p("fns_per_inherent_impl", m.items.len()); }
        self.generics(&m.generics, "impl");
        let f = single(me).and_then(|t| self.n.types.get(&t)).map(|t| t.1.keys().cloned().collect()).unwrap_or_default();
        self.fields.push(f);
        for i in &m.items { if let ImplItem::Fn(f) = i {
            self.func(&f.sig, Some(&f.block), place);
            self.body(&f.sig, |s| visit::visit_impl_item_fn(s, f));
        } else { self.visit_impl_item(i) } }
        self.visit_type(&m.self_ty);
        self.fields.pop();
        self.scope.pop();
    }
    fn visit_item_fn(&mut self, f: &'a ItemFn) {
        self.func(&f.sig, Some(&f.block), "free");
        self.body(&f.sig, |s| visit::visit_item_fn(s, f));
    }
    fn visit_type(&mut self, t: &'a Type) {
        match t {
            Type::TraitObject(_) => self.i("dyn"),
            Type::ImplTrait(b) => { self.i("impl_trait"); self.bounds(b.bounds.iter(), "impl_trait"); }
            Type::Path(p) => {
                let s = p.path.segments.last().unwrap();
                if matches!(&s.arguments, PathArguments::AngleBracketed(a) if a.args.iter().any(|a| matches!(a, GenericArgument::Type(_)))) {
                    self.i("type_with_type_args");
                    self.i(&format!("tyargs {}", s.ident));
                }
                if p.qself.is_some() || (p.path.segments.len() == 2 && (p.path.segments[0].ident == "Self" || self.param(&p.path.segments[0].ident.to_string()))) { self.i("projection"); }
                if let (PathArguments::AngleBracketed(a), Some((1.., _))) = (&s.arguments, self.n.types.get(&s.ident.to_string())) {
                    let mut ok = true;
                    struct V<'b>(&'b C, &'b mut bool);
                    impl<'a, 'b> Visit<'a> for V<'b> { fn visit_path(&mut self, p: &'a Path) {
                        let f = p.segments[0].ident.to_string();
                        if f == "Self" || f == "_" || self.0.param(&f) { *self.1 = false; }
                        visit::visit_path(self, p);
                    } fn visit_type_infer(&mut self, _: &'a TypeInfer) { *self.1 = false; } }
                    V(self, &mut ok).visit_angle_bracketed_generic_arguments(a);
                    let args: Vec<String> = a.args.iter().filter(|a| matches!(a, GenericArgument::Type(_))).map(|a| a.to_token_stream().to_string()).collect();
                    if ok && !args.is_empty() { self.inst.entry(s.ident.to_string()).or_default().insert(args.join(",")); }
                }
            }
            _ => {}
        }
        visit::visit_type(self, t);
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        if self.infn == 0 { return visit::visit_expr(self, e); }
        self.i("exprs");
        match e {
            Expr::Closure(_) => self.i("closure"),
            Expr::Macro(m) => { self.i("macro"); self.mac(&m.mac) }
            Expr::Await(_) => self.i("await"),
            Expr::Binary(b) => {
                use BinOp::*;
                let k = match b.op { And(_) | Or(_) => "", Eq(_) | Lt(_) | Le(_) | Ne(_) | Ge(_) | Gt(_) => "cmp", _ => "arith" };
                if !k.is_empty() { let p = surely_prim(&b.left) || surely_prim(&b.right); self.i(&format!("op_{k}_{}", if p { "surely_prim" } else { "unknown" })); }
            }
            Expr::Index(x) => self.i(if matches!(&*x.index, Expr::Range(_)) { "index_range" } else { "index" }),
            Expr::Try(_) => self.i("try"),
            Expr::MethodCall(m) => {
                let n = m.method.to_string();
                self.i("mcall");
                let (t, h) = (self.n.trait_methods.contains(&n), self.n.inherent.contains(&n));
                let it = set(ITER).contains(n.as_str());
                let ot = set(OTHER).contains(n.as_str());
                let k = match (t, h) {
                    (true, false) => if it || ot { "local trait or std trait" } else { "local trait" },
                    (true, true) => "local trait or inherent",
                    (false, true) => if it || ot { "inherent or std trait" } else { "local inherent" },
                    _ => if it { "std iterator" } else if ot { "std other trait" } else { "foreign, taken as inherent" },
                };
                self.i(&format!("mcall {k}"));
                if n == "clone" { self.i("mcall_clone"); }
                let mut r = &*m.receiver;
                while let Expr::Reference(ExprReference { expr, .. }) | Expr::Paren(ExprParen { expr, .. }) | Expr::Unary(ExprUnary { expr, .. }) = r { r = expr; }
                let gen = match r {
                    Expr::Path(p) if p.path.segments.len() == 1 => { let n = last(&p.path); self.opaque.last().is_some_and(|o| o.contains(&n)) }
                    Expr::Field(f) => matches!((&*f.base, &f.member), (Expr::Path(p), Member::Named(n)) if p.path.is_ident("self") && self.fields.last().is_some_and(|f| f.contains(&n.to_string()))),
                    _ => false,
                };
                if gen { self.i("mcall_on_type_param"); }
                if m.turbofish.is_some() { self.i("turbofish"); }
                if let Some(c) = self.n.generic_fns.get_mut(&n) { *c += 1; }
            }
            Expr::Call(c) => { if let Expr::Path(p) = &*c.func {
                let n = last(&p.path);
                if !n.chars().next().unwrap().is_uppercase() {
                    self.i("fcall");
                    let segs = &p.path.segments;
                    let owner = (segs.len() > 1).then(|| segs[segs.len() - 2].ident.to_string());
                    let k = if p.qself.is_some() { "qualified" } else { match &owner {
                        Some(o) if self.param(o) => "on type param",
                        Some(o) if self.n.traits.contains_key(o) => "Trait::m",
                        Some(o) if set(STD).contains(o.as_str()) => "Trait::m",
                        Some(o) if o.chars().next().unwrap().is_uppercase() => if set(PATHF).contains(n.as_str()) { "Type::std trait fn" } else if self.n.trait_methods.contains(&n) && !self.n.inherent.contains(&n) { "Type::local trait fn" } else { "Type::inherent" },
                        _ => "free fn",
                    } };
                    self.i(&format!("fcall {k}"));
                    if matches!(segs.last().unwrap().arguments, PathArguments::AngleBracketed(_)) { self.i("turbofish"); }
                    if let Some(c) = self.n.generic_fns.get_mut(&n) { *c += 1; }
                }
            } }
            _ => {}
        }
        visit::visit_expr(self, e);
    }
    fn visit_stmt_macro(&mut self, m: &'a StmtMacro) { self.i("macro"); self.mac(&m.mac); }
}

fn main() { std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap() }
fn run() {
    let per = std::env::var("PER").is_ok();
    let mut t = C::default();
    let mut top: Vec<(u32, String)> = vec![];
    for d in std::env::args().skip(1) {
        let mut f = vec![];
        walk(&P::new(&d).join("src"), &mut f);
        let before = t.c.clone();
        let mut asts = vec![];
        for p in f {
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            let Ok(mut a) = parse_file(&src) else { t.i("parse_fail"); continue };
            if src.contains("@generated") { continue }
            strip(&mut a.items);
            if a.items.is_empty() { continue }
            t.a("code_lines", lines(&a));
            asts.push(a);
        }
        t.n = Names::default();
        t.inst.clear();
        for a in &asts { t.n.visit_file(a); }
        for a in &asts { t.visit_file(a); }
        let krate = d.rsplit('/').next().unwrap().to_string();
        let tr: Vec<(u32, bool, usize, String)> = t.n.traits.iter().map(|(n, t)| (t.impls, t.blanket, t.methods.len(), n.clone())).collect();
        for (n, b, m, name) in tr {
            t.p("impls_per_local_trait", n as usize);
            if m > 0 { t.p("impls_per_local_trait_with_methods", n as usize); }
            if b { t.i("trait_with_blanket_impl"); }
            top.push((n, format!("{krate}::{name}")));
        }
        // Names that are unique in the crate, so that calls are of this fn.
        let g: Vec<u32> = t.n.generic_fns.iter().filter(|(n, _)| t.n.fns[*n] == 1).map(|(_, c)| *c).collect();
        for c in g { t.p("call_sites_per_generic_fn", c as usize); }
        let g: Vec<usize> = t.n.types.iter().filter(|(_, x)| x.0 > 0).map(|(n, _)| t.inst.get(n).map_or(0, |s| s.len())).collect();
        for c in g { t.p("closed_argument_lists_per_generic_type", c); }
        if per {
            let g = |k: &str| (t.c.get(k).copied().unwrap_or(0) - before.get(k).copied().unwrap_or(0)) as f64;
            let kl = g("code_lines") / 1000.0;
            println!("{krate:34} kloc {kl:6.1} | per kloc: trait {:4.1} trait_impl {:5.1} (local {:4.1}) inherent {:4.1} derive {:5.1} | fn generic {:4.1}% instantiated {:4.1}% | impl generic {:4.1}% | dyn {:4.1} impl Trait {:4.1} closure {:5.1}",
                g("trait") / kl, g("trait_impl") / kl, g("impl_of_local") / kl, g("inherent") / kl, g("derive") / kl, 100.0 * g("fn_generic") / g("fn"), 100.0 * g("fn_instantiated") / g("fn"),
                100.0 * (g("trait_impl_generic") + g("inherent_generic")) / (g("trait_impl") + g("inherent")), g("dyn") / kl, g("impl_trait") / kl, g("closure") / kl);
        }
    }
    let kl = t.c["code_lines"] as f64 / 1000.0;
    let mut rest: Vec<(&String, &u64)> = t.c.iter().filter(|(k, _)| !["derive ", "implstd ", "boundstd ", "tyargs "].iter().any(|p| k.starts_with(p))).collect();
    rest.sort();
    for (k, v) in rest { println!("{k:34} {v:8} per_kloc {:.2}", *v as f64 / kl); }
    for p in ["derive ", "implstd ", "boundstd ", "tyargs "] {
        let mut v: Vec<(&str, u64)> = t.c.iter().filter_map(|(k, v)| Some((k.strip_prefix(p)?, *v))).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("{p}: {}", v.iter().take(28).map(|(k, n)| format!("{k} {:.2}", *n as f64 / kl)).collect::<Vec<_>>().join(", "));
    }
    for (k, v) in &mut t.d {
        v.sort();
        let n = v.len();
        let q = |p: f64| v[((n - 1) as f64 * p) as usize];
        let m = v.iter().map(|&x| x as f64).sum::<f64>() / n as f64;
        let zero = v.iter().filter(|x| **x == 0).count() * 100 / n;
        println!("{k:40} n={n:6} mean={m:.2} zero={zero}% p25={} p50={} p75={} p90={} p95={} p99={} max={}", q(0.25), q(0.5), q(0.75), q(0.9), q(0.95), q(0.99), v[n - 1]);
    }
    top.sort();
    println!("most implemented: {}", top.iter().rev().take(12).map(|(n, s)| format!("{s} {n}")).collect::<Vec<_>>().join(", "));
}
