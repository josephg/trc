//! `features CRATE_DIR|FILE.rs.. [-- CRATE_DIR|FILE.rs..]`: how often the features added after r100 occur, by syntax alone, per 1000 code
//! lines; one column for each group between `--`. Same files and exclusions as `measure` (SPEC 13.1); macros are not expanded, but
//! arguments of calls that are lists of expressions are read. `METHODS=N` adds the N most frequent method names of the first group.
//! For the rates of `minigen --profile modern` (tools/gen/src/modern.rs).
use proc_macro2::TokenTree;
use quote::ToTokens;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path as P, PathBuf};
use syn::{punctuated::Punctuated, visit::{self, Visit}, *};

/// Groups of methods, by name: what a name means is not known, `map` may be of an iterator or an `Option`.
const GROUPS: &[(&str, &str)] = &[
    ("m iterators made", "iter iter_mut into_iter chars bytes char_indices lines split splitn rsplit split_whitespace windows chunks chunks_exact drain keys values values_mut"),
    ("m map", "map"), ("m filter", "filter"), ("m adapters", "filter_map flat_map flatten enumerate zip chain rev skip take skip_while take_while peekable step_by map_while scan copied inspect by_ref"),
    ("m collect", "collect"), ("m consumers", "fold for_each any all find find_map position sum count last nth max min max_by_key min_by_key max_by min_by unzip partition try_fold reduce product rposition"),
    ("m next", "next next_back peek"),
    ("m unwrap, expect", "unwrap expect"), ("m Option and Result: with closure", "and_then map_err unwrap_or_else ok_or_else or_else map_or map_or_else is_some_and then get_or_insert_with"),
    ("m Option and Result: plain", "unwrap_or unwrap_or_default ok_or ok err is_some is_none is_ok is_err or as_ref as_mut take replace cloned as_deref then_some"),
    ("m slices", "get get_mut first last split_at split_at_mut split_first split_last copy_from_slice contains binary_search binary_search_by starts_with ends_with swap reverse fill concat to_vec sort sort_by sort_by_key sort_unstable first_mut last_mut"),
    ("m strings", "as_str as_bytes trim trim_start trim_end strip_prefix strip_suffix find rfind parse is_char_boundary to_ascii_lowercase eq_ignore_ascii_case split_once len_utf8 to_lowercase is_ascii_digit is_alphanumeric is_whitespace is_ascii_alphabetic is_ascii_whitespace"),
    ("m len, is_empty", "len is_empty"), ("m clone", "clone"), ("m into, from ..", "into try_into"), ("m to_string, to_owned", "to_string to_owned"),
    ("m Vec and String", "push pop push_str extend extend_from_slice insert remove clear truncate with_capacity reserve resize capacity append retain dedup"),
    ("m maps", "entry contains_key or_insert or_insert_with or_default"), ("m cmp, eq, hash", "cmp partial_cmp eq hash finish"), ("m borrow, lock", "borrow borrow_mut lock read write"),
    ("m cell get, set", "set"),
];
const OPS: &str = "Add Sub Mul Div Rem Neg Not BitAnd BitOr BitXor Shl Shr AddAssign SubAssign MulAssign DivAssign RemAssign BitAndAssign BitOrAssign BitXorAssign ShlAssign ShrAssign";
fn is(l: &str, n: &str) -> bool { l.split(' ').any(|x| x == n) }

#[derive(Default)]
struct C { c: BTreeMap<String, u64>, m: HashMap<String, u64>, lines: usize, in_trait: bool }
impl C {
    fn i(&mut self, k: &str) { *self.c.entry(k.into()).or_default() += 1 }
    fn cond(&mut self, e: &Expr, k: &str) {
        fn parts(e: &Expr) -> (usize, usize) { match e { Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => { let (x, y) = (parts(&b.left), parts(&b.right)); (x.0 + y.0, x.1 + y.1) } Expr::Let(_) => (1, 1), _ => (0, 1) } }
        let (l, n) = parts(e);
        if l > 0 { self.i(&format!("x {k} let")); if n > 1 { self.i("x let chain") } }
    }
    fn generics(&mut self, g: &Generics) {
        for _ in g.const_params() { self.i("i const parameter") }
        if let Some(w) = &g.where_clause { for p in &w.predicates { if let WherePredicate::Type(t) = p { self.i("i where predicate"); if matches!(&t.bounded_ty, Type::Path(p) if p.path.segments.len() > 1 || p.qself.is_some()) { self.i("i where T::Assoc: ..") } } } }
    }
    fn sig(&mut self, s: &Signature) {
        self.i("i fn"); self.generics(&s.generics);
        if s.constness.is_some() { self.i("i const fn") } if s.asyncness.is_some() { self.i("i async fn") } if s.unsafety.is_some() { self.i("i unsafe fn") }
        for a in &s.inputs { if let FnArg::Typed(t) = a { if t.ty.to_token_stream().to_string().starts_with("impl ") || t.ty.to_token_stream().to_string().contains("(impl ") { self.i("t impl Trait, argument") } } }
        if let ReturnType::Type(_, t) = &s.output { let s = t.to_token_stream().to_string(); if s.contains("impl ") { self.i("t impl Trait, result") } if s.starts_with("Result ") || s.contains(":: Result <") { self.i("i fn -> Result") } if s.starts_with("Option ") { self.i("i fn -> Option") } }
    }
}
impl<'a> Visit<'a> for C {
    fn visit_attribute(&mut self, a: &'a Attribute) {
        let n = a.path().to_token_stream().to_string();
        match n.as_str() {
            "doc" => {}
            "derive" => if let Ok(v) = a.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated) { for p in v { let n = p.segments.last().unwrap().ident.to_string(); self.i(&format!("d {}", if is("Debug Clone Copy PartialEq Eq Hash PartialOrd Ord Default", &n) { &n } else { "other crates'" })) } },
            "inline" | "must_use" | "cfg" | "allow" | "non_exhaustive" | "cold" | "track_caller" | "default" | "cfg_attr" => self.i(&format!("a {n}")),
            "repr" => self.i("a repr"),
            _ => self.i("a other"),
        }
    }
    fn visit_item(&mut self, i: &'a Item) {
        match i {
            Item::Union(_) => self.i("i union"), Item::Static(_) => self.i("i static"), Item::Const(_) => self.i("i const"), Item::Mod(m) => self.i(if m.content.is_some() { "i mod { }" } else { "i mod;" }),
            Item::Macro(m) if m.ident.is_some() => self.i("i macro_rules"), Item::Macro(_) => self.i("i macro call as item"), Item::Enum(_) => self.i("i enum"), Item::Struct(s) => { self.i("i struct"); self.generics(&s.generics) }
            Item::Impl(m) => {
                self.generics(&m.generics);
                if let Some((_, t, _)) = &m.trait_ { let n = t.segments.last().unwrap().ident.to_string();
                    self.i(if is(OPS, &n) { "i impl operator" } else { match n.as_str() { "Index" | "IndexMut" => "i impl Index", "Deref" | "DerefMut" => "i impl Deref", "Iterator" => "i impl Iterator", "DoubleEndedIterator" => "i impl DoubleEndedIterator", "IntoIterator" => "i impl IntoIterator", "From" => "i impl From", "TryFrom" => "i impl TryFrom", "Default" => "i impl Default",
                        "PartialEq" | "PartialOrd" | "Ord" => "i impl PartialEq ..", "Hash" => "i impl Hash", "Display" | "Debug" => "i impl Display, Debug", "Drop" => "i impl Drop", "AsRef" | "AsMut" | "Borrow" => "i impl AsRef ..", "FromIterator" | "Extend" => "i impl FromIterator, Extend", "FromStr" => "i impl FromStr", "Future" => "i impl Future", _ => "i impl other" } })
                } else { self.i("i impl { }") }
            }
            _ => {}
        }
        visit::visit_item(self, i);
    }
    fn visit_signature(&mut self, s: &'a Signature) { self.sig(s); visit::visit_signature(self, s) }
    fn visit_item_trait(&mut self, t: &'a ItemTrait) { self.i("i trait"); self.generics(&t.generics); let old = std::mem::replace(&mut self.in_trait, true); visit::visit_item_trait(self, t); self.in_trait = old; }
    fn visit_trait_item_type(&mut self, t: &'a TraitItemType) { if !t.generics.params.is_empty() { self.i("i associated type with parameters") } visit::visit_trait_item_type(self, t) }
    fn visit_assoc_type(&mut self, t: &'a AssocType) { self.i("t Trait<Item = ..>"); visit::visit_assoc_type(self, t) }
    fn visit_constraint(&mut self, t: &'a Constraint) { self.i("t Trait<Item: ..>"); visit::visit_constraint(self, t) }
    fn visit_type(&mut self, t: &'a Type) {
        match t {
            Type::TraitObject(_) => self.i("t dyn"), Type::Slice(_) => self.i("t slice"), Type::Array(_) => self.i("t array"), Type::Reference(_) => self.i("t reference"), Type::Tuple(t) if !t.elems.is_empty() => self.i("t tuple"),
            Type::Path(p) => { let n = p.path.segments.last().unwrap().ident.to_string();
                let k = match n.as_str() { "str" => "t str", "f32" | "f64" => "t float", "u128" | "i128" => "t 128 bits", "Option" => "t Option", "Result" => "t Result", "Box" => "t Box", "Vec" => "t Vec", "String" => "t String", "Rc" | "Arc" => "t Rc, Arc", "Cow" => "t Cow", "RefCell" | "Cell" => "t Cell", "Range" | "RangeInclusive" => "t Range", "Pin" => "t Pin",
                    "HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "IndexMap" | "VecDeque" => "t collections", "PhantomData" => "t PhantomData", _ => "" };
                if !k.is_empty() { self.i(k) }
                if n == "Box" && p.to_token_stream().to_string().replace(' ', "").contains("Box<dyn") { self.i("t Box<dyn ..>") } }
            _ => {}
        }
        visit::visit_type(self, t);
    }
    fn visit_pat(&mut self, p: &'a Pat) {
        match p {
            Pat::Slice(_) => self.i("p slice"), Pat::Range(_) => self.i("p range"), Pat::Or(_) => self.i("p or"), Pat::Tuple(_) => self.i("p tuple"), Pat::Struct(_) => self.i("p struct"), Pat::TupleStruct(_) => self.i("p tuple struct"), Pat::Reference(_) => self.i("p &"),
            Pat::Lit(l) => self.i(if matches!(l.lit, Lit::Str(_) | Lit::ByteStr(_)) { "p string" } else { "p literal" }), Pat::Ident(i) => { if i.subpat.is_some() { self.i("p x @ ..") } if i.by_ref.is_some() { self.i("p ref") } } _ => {}
        }
        visit::visit_pat(self, p);
    }
    fn visit_arm(&mut self, a: &'a Arm) { self.i("x arm"); if let Some((_, g)) = &a.guard { self.i("x guard"); if matches!(&**g, Expr::Let(_)) { self.i("x guard let") } } visit::visit_arm(self, a) }
    fn visit_local(&mut self, l: &'a Local) { self.i("x let"); if l.init.as_ref().is_some_and(|i| i.diverge.is_some()) { self.i("x let else") } if !matches!(&l.pat, Pat::Ident(_) | Pat::Type(_)) { self.i("x let with a pattern") } visit::visit_local(self, l) }
    fn visit_macro(&mut self, m: &'a Macro) {
        let n = m.path.segments.last().unwrap().ident.to_string();
        self.i(match n.as_str() { "format" => "c format", "write" | "writeln" => "c write", "println" | "print" | "eprintln" => "c println", "vec" => "c vec", "matches" => "c matches", "panic" | "unreachable" | "todo" | "unimplemented" => "c panic ..", _ if n.starts_with("assert") || n.starts_with("debug_assert") => "c assert ..", _ => "c other" });
        if let Ok(a) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) { for e in &a { self.visit_expr(unsafe { std::mem::transmute::<&Expr, &'static Expr>(e) }) } }
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        self.i("x node");
        match e {
            Expr::Try(_) => self.i("x ?"), Expr::Closure(_) => self.i("x closure"), Expr::Await(_) => self.i("x .await"), Expr::Async(_) => self.i("x async block"), Expr::Match(_) => self.i("x match"), Expr::Return(_) => self.i("x return"), Expr::Struct(_) => self.i("x struct literal"),
            Expr::Call(_) => self.i("x call"), Expr::Range(_) => self.i("x range"), Expr::Unsafe(_) => self.i("x unsafe"), Expr::Cast(_) => self.i("x cast"), Expr::Const(_) => self.i("x const block"), Expr::Block(b) if b.label.is_some() => self.i("x labelled block"),
            Expr::Binary(b) => { let k = match b.op { BinOp::And(_) | BinOp::Or(_) => "x && ||", BinOp::Eq(_) | BinOp::Ne(_) | BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => "x comparison", _ => "x arithmetic" }; self.i(k) }
            Expr::If(i) => { self.i("x if"); self.cond(&i.cond, "if") } Expr::While(w) => { self.i("x while"); self.cond(&w.cond, "while") } Expr::Loop(_) => self.i("x loop"),
            Expr::ForLoop(f) => self.i(match &*f.expr { Expr::Range(_) => "x for over a range", Expr::MethodCall(_) => "x for over a call", _ => "x for over a value" }),
            Expr::Index(i) => self.i(if matches!(&*i.index, Expr::Range(_)) { "x index with a range" } else { "x index" }),
            Expr::Lit(l) => self.i(match l.lit { Lit::Str(_) | Lit::ByteStr(_) | Lit::CStr(_) => "x string literal", Lit::Float(_) => "x float literal", _ => "x other literal" }),
            Expr::MethodCall(m) => { self.i("x method call"); let n = m.method.to_string(); *self.m.entry(n.clone()).or_default() += 1; for (k, l) in GROUPS { if is(l, &n) { self.i(k) } } if m.turbofish.is_some() { self.i("x method call with ::<>") } }
            _ => {}
        }
        visit::visit_expr(self, e);
    }
}
fn is_test(a: &[Attribute]) -> bool { a.iter().any(|a| { let t = a.to_token_stream().to_string(); t == "# [test]" || (t.starts_with("# [cfg") && t.contains("test")) }) }
fn strip(v: &mut Vec<Item>) {
    v.retain(|i| !is_test(match i { Item::Mod(m) => &m.attrs, Item::Fn(m) => &m.attrs, Item::Impl(m) => &m.attrs, Item::Use(m) => &m.attrs, Item::Macro(m) => &m.attrs, Item::Struct(m) => &m.attrs, _ => &[] }));
    for i in v { if let Item::Mod(m) = i { if let Some((_, c)) = &mut m.content { strip(c) } } }
}
fn walk(p: &P, v: &mut Vec<PathBuf>) {
    if p.is_file() { v.push(p.into()); return }
    for e in std::fs::read_dir(p).into_iter().flatten() { let p = e.unwrap().path(); let n = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_dir() { if !["unicode_tables", "tests", "benches", "examples", "target"].contains(&n.as_str()) { walk(&p, v) } } else if n.ends_with(".rs") && n != "tests.rs" { v.push(p) } }
}
fn code_lines(ts: proc_macro2::TokenStream, l: &mut HashSet<usize>) {
    let v: Vec<_> = ts.into_iter().collect(); let mut i = 0;
    while i < v.len() { match &v[i] {
        TokenTree::Punct(p) if p.as_char() == '#' => { let j = if matches!(v.get(i + 1), Some(TokenTree::Punct(q)) if q.as_char() == '!') { i + 2 } else { i + 1 };
            if let Some(TokenTree::Group(g)) = v.get(j) { if g.stream().to_string().starts_with("doc =") { i = j + 1; continue } } l.insert(p.span().start().line); }
        TokenTree::Group(g) => { l.insert(g.span_open().start().line); l.insert(g.span_close().start().line); code_lines(g.stream(), l) }
        t => for x in t.span().start().line..=t.span().end().line { l.insert(x); } } i += 1; }
}
fn main() {
    let mut cols = vec![]; let args: Vec<String> = std::env::args().skip(1).collect();
    for g in args.split(|a| a == "--") {
        let mut c = C::default();
        for d in g { let mut fs = vec![]; let p = P::new(d); if p.is_file() { fs.push(p.into()) } else { walk(&p.join("src"), &mut fs) }
            for f in fs { let s = std::fs::read_to_string(&f).unwrap_or_default(); if s.contains("@generated") { continue }
                let Ok(mut x) = parse_file(&s) else { eprintln!("not read: {}", f.display()); continue }; strip(&mut x.items);
                let mut l = HashSet::new(); code_lines(x.to_token_stream(), &mut l); c.lines += l.len(); c.visit_file(&x); } }
        cols.push(c);
    }
    println!("{:36}{}", "code lines", cols.iter().map(|c| format!("{:10}", c.lines)).collect::<String>());
    let keys: std::collections::BTreeSet<&String> = cols.iter().flat_map(|c| c.c.keys()).collect();
    for k in keys { println!("{k:36}{}", cols.iter().map(|c| format!("{:10.2}", *c.c.get(k).unwrap_or(&0) as f64 * 1000.0 / c.lines as f64)).collect::<String>()) }
    if let Some(n) = std::env::var("METHODS").ok().and_then(|n| n.parse().ok()) { let mut v: Vec<_> = cols[0].m.iter().collect(); v.sort_by_key(|x| (std::cmp::Reverse(*x.1), x.0)); for (k, n) in v.into_iter().take(n) { print!("{k} {:.2}, ", *n as f64 * 1000.0 / cols[0].lines as f64) } println!() }
}
