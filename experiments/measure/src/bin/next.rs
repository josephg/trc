//! `next CRATE_DIR..`: which features that derust lacks stand in the way of real code, by syntax alone.
//! Same files and exclusions as `measure` (SPEC 13.1). Every fn, file and crate gets the set of missing features its own text
//! needs; it counts as *free* once all of them exist. What a fn calls does not count against it. Macros are not expanded.
//! `STD=DIR` is the `library` directory of rust-src (names of std's methods are read from it; required).
//! `PLAN=a,b/c,d` prints the free shares after each step of a plan. `PER=1` lists crates, `LIST=1` every fn with what it needs. `SELF=1`: the directories are std itself.
//! The features are named in `F`; what derust accepts was checked with one small program per feature (docs/research/next-features.md).
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path as P, PathBuf};
use syn::{punctuated::Punctuated, visit::{self, Visit}, *};

macro_rules! features { ($($id:ident $name:literal $text:literal,)*) => {
    #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[derive(Clone, Copy)] enum K { $($id),* }
    const F: &[(&str, &str)] = &[$(($name, $text)),*];
} }
features! {
    Core "core" "std: Option, Result, cmp, mem, ptr, slice, str, num, ..",
    Iter "iter" "std: iterators",
    Alloc "alloc" "std: Vec, String, Box, Rc, vec!",
    Cell "cell" "std: Cell, RefCell",
    Fmt "fmt" "std: formatting, Error; logging macros",
    Coll "coll" "std: hash and B-tree collections, VecDeque",
    Sync "sync" "std: Arc, atomics, locks, threads",
    Os "os" "std: io, fs, net, time, env, path, ffi",
    Simd "simd" "std: arch, simd",
    Ext "crates" "names of other crates",
    Mod "files" "`mod x;`",
    Try "try" "`?`",
    ForIter "for" "`for` over anything but a range",
    Range "range" "ranges as values",
    Float "float" "f32, f64",
    I128 "i128" "i128, u128",
    LetElse "letelse" "`let .. else`",
    LetChain "chains" "`let` chains, `if let` guards",
    ItemInFn "fnitems" "items and `use` in fns",
    ConstGen "constgen" "const generics",
    Pats "patterns" "patterns: slice, string, half-open and exclusive range, `(.., x)`",
    Destr "destr" "assignment to patterns, `_ = x`",
    Dyn "dyn" "`dyn Trait`",
    ImplArg "implarg" "`impl Trait` as argument",
    ImplRet "implret" "`impl Trait` elsewhere",
    Async "async" "async, await",
    Union "union" "unions",
    Ffi "ffi" "`extern` fns with a body, statics, `...`",
    Asm "asm" "asm!",
    ConstFn "constfn" "`const fn`",
    Cfg "cfg" "`cfg`, `cfg_attr`",
    Derive "derive" "derive of Debug, PartialEq, Hash, Default, ..",
    Proc "procmacro" "derives and attributes from crates",
    Attr "attrs" "other built-in attributes; attributes in odd places",
    OpTrait "ops" "impls of operator traits, Deref, Index, PartialEq",
    ImplClone "implclone" "hand-written Clone, Copy",
    Auto "auto" "Send, Sync, Unpin, Sized as names",
    GenDef "gendefault" "defaults of type parameters (types)",
    Unsized "unsized" "`?Sized`",
    Gat "gat" "generic associated types",
    AssocBound "assocbound" "bounds on associated types in place (`I<A: B>`)",
    Alias "alias" "generic type aliases",
    Infer "infer" "`_` as a type of `let` or cast",
    Lex "lex" "raw and C strings, `r#x`",
    Block "blocks" "labelled and const blocks",
    Builtin "builtins" "include!, env!, thread_local! and the like",
    Unstable "unstable" "unstable syntax",
}
type Set = u64;
const FORMAT: &str = "format write writeln print println eprint eprintln format_args dbg";
const LOG: &str = "trace debug info warn error log event span bail ensure anyhow";
const PLAIN: &str = "stringify concat line column file module_path cfg compile_error matches assert assert_eq assert_ne debug_assert debug_assert_eq debug_assert_ne panic unreachable todo unimplemented";
const BUILTIN: &str = "env option_env include include_str include_bytes thread_local addr_of addr_of_mut ready pin is_x86_feature_detected is_aarch64_feature_detected cfg_select offset_of const_format_args assert_matches";
const OK_ATTR: &str = "allow warn deny forbid expect inline cold must_use repr doc derive macro_use macro_export test";
const BUILTIN_ATTR: &str = "non_exhaustive track_caller target_feature no_mangle link link_name link_section export_name deprecated default path global_allocator automatically_derived no_std feature recursion_limit type_length_limit no_implicit_prelude ignore should_panic instruction_set used windows_subsystem crate_name crate_type proc_macro proc_macro_derive proc_macro_attribute unsafe no_link panic_handler debugger_visualizer collapse_debuginfo";
const HAS_METHOD: &str = "len as_bytes wrapping_add wrapping_sub wrapping_mul wrapping_neg is_null add read write clone";
/// Methods that hand out iterators, though std defines them on slices and strings.
const ITERATING: &str = "iter iter_mut into_iter chars bytes char_indices lines split splitn rsplit split_whitespace windows chunks chunks_exact drain by_ref keys values values_mut";
/// Names that core also has for something rarer.
const MEANT: &[(K, &str)] = &[(K::Alloc, "push pop to_string to_owned to_vec push_str extend_from_slice into_boxed_slice join concat repeat sort sort_by sort_by_key"),
    (K::Fmt, "field write_str write_fmt debug_struct finish finish_non_exhaustive"), (K::Coll, "entry contains_key or_insert or_insert_with or_default push_back push_front pop_front pop_back"), (K::Sync, "lock")];
fn is(l: &str, n: &str) -> bool { l.split(' ').any(|x| x == n) }
fn bit(k: K) -> Set { 1 << k as u32 }

#[derive(Clone, Copy)] enum Cl { Std(K), Ext, Own, Op, Clo, Auto, Fine }
/// The part of std a path belongs to: `v` starts behind `std`.
fn std_class(v: &[String]) -> Cl {
    let last = v.last().map_or("", |s| s);
    if is("Send Sync Unpin Sized", last) { return Cl::Auto }
    if is("Clone Copy", last) { return Cl::Clo }
    if is("Drop Fn FnMut FnOnce", last) || last == "size_of" { return Cl::Fine }
    if is("Add Sub Mul Div Rem Neg Not BitAnd BitOr BitXor Shl Shr AddAssign SubAssign MulAssign DivAssign RemAssign BitAndAssign BitOrAssign BitXorAssign ShlAssign ShrAssign Index IndexMut Deref DerefMut PartialEq Eq PartialOrd Ord", last) { return Cl::Op }
    Cl::Std(match v.first().map_or("", |s| s) {
        "iter" => K::Iter, "vec" | "string" | "boxed" | "rc" | "alloc" => K::Alloc, "borrow" => if last == "Borrow" || last == "BorrowMut" { K::Core } else { K::Alloc },
        "cell" => K::Cell, "fmt" | "error" => K::Fmt, "collections" => K::Coll, "sync" | "thread" => K::Sync,
        "io" | "fs" | "net" | "time" | "process" | "env" | "path" | "ffi" | "os" => K::Os, "future" | "task" | "pin" => K::Async, "arch" | "simd" => K::Simd,
        "f32" | "f64" => K::Float, _ => K::Core })
}
fn prelude(n: &str) -> Option<Cl> {
    Some(match n {
        "Option" | "Some" | "None" | "Result" | "Ok" | "Err" | "Into" | "From" | "TryFrom" | "TryInto" | "AsRef" | "AsMut" | "Default" | "drop" => Cl::Std(K::Core),
        "Iterator" | "IntoIterator" | "Extend" | "DoubleEndedIterator" | "ExactSizeIterator" | "FromIterator" => Cl::Std(K::Iter),
        "String" | "Vec" | "Box" | "ToString" | "ToOwned" => Cl::Std(K::Alloc),
        "PartialEq" | "Eq" | "PartialOrd" | "Ord" => Cl::Op,
        "Send" | "Sync" | "Unpin" | "Sized" => Cl::Auto,
        _ => return None })
}
/// Names that come from std although the file does not say so: through `use super::*`, `use crate::..`.
fn by_glob(v: &[String]) -> Option<Cl> {
    if v.len() > 1 && is("fmt mem ptr cmp iter slice str io hash", &v[0]) { return Some(std_class(v)) }
    let m = match v[0].as_str() { "Arc" | "Mutex" | "RwLock" | "AtomicUsize" | "AtomicBool" | "AtomicU64" => "sync", "Rc" => "rc", "Cow" => "borrow", "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "VecDeque" => "collections", "Cell" | "RefCell" => "cell",
        "Formatter" | "Display" | "Debug" => "fmt", "Ordering" | "PhantomData" | "NonNull" | "Hash" | "Hasher" | "MaybeUninit" => "mem", "Duration" | "Instant" => "time", "Path" | "PathBuf" => "path", "Pin" | "Future" | "Poll" | "Context" => "task", _ => return None };
    Some(std_class(&[m.into(), "x".into()]))
}
/// What a file imports, by the name it gets.
type Names = HashMap<String, Cl>;
fn imports(t: &UseTree, pre: &mut Vec<String>, deps: &HashSet<String>, own: &HashSet<String>, out: &mut Names, f: &mut Vec<Cl>) {
    let mut put = |v: &[String], name: Option<String>| {
        let c = classify(v, deps, own, &Names::new());
        f.push(c);
        if let Some(n) = name { out.insert(n, c); }
    };
    match t {
        UseTree::Path(p) => { pre.push(p.ident.to_string()); imports(&p.tree, pre, deps, own, out, f); pre.pop(); }
        UseTree::Group(g) => for t in &g.items { imports(t, pre, deps, own, out, f) },
        UseTree::Name(n) => { let n = n.ident.to_string(); if n == "self" { put(pre, pre.last().cloned()) } else { pre.push(n.clone()); put(pre, Some(n)); pre.pop(); } }
        UseTree::Rename(r) => { let n = r.ident.to_string(); if n != "self" { pre.push(n.clone()) } put(pre, Some(r.rename.to_string())); if n != "self" { pre.pop(); } }
        UseTree::Glob(_) => { pre.push("*".into()); put(pre, None); pre.pop(); }
    }
}
fn classify(v: &[String], deps: &HashSet<String>, own: &HashSet<String>, names: &Names) -> Cl {
    let a = v[0].as_str();
    if let Some(c) = names.get(a) { return if v.len() > 1 { match c { Cl::Std(_) => std_class_from(*c, v), c => *c } } else { *c } }
    if is("std core alloc", a) && v.len() > 1 { return std_class(&v[1..]) }
    if own.contains(a) || is("crate self super Self", a) { return Cl::Own }
    if deps.contains(a) && v.len() > 1 { return Cl::Ext }
    prelude(a).unwrap_or(Cl::Own)
}
/// `fmt::Display`, `ptr::null`: the module was imported.
fn std_class_from(c: Cl, v: &[String]) -> Cl {
    match std_class(&["".into(), v[v.len() - 1].clone()]) { Cl::Std(_) => c, x => x }
}

#[derive(Default)] struct Total { uses: BTreeMap<u32, u64>, fns: Vec<Unit>, files: Vec<Unit>, crates: Vec<Unit>, lines: u64, failed: Vec<String>, odd: BTreeMap<String, u64>, std: BTreeMap<String, u64> }
struct Unit { set: Set, lines: u32, krate: u32, std: Vec<String> }

struct V<'a> {
    set: Set, uses: BTreeMap<u32, u64>, names: &'a Names, deps: &'a HashSet<String>, own: &'a HashSet<String>, macros: &'a HashSet<String>, items: &'a HashSet<String>, methods: &'a HashSet<String>,
    std: &'a HashMap<String, K>, arg: bool, head: bool, let_ty: bool, odd: &'a mut BTreeMap<String, u64>, used: &'a mut BTreeMap<String, u64>, skip_fns: bool, std_self: bool, mine: Vec<String>,
}
impl V<'_> {
    fn f(&mut self, k: K) { self.set |= bit(k); *self.uses.entry(k as u32).or_default() += 1 }
    fn class(&mut self, c: Cl) {
        if self.std_self && matches!(c, Cl::Std(_) | Cl::Op | Cl::Clo | Cl::Auto) { return }
        match c { Cl::Std(k) => self.f(k), Cl::Ext => self.f(K::Ext), Cl::Op => self.f(K::Core), Cl::Auto => self.f(K::Auto), _ => {} }
    }
    fn path(&mut self, p: &Path) {
        let v: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        if v.len() == 1 && is("f32 f64", &v[0]) || v[0] == "f32" || v[0] == "f64" { self.f(K::Float) }
        if is("i128 u128", &v[0]) { self.f(K::I128) }
        let c = if p.leading_colon.is_some() && !is("std core alloc", &v[0]) { Cl::Ext } else { classify(&v, self.deps, self.own, self.names) };
        // An alias of a crate for std's `Result` needs it all the same, and `X::default()`, `X::from(..)` are methods of std's traits.
        let c = match c { Cl::Own if is("Result Option", &v[v.len() - 1]) || v.len() > 1 && is("default from try_from from_str from_iter", &v[v.len() - 1]) => Cl::Std(K::Core),
            Cl::Own if !self.own.contains(&v[0]) && !self.names.contains_key(&v[0]) && !self.items.contains(&v[0]) => by_glob(&v).unwrap_or(c), c => c };
        if let Cl::Std(k) = c { let l = &v[v.len() - 1]; let n = if is("default from try_from from_str from_iter", l) { format!("::{l}") } else { v[v.len().saturating_sub(2)..].join("::") }; self.mine.push(n.clone()); *self.used.entry(format!("{} {n}", F[k as usize].0)).or_default() += 1 }
        self.class(c)
    }
    fn attrs(&mut self, a: &[Attribute], odd_place: bool) {
        for a in a {
            let p = a.path(); let v: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect(); let n = v[0].as_str();
            if n == "cfg" || n == "cfg_attr" { self.f(K::Cfg); if n == "cfg_attr" && a.to_token_stream().to_string().contains("derive") { self.f(K::Proc) } }
            else if n == "derive" {
                let _ = a.parse_nested_meta(|m| { let n = m.path.segments.last().unwrap().ident.to_string();
                    if is("Clone Copy", &n) {} else if is("Debug PartialEq Eq PartialOrd Ord Hash Default", &n) && m.path.segments.len() == 1 { self.f(K::Derive); if n == "Debug" { self.class(Cl::Std(K::Fmt)) } }
                    else { self.f(K::Proc) } Ok(()) });
            } else if n == "doc" {} else if is(OK_ATTR, n) || is("rustfmt clippy", n) { if odd_place || is("rustfmt clippy", n) { self.f(K::Attr) } }
            else if is(BUILTIN_ATTR, n) || self.std_self { self.f(K::Attr) }
            else { self.f(K::Proc); *self.odd.entry(format!("#[{}]", v.join("::"))).or_default() += 1 }
        }
    }
    fn mac(&mut self, m: &Macro) {
        let v: Vec<String> = m.path.segments.iter().map(|s| s.ident.to_string()).collect(); let n = v.last().unwrap().as_str();
        lex(m.tokens.clone(), &mut |k| self.f(k));
        if self.macros.contains(n) && !(v.len() > 1 && self.deps.contains(&v[0])) {}
        else if is(FORMAT, n) { self.class(Cl::Std(K::Fmt)); if n == "format" { self.class(Cl::Std(K::Alloc)) } if is("print println eprint eprintln dbg", n) { self.class(Cl::Std(K::Os)) } }
        else if n == "vec" { self.class(Cl::Std(K::Alloc)) }
        else if is("asm global_asm naked_asm", n) { self.f(K::Asm) }
        else if is(PLAIN, n) { }
        else if is(BUILTIN, n) { self.f(K::Builtin) }
        else if is(LOG, n) { self.f(K::Ext); self.f(K::Fmt) }
        else { self.f(K::Ext); *self.odd.entry(format!("{n}!")).or_default() += 1 }
        if let Ok(a) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) { for e in &a { self.visit_expr(e) } }
    }
    fn bound(&mut self, b: &TypeParamBound) {
        match b { TypeParamBound::Trait(t) if matches!(t.modifier, TraitBoundModifier::Maybe(_)) => self.f(K::Unsized), b => visit::visit_type_param_bound(self, b) }
    }
    fn strip_pat(&mut self, e: &Expr) { if matches!(e, Expr::Tuple(_) | Expr::Array(_) | Expr::Struct(_) | Expr::Call(_) | Expr::Infer(_)) { self.f(K::Destr) } }
    fn sig(&mut self, s: &Signature) {
        if s.constness.is_some() { self.f(K::ConstFn) }
        if s.asyncness.is_some() { self.f(K::Async) }
        if s.abi.is_some() || s.variadic.is_some() { self.f(K::Ffi) }
        self.visit_generics(&s.generics);
        self.arg = true; for i in &s.inputs { self.visit_fn_arg(i) } self.arg = false;
        self.visit_return_type(&s.output);
    }
}
/// Literals that derust's lexer does not take. syn drops the difference, so the tokens decide.
fn lex(ts: TokenStream, f: &mut dyn FnMut(K)) {
    for t in ts { match t {
        TokenTree::Group(g) => lex(g.stream(), f),
        TokenTree::Literal(l) => { let s = l.to_string(); if s.starts_with('r') || s.starts_with("br") || s.starts_with('c') { f(K::Lex) }
            else if s.as_bytes()[0].is_ascii_digit() && !s.starts_with("0x") { if s.contains('.') || s.contains("f32") || s.contains("f64") || (s.contains(['e', 'E']) && !s.contains("size")) { f(K::Float) } if s.ends_with("128") { f(K::I128) } } }
        TokenTree::Ident(i) => if i.to_string().starts_with("r#") { f(K::Lex) }, _ => {} } }
}
impl<'a> Visit<'a> for V<'_> {
    fn visit_attribute(&mut self, _: &'a Attribute) {}
    fn visit_path(&mut self, p: &'a Path) { self.path(p); visit::visit_path(self, p) }
    fn visit_macro(&mut self, m: &'a Macro) { self.mac(m) }
    fn visit_type(&mut self, t: &'a Type) {
        match t { Type::TraitObject(_) => self.f(K::Dyn), Type::ImplTrait(_) => self.f(if self.arg { K::ImplArg } else { K::ImplRet }),
            Type::Infer(_) if self.let_ty => self.f(K::Infer), Type::Verbatim(_) => self.f(K::Unstable), Type::BareFn(b) if b.variadic.is_some() => self.f(K::Ffi), _ => {} }
        self.let_ty = false; visit::visit_type(self, t)
    }
    fn visit_type_param_bound(&mut self, b: &'a TypeParamBound) { if let TypeParamBound::Verbatim(_) = b { self.f(K::Unstable) } self.bound(b) }
    fn visit_generic_param(&mut self, g: &'a GenericParam) {
        match g { GenericParam::Const(_) => self.f(K::ConstGen), GenericParam::Type(t) if t.default.is_some() => self.f(K::GenDef), _ => {} }
        visit::visit_generic_param(self, g)
    }
    fn visit_generic_argument(&mut self, g: &'a GenericArgument) {
        match g { GenericArgument::Const(_) | GenericArgument::AssocConst(_) => self.f(K::ConstGen), GenericArgument::Constraint(_) => self.f(K::AssocBound), GenericArgument::AssocType(a) if a.generics.is_some() => self.f(K::Gat), _ => {} }
        visit::visit_generic_argument(self, g)
    }
    fn visit_pat(&mut self, p: &'a Pat) {
        match p {
            Pat::Slice(_) | Pat::Const(_) => self.f(K::Pats),
            Pat::Lit(l) if matches!(l.lit, Lit::Str(_) | Lit::ByteStr(_) | Lit::CStr(_)) => self.f(K::Pats),
            Pat::Range(r) if r.start.is_none() || r.end.is_none() || matches!(r.limits, RangeLimits::HalfOpen(_)) => self.f(K::Pats),
            Pat::Tuple(t) if t.elems.iter().rev().skip(1).any(|p| matches!(p, Pat::Rest(_))) => self.f(K::Pats),
            Pat::TupleStruct(t) if t.elems.iter().rev().skip(1).any(|p| matches!(p, Pat::Rest(_))) => self.f(K::Pats),
            Pat::Verbatim(_) => self.f(K::Unstable), _ => {} }
        visit::visit_pat(self, p)
    }
    fn visit_local(&mut self, l: &'a Local) {
        self.attrs(&l.attrs, true);
        if let Some(i) = &l.init { if i.diverge.is_some() { self.f(K::LetElse) } }
        if let Pat::Type(t) = &l.pat { self.let_ty = matches!(*t.ty, Type::Infer(_)); }
        visit::visit_local(self, l); self.let_ty = false
    }
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if let Stmt::Item(i) = s { if !matches!(i, Item::Macro(_)) { self.f(K::ItemInFn) } if let Item::Use(u) = i { self.use_(u) } }
        visit::visit_stmt(self, s)
    }
    fn visit_item_use(&mut self, _: &'a ItemUse) {}
    fn visit_item_fn(&mut self, f: &'a ItemFn) { if self.skip_fns { return } self.attrs(&f.attrs, false); self.sig(&f.sig); self.visit_block(&f.block) }
    fn visit_impl_item_fn(&mut self, f: &'a ImplItemFn) { if self.skip_fns { return } self.attrs(&f.attrs, false); self.sig(&f.sig); self.visit_block(&f.block) }
    fn visit_trait_item_fn(&mut self, f: &'a TraitItemFn) { if self.skip_fns && f.default.is_some() { return } self.attrs(&f.attrs, false); self.sig(&f.sig); if let Some(b) = &f.default { self.visit_block(b) } }
    fn visit_foreign_item(&mut self, f: &'a ForeignItem) { match f { ForeignItem::Fn(f) if f.sig.variadic.is_none() => {} _ => self.f(K::Ffi) } visit::visit_foreign_item(self, f) }
    fn visit_item(&mut self, i: &'a Item) {
        match i {
            Item::Union(x) => { self.f(K::Union); self.attrs(&x.attrs, false) }
            Item::Struct(x) => { self.attrs(&x.attrs, false); for f in &x.fields { self.attrs(&f.attrs, false) } }
            Item::Enum(x) => { self.attrs(&x.attrs, false); for v in &x.variants { self.attrs(&v.attrs, false); for f in &v.fields { self.attrs(&f.attrs, false) } } }
            Item::Impl(x) => { self.attrs(&x.attrs, false); if let Some((not, p, _)) = &x.trait_ {
                let v: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
                if not.is_some() { self.f(K::Unstable) }
                match classify(&v, self.deps, self.own, self.names) { Cl::Op => self.f(K::OpTrait), Cl::Clo => self.f(K::ImplClone), Cl::Own if is("Clone Copy", &v[0]) => self.f(K::ImplClone), _ => {} } } }
            Item::Trait(x) => { self.attrs(&x.attrs, false); for i in &x.items { if let TraitItem::Type(t) = i { if !t.generics.params.is_empty() { self.f(K::Gat) } if t.default.is_some() { self.f(K::Unstable) } } } }
            Item::Const(x) => self.attrs(&x.attrs, false), Item::Static(x) => self.attrs(&x.attrs, false),
            Item::Type(x) => { self.attrs(&x.attrs, false); if x.generics.type_params().next().is_some() { self.f(K::Alias) } }
            Item::Mod(x) => self.attrs(&x.attrs, false), Item::ForeignMod(x) => self.attrs(&x.attrs, false), Item::Use(x) => self.attrs(&x.attrs, false),
            Item::Macro(x) => { self.attrs(&x.attrs, false); if x.ident.is_some() { return } }
            Item::ExternCrate(_) => self.f(K::Ext), Item::TraitAlias(_) | Item::Verbatim(_) => self.f(K::Unstable), _ => {} }
        visit::visit_item(self, i)
    }
    fn visit_item_impl(&mut self, x: &'a ItemImpl) {
        for i in &x.items { match i { ImplItem::Type(t) if !t.generics.params.is_empty() => self.f(K::Gat), ImplItem::Verbatim(_) => self.f(K::Unstable), ImplItem::Const(c) => self.attrs(&c.attrs, false), _ => {} } }
        visit::visit_item_impl(self, x)
    }
    fn visit_arm(&mut self, a: &'a Arm) { self.attrs(&a.attrs, true); if let Some((_, g)) = &a.guard { if has_let(g) { self.f(K::LetChain) } } visit::visit_arm(self, a) }
    fn visit_expr_if(&mut self, i: &'a ExprIf) { if !matches!(*i.cond, Expr::Let(_)) && has_let(&i.cond) { self.f(K::LetChain) } visit::visit_expr_if(self, i) }
    fn visit_expr_while(&mut self, i: &'a ExprWhile) { if !matches!(*i.cond, Expr::Let(_)) && has_let(&i.cond) { self.f(K::LetChain) } visit::visit_expr_while(self, i) }
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Try(_) => { self.f(K::Try); self.class(Cl::Std(K::Core)) }
            Expr::ForLoop(l) => { let mut h = &*l.expr; while let Expr::Paren(p) = h { h = &p.expr }
                if matches!(h, Expr::Range(r) if r.start.is_some() && r.end.is_some()) { self.head = true } else { self.f(K::ForIter); self.class(Cl::Std(K::Iter)) }
                self.visit_pat(&l.pat);
                if self.head { self.head = false; if let Expr::Range(r) = h { for x in [&r.start, &r.end].into_iter().flatten() { self.visit_expr(x) } } } else { self.visit_expr(&l.expr) }
                self.visit_block(&l.body); return }
            Expr::Index(i) => if let Expr::Range(r) = &*i.index { self.visit_expr(&i.expr); for x in [&r.start, &r.end].into_iter().flatten() { self.visit_expr(x) } return },
            Expr::Range(_) => { self.f(K::Range); self.class(Cl::Std(K::Core)) }
            Expr::Async(_) | Expr::Await(_) => self.f(K::Async),
            Expr::Assign(a) => self.strip_pat(&a.left),
            Expr::Block(b) if b.label.is_some() => self.f(K::Block), Expr::Const(_) => self.f(K::Block),
            Expr::Cast(c) => self.let_ty = matches!(*c.ty, Type::Infer(_)),
            Expr::Closure(c) if c.asyncness.is_some() => self.f(K::Async),
            Expr::Yield(_) | Expr::TryBlock(_) | Expr::Verbatim(_) => self.f(K::Unstable),
            Expr::MethodCall(m) => { let n = m.method.to_string();
                if !self.methods.contains(&n) && !is(HAS_METHOD, &n) { match self.std.get(&n) {
                    Some(k) => { let k = if is(ITERATING, &n) || (is("map filter flatten take zip max min unzip", &n) && matches!(&*m.receiver, Expr::MethodCall(r) if self.std.get(&r.method.to_string()).is_some_and(|k| matches!(k, K::Iter)) || is(ITERATING, &r.method.to_string()))) { K::Iter } else { *k };
                        *self.used.entry(format!("{} .{n}", F[k as usize].0)).or_default() += 1; self.mine.push(format!(".{n}")); self.class(Cl::Std(k)) }
                    None => { self.f(K::Ext); *self.odd.entry(format!(".{n}()")).or_default() += 1 } } } }
            _ => {} }
        visit::visit_expr(self, e)
    }
}
impl V<'_> {
    fn use_(&mut self, u: &ItemUse) { let mut v = vec![]; imports(&u.tree, &mut vec![], self.deps, self.own, &mut Names::new(), &mut v); if u.leading_colon.is_some() { self.f(K::Ext) } for c in v { self.class(c) } }
}
fn has_let(e: &Expr) -> bool { match e { Expr::Let(_) => true, Expr::Binary(b) => has_let(&b.left) || has_let(&b.right), Expr::Paren(p) => has_let(&p.expr), _ => false } }

fn attrs(i: &Item) -> &[Attribute] { match i { Item::Mod(m) => &m.attrs, Item::Fn(m) => &m.attrs, Item::Impl(m) => &m.attrs, Item::Use(m) => &m.attrs, Item::Macro(m) => &m.attrs, Item::Struct(m) => &m.attrs, _ => &[] } }
fn is_test(a: &[Attribute]) -> bool { a.iter().any(|a| { let t = a.to_token_stream().to_string(); t == "# [test]" || (t.starts_with("# [cfg") && t.contains("test")) }) }
fn strip(v: &mut Vec<Item>) { v.retain(|i| !is_test(attrs(i))); for i in v { if let Item::Mod(m) = i { if let Some((_, c)) = &mut m.content { strip(c) } } } }
fn walk(p: &P, v: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(p) else { return }; let mut d: Vec<_> = d.map(|e| e.unwrap().path()).collect(); d.sort();
    for p in d { let n = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_dir() { if !["unicode_tables", "tests", "benches", "examples", "target"].contains(&n.as_str()) { walk(&p, v) } } else if n.ends_with(".rs") && n != "tests.rs" { v.push(p) } }
}
/// Code lines: those with at least one token that is not a comment.
fn lines(ts: TokenStream, l: &mut HashSet<usize>) {
    let v: Vec<_> = ts.into_iter().collect(); let mut i = 0;
    while i < v.len() {
        if matches!(&v[i], TokenTree::Punct(p) if p.as_char() == '#') {
            let j = i + 1 + matches!(v.get(i + 1), Some(TokenTree::Punct(q)) if q.as_char() == '!') as usize;
            if let Some(TokenTree::Group(g)) = v.get(j) { if g.stream().to_string().starts_with("doc =") { i = j + 1; continue } }
        }
        match &v[i] {
            TokenTree::Group(g) => { if g.delimiter() != Delimiter::None { l.insert(g.span_open().start().line); l.insert(g.span_close().start().line); } lines(g.stream(), l) }
            t => for x in t.span().start().line..=t.span().end().line { l.insert(x); } }
        i += 1;
    }
}
fn n_lines(t: impl ToTokens) -> u32 { let mut l = HashSet::new(); lines(t.to_token_stream(), &mut l); l.len() as u32 }

/// Names that a crate defines: methods, macros, everything else.
#[derive(Default)] struct Own { methods: HashSet<String>, macros: HashSet<String>, items: HashSet<String> }
impl<'a> Visit<'a> for Own {
    fn visit_signature(&mut self, s: &'a Signature) { if matches!(s.inputs.first(), Some(FnArg::Receiver(_))) { self.methods.insert(s.ident.to_string()); } visit::visit_signature(self, s) }
    fn visit_item_macro(&mut self, m: &'a ItemMacro) { if let Some(n) = &m.ident { self.macros.insert(n.to_string()); } }
}
fn own_names(items: &[Item], out: &mut HashSet<String>) {
    for i in items { let n = match i { Item::Struct(x) => &x.ident, Item::Enum(x) => &x.ident, Item::Union(x) => &x.ident, Item::Trait(x) => &x.ident, Item::Type(x) => &x.ident, Item::Mod(x) => &x.ident, Item::Fn(x) => &x.sig.ident, Item::Const(x) => &x.ident, _ => continue }; out.insert(n.to_string()); }
}
fn all_names(items: &[Item], out: &mut HashSet<String>) { own_names(items, out); for i in items { if let Item::Mod(m) = i { if let Some((_, c)) = &m.content { all_names(c, out) } } } }
/// std's methods and the least demanding part of std that has one of that name.
fn std_methods(d: &str) -> HashMap<String, K> {
    let mut m: HashMap<String, K> = HashMap::new(); let order = [K::Core, K::Iter, K::Alloc, K::Cell, K::Fmt, K::Coll, K::Sync, K::Async, K::Os, K::Float];
    let rank = |k: K| order.iter().position(|x| *x as u32 == k as u32).unwrap();
    for c in ["core", "alloc", "std"] { let root = P::new(d).join(c).join("src"); let mut v = vec![]; walk(&root, &mut v);
        for p in v { let s = std::fs::read_to_string(&p).unwrap(); let r = p.strip_prefix(&root).unwrap().to_str().unwrap().trim_end_matches(".rs").to_string(); let top = r.split('/').next().unwrap();
            if is("sys os backtrace rt panicking intrinsics", top) { continue }
            let k = if r.contains("num/f") || is("f16 f32 f64 f128", top) { K::Float } else { match std_class(&[top.to_string(), "x".into()]) { Cl::Std(k) => k, _ => K::Core } };
            let k = if matches!(k, K::Simd) { continue } else { k };
            for l in s.lines() { let l = l.trim_start(); if l.starts_with("//") { continue }
                let Some(i) = l.find("fn ") else { continue }; if !(l.starts_with("pub ") || l.starts_with("fn ") || l.starts_with("unsafe fn") || l.starts_with("const fn")) { continue }
                let n: String = l[i + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect(); if n.is_empty() { continue }
                let e = m.entry(n).or_insert(k); if rank(k) < rank(*e) { *e = k } } } }
    for (k, l) in MEANT { for n in l.split(' ') { m.insert(n.into(), *k); } }
    m
}
fn deps(d: &str) -> HashSet<String> {
    let mut o = HashSet::new(); let mut in_deps = false;
    for l in std::fs::read_to_string(P::new(d).join("Cargo.toml")).unwrap_or_default().lines() { let l = l.trim();
        if l.starts_with('[') { let h = l.trim_matches(|c| c == '[' || c == ']'); in_deps = h.ends_with("dependencies") && !h.contains("dev-");
            if let Some(i) = h.find("dependencies.") { if !h.contains("dev-") { o.insert(h[i + 13..].trim_matches('"').replace('-', "_")); } } }
        else if in_deps { if let Some((n, _)) = l.split_once('=') { let n = n.trim().trim_matches('"'); o.insert(n.split('.').next().unwrap().replace('-', "_")); } } }
    o
}
/// Syntax newer than syn, rewritten to something it reads; every change counts as `unstable`.
fn older(s: &str) -> (String, u64) {
    let (mut o, mut n) = (s.to_string(), 0);
    for (a, b) in [("const impl", "impl"), ("const unsafe impl", "unsafe impl"), ("[const] ", ""), ("impl const ", "impl "), ("impl<const>", "impl"), ("const trait ", "trait "), ("const unsafe trait ", "unsafe trait "), ("> const ", "> "), ("const auto trait", "trait"), ("auto trait ", "trait "), ("default fn ", "fn "), ("default unsafe fn ", "unsafe fn "), ("default const ", "const "), ("impl(self) ", ""), ("impl(crate) ", ""), ("impl(in crate::", "(in crate::"), ("final fn ", "fn "), ("final unsafe fn", "unsafe fn"), ("final const ", "const "), ("+ const ", "+ "), ("const move |", "move |"), ("const |", "|"), ("for const ", "for ")] {
        n += o.matches(a).count() as u64; o = o.replace(a, b);
    }
    (o, n)
}

fn pct(a: f64, b: f64) -> f64 { if b == 0.0 { 0.0 } else { 100.0 * a / b } }
fn free(v: &[Unit], have: Set) -> f64 { pct(v.iter().filter(|u| u.set & !have == 0).count() as f64, v.len() as f64) }
fn free_lines(v: &[Unit], have: Set) -> f64 { pct(v.iter().filter(|u| u.set & !have == 0).map(|u| u.lines as f64).sum(), v.iter().map(|u| u.lines as f64).sum()) }
fn main() { std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap() }
fn run() {
    let (std_self, sample) = (std::env::var("SELF").is_ok(), std::env::var("LIST").is_ok()); let std = std_methods(&std::env::var("STD").expect("STD=.../rust/library")); let mut t = Total::default(); let mut names_of = vec![];
    for (ci, d) in std::env::args().skip(1).enumerate() {
        names_of.push(P::new(&d).file_name().unwrap().to_str().unwrap().to_string());
        let mut files = vec![]; walk(&P::new(&d).join("src"), &mut files); let deps = deps(&d); let mut own = Own::default(); let mut parsed = vec![]; let mut crate_set = 0; let mut crate_lines = 0;
        for p in files {
            let Ok(mut s) = std::fs::read_to_string(&p) else { continue }; if s.contains("@generated") { continue } let mut n = 0; if std_self { (s, n) = older(&s) }
            let mut a = match parse_file(&s) { Ok(a) => a, Err(e) => { t.failed.push(format!("{} {}: {e}", p.display(), e.span().start().line)); continue } };
            strip(&mut a.items); if a.items.is_empty() { continue } own.visit_file(&a); all_names(&a.items, &mut own.items); parsed.push((a, n, p.display().to_string())); }
        if std::env::var("SELF").is_ok() { own.methods.clear() }
        for (a, n, file) in &parsed {
            let mut on = HashSet::new(); own_names(&a.items, &mut on); let mut names = Names::new(); let mut fset: Set = 0; let mut fv = vec![]; if *n > 0 { *t.uses.entry(K::Unstable as u32).or_default() += n; fset |= bit(K::Unstable) }
            fn uses<'x>(v: &'x [Item], o: &mut Vec<&'x ItemUse>) { for i in v { match i { Item::Use(u) => o.push(u), Item::Mod(m) => if let Some((_, c)) = &m.content { uses(c, o) }, _ => {} } } }
            let mut us = vec![]; uses(&a.items, &mut us); for u in us { imports(&u.tree, &mut vec![], &deps, &on, &mut names, &mut fv); }
            macro_rules! v { ($s:expr) => { V { set: 0, uses: BTreeMap::new(), names: &names, deps: &deps, own: &on, macros: &own.macros, items: &own.items, methods: &own.methods, std: &std, arg: false, head: false, let_ty: false, odd: &mut t.odd, used: &mut t.std, skip_fns: $s, std_self, mine: vec![] } } }
            macro_rules! done { ($v:ident) => {{ let (s, u) = ($v.set, $v.uses); fset |= s; for (k, n) in u { *t.uses.entry(k).or_default() += n } s }} }
            { let mut x = v!(true); x.attrs(&a.attrs, false); for c in fv { x.class(c) } done!(x); }
            { let mut x = v!(true); lex(a.to_token_stream(), &mut |k| if matches!(k, K::Lex) { x.f(k) }); done!(x); }
            let mut st: Vec<&Item> = a.items.iter().collect();
            while let Some(i) = st.pop() {
                let unit = |t: &mut Total, set: Set, l: u32, mut std: Vec<String>, at: usize| { if sample { println!("fn {file}:{at} {}", (0..F.len()).filter(|i| set >> i & 1 == 1).map(|i| F[i].0).collect::<Vec<_>>().join("+")) } std.sort(); std.dedup(); t.fns.push(Unit { set, lines: l, krate: ci as u32, std }) };
                match i {
                    Item::Mod(m) => { if let Some((_, c)) = &m.content { st.extend(c.iter()); let mut x = v!(true); x.attrs(&m.attrs, false); done!(x); } else { let mut x = v!(true); x.f(K::Mod); x.attrs(&m.attrs, false); done!(x); } }
                    Item::Fn(f) => { let mut x = v!(false); x.visit_item_fn(f); lex(f.block.to_token_stream(), &mut |k| if matches!(k, K::Lex | K::Float | K::I128) { x.f(k) }); let m = std::mem::take(&mut x.mine); let s = done!(x); unit(&mut t, s, n_lines(f), m, f.sig.ident.span().start().line) }
                    Item::Impl(m) => { let mut x = v!(true); x.visit_item(i); let h = done!(x);
                        for f in &m.items { if let ImplItem::Fn(f) = f { let mut x = v!(false); x.visit_impl_item_fn(f); lex(f.block.to_token_stream(), &mut |k| if matches!(k, K::Lex | K::Float | K::I128) { x.f(k) }); let m = std::mem::take(&mut x.mine); let s = done!(x) | h; unit(&mut t, s, n_lines(f), m, f.sig.ident.span().start().line) } } }
                    Item::Trait(m) => { let mut x = v!(true); x.visit_item(i); let h = done!(x);
                        for f in &m.items { if let TraitItem::Fn(f) = f { if f.default.is_some() { let mut x = v!(false); x.visit_trait_item_fn(f); let m = std::mem::take(&mut x.mine); let s = done!(x) | h; unit(&mut t, s, n_lines(f), m, f.sig.ident.span().start().line) } } } }
                    i => { let mut x = v!(true); x.visit_item(i); done!(x); } }
            }
            let l = n_lines(a); t.lines += l as u64; crate_lines += l; crate_set |= fset; t.files.push(Unit { set: fset, lines: l, krate: ci as u32, std: vec![] });
        }
        t.crates.push(Unit { set: crate_set, lines: crate_lines, krate: ci as u32, std: vec![] });
    }
    let kl = t.lines as f64 / 1000.0; let all: Set = (1 << F.len()) - 1;
    println!("{} crates, {} files, {} fns, {} code lines, {} files not parsed", t.crates.len(), t.files.len(), t.fns.len(), t.lines, t.failed.len());
    for f in &t.failed { println!("  not parsed: {f}") }
    println!("free today: fns {:.1}%, lines in fns {:.1}%, files {:.1}%, crates {:.1}%", free(&t.fns, 0), free_lines(&t.fns, 0), free(&t.files, 0), free(&t.crates, 0));
    let mean = t.crates.iter().map(|u| u.set.count_ones() as f64).sum::<f64>() / t.crates.len() as f64;
    println!("missing features per crate: mean {mean:.1}, least {}; per fn: mean {:.2}", t.crates.iter().map(|u| u.set.count_ones()).min().unwrap(), t.fns.iter().map(|u| u.set.count_ones() as f64).sum::<f64>() / t.fns.len() as f64);
    println!("\n{:12}{:>9}{:>8}{:>8}{:>8} | only blocker of | lost without it\n{:12}{:>9}{:>8}{:>8}{:>8} |{:>8}{:>8} |{:>8}{:>8}", "feature", "per kLOC", "% fns", "% files", "% crat.", "", "", "", "", "", "% fns", "% files", "% fns", "% files");
    let share = |v: &[Unit], b: Set| pct(v.iter().filter(|u| u.set & b != 0).count() as f64, v.len() as f64);
    let mut o: Vec<usize> = (0..F.len()).collect(); o.sort_by(|a, b| share(&t.fns, 1 << b).total_cmp(&share(&t.fns, 1 << a)));
    for i in o { let b = 1u64 << i;
        println!("{:12}{:9.2}{:8.2}{:8.1}{:8.0} |{:8.2}{:8.2} |{:8.2}{:8.2}  {}", F[i].0, *t.uses.get(&(i as u32)).unwrap_or(&0) as f64 / kl, share(&t.fns, b), share(&t.files, b), share(&t.crates, b),
            free(&t.fns, b) - free(&t.fns, 0), free(&t.files, b) - free(&t.files, 0), 100.0 - free(&t.fns, all & !b), 100.0 - free(&t.files, all & !b), F[i].1); }
    println!("\ngreedy, by fns: next the feature that frees most (ties: the one most fns use)\n{:28}{:>7}{:>7}{:>7}{:>7}", "", "% fns", "%lines", "%files", "%crat.");
    let mut have: Set = 0;
    while have != all {
        let i = (0..F.len()).filter(|i| have >> i & 1 == 0).max_by(|a, b| (free(&t.fns, have | 1 << a), share(&t.fns, 1 << a)).partial_cmp(&(free(&t.fns, have | 1 << b), share(&t.fns, 1 << b))).unwrap()).unwrap();
        have |= 1 << i; println!("{:28}{:7.1}{:7.1}{:7.1}{:7.1}", F[i].0, free(&t.fns, have), free_lines(&t.fns, have), free(&t.files, have), free(&t.crates, have));
    }
    if let Ok(p) = std::env::var("PLAN") {
        println!("\nplan: free after each step; fns per crate as minimum / median over crates\n{:7}{:>7}{:>7}{:>7}{:>7}  fns per crate", "", "% fns", "%lines", "%files", "%crat."); let mut have = 0;
        for (n, s) in p.split('/').enumerate() {
            for f in s.split(',').filter(|f| !f.is_empty()) { have |= 1u64 << F.iter().position(|x| x.0 == f).unwrap_or_else(|| panic!("no feature {f}")) }
            let mut c: Vec<f64> = (0..t.crates.len()).map(|c| { let v: Vec<_> = t.fns.iter().filter(|u| u.krate == c as u32).collect(); pct(v.iter().filter(|u| u.set & !have == 0).count() as f64, v.len() as f64) }).collect(); c.sort_by(f64::total_cmp);
            println!("{:<7}{:7.1}{:7.1}{:7.1}{:7.1}  {:.0} / {:.0}  +{s}", n + 1, free(&t.fns, have), free_lines(&t.fns, have), free(&t.files, have), free(&t.crates, have), c[0], c[c.len() / 2]);
        }
        println!("still missing per crate: {}", t.crates.iter().map(|u| (0..F.len()).filter(|i| u.set & !have >> i & 1 == 1).map(|i| F[i].0).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" | "));
    }
    if std::env::var("PER").is_ok() { println!(); for u in &t.crates { println!("{:32} {:7} lines, needs {:2}, does without: {}", names_of[u.krate as usize], u.lines, u.set.count_ones(), (0..F.len()).filter(|i| u.set >> i & 1 == 0).map(|i| F[i].0).collect::<Vec<_>>().join(" ")) } }
    // How far a small std would go: fns whose names of std are all among the N that most fns use. Other features are left aside.
    let mut count: HashMap<&str, u32> = HashMap::new(); for u in &t.fns { for n in &u.std { *count.entry(n).or_default() += 1 } }
    let mut order: Vec<_> = count.iter().map(|(n, c)| (std::cmp::Reverse(*c), *n)).collect(); order.sort(); let at: HashMap<&str, usize> = order.iter().enumerate().map(|(i, x)| (x.1, i)).collect();
    let need: Vec<(usize, u32)> = t.fns.iter().map(|u| (u.std.iter().map(|n| at[n.as_str()] + 1).max().unwrap_or(0), u.krate)).collect(); let using = need.iter().filter(|x| x.0 > 0).count();
    println!("\n{} names of std, {using} fns use some. With the N names that most fns use, this share of those fns has all it needs from std:", order.len());
    for n in [25, 50, 100, 200, 400, 800, 1600, 3200] { println!("  {n:5}  {:5.1}%  crates that need no more: {}", pct(need.iter().filter(|x| x.0 > 0 && x.0 <= n).count() as f64, using as f64), (0..t.crates.len()).filter(|c| need.iter().all(|x| x.1 != *c as u32 || x.0 <= n)).count()) }
    println!("  distinct names per crate: {}", { let mut v: Vec<usize> = (0..t.crates.len()).map(|c| t.fns.iter().filter(|u| u.krate == c as u32).flat_map(|u| &u.std).collect::<HashSet<_>>().len()).collect(); v.sort(); format!("least {}, median {}, most {}", v[0], v[v.len() / 2], v[v.len() - 1]) });
    let top = |m: &BTreeMap<String, u64>, n: usize| { let mut v: Vec<_> = m.iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(*x.1)); v.into_iter().take(n).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ") };
    println!("\nnames of std used most: {}\n\ntaken as from other crates: {}", top(&t.std, 150), top(&t.odd, 60));
}
