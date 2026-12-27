//! What stands beside the marked place of an error where core/src/marks.txt does not know it, as it needs more than the
//! names of the first line. Only for errors.
use crate::cases;
use crate::fail::{Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s, NKW};
use crate::marks::Extent;
use crate::spans::in_use;

/// What `derived` finds.
#[derive(Default)]
pub struct Derived {
    pub label: Option<String>,
    /// What is said of the same place too.
    pub beside: Vec<String>,
    /// Other places.
    pub places: Vec<crate::fail::Labelled>,
    /// What follows below it.
    pub remark: Option<Remark>,
    /// And below that.
    pub notes: Vec<Remark>,
}

/// The label for an error at `tok` with this first line.
#[cold]
pub fn derived(g: &G, msg: &str, tok: u32) -> Derived {
    if let Some(bound) = msg
        .strip_prefix("the trait bound `")
        .and_then(|m| m.strip_suffix("` is not satisfied"))
    {
        return unsatisfied(g, bound);
    }
    if let Some((of, wanted)) = msg.split_once("` doesn't implement `") {
        return unsatisfied(g, &format!("{}: {}", of.trim_start_matches('`'), wanted.trim_end_matches('`')));
    }
    if msg.starts_with("use of undeclared label `") {
        return crate::similar_macros::label(g, tok).unwrap_or_default();
    }
    if msg.starts_with("cannot find ") && tok < crate::X0 {
        let mut found = guard(|| crate::similar::proposals(g, msg, tok)).unwrap_or_default();
        if msg.starts_with("cannot find type `") && g.tok(tok + 1) == k::PATH {
            found.label = msg.split('`').nth(1).map(|name| format!("use of undeclared type `{name}`"));
        }
        return found;
    }
    let names: Vec<&str> = msg.split('`').skip(1).step_by(2).collect();
    let label = if msg.starts_with("no method named `") && msg.ends_with("` in the current scope") {
        names.get(1).and_then(|of| no_method(g, names[0], of))
    } else if crate::codes::of(msg) == Some("E0080") {
        constant_around(g, tok).map(|constant| format!("evaluation of `{constant}` failed here"))
    } else if msg.starts_with("cannot borrow `") && msg.contains("` as mutable, as it is behind a `") {
        Some(behind_reference(&names, "so it cannot be borrowed as mutable", "cannot borrow as mutable"))
    } else if msg.starts_with("cannot assign to `") && msg.contains("`, which is behind a `") {
        Some(behind_reference(&names, "so it cannot be written to", "cannot assign"))
    } else if msg == "multiple applicable items in scope" {
        Some(format!("multiple `{}` found", g.tok_text(g.tok(tok))))
    } else if msg == "generic parameters may not be used in const operations" {
        Some(format!("cannot perform const operation using `{}`", g.tok_text(g.tok(tok))))
    } else if msg.starts_with("the name `") && msg.ends_with("` is defined multiple times") && in_use(g, tok) {
        Some(format!("`{}` reimported here", names[0]))
    } else {
        renamed(g, msg, &names)
    };
    let mut beside = vec![];
    if msg.starts_with("the parameter type `") && msg.ends_with("` may not live long enough") {
        beside.push(format!("...so that the type `{}` will meet its required lifetime bounds", names[0]));
    }
    Derived { label, beside, ..Derived::default() }
}

/// What helps where a path begins with a name that is no module or crate.
#[cold]
pub fn missing_crate(name: &str) -> String {
    if std::env::var_os("CARGO_CRATE_NAME").is_some() {
        format!("if you wanted to use a crate named `{name}`, use `cargo add {name}` to add it to your `Cargo.toml`")
    } else {
        format!("you might be missing a crate named `{name}`")
    }
}

/// The name in the case that is usual for it.
fn renamed(g: &G, msg: &str, names: &[&str]) -> Option<String> {
    let (_, case) = msg.split_once("` should have a")?;
    let name = names[0];
    let (kind, better) = match case {
        " snake case name" => ("snake case", cases::snake(name)),
        "n upper camel case name" => ("upper camel case", cases::upper_camel(name)),
        "n upper case name" => ("upper case", cases::snake(name).to_uppercase()),
        _ => return None,
    };
    let is_word = g.syms.find(&better).is_some_and(|symbol| symbol < NKW);
    if better == name || is_word || msg.starts_with("crate ") {
        return None;
    }
    let confusion = cases::confusion(name, &better);
    Some(format!("help: convert the identifier to {kind}{confusion}: `{better}`"))
}

/// `*x` or `x.a` can not be changed as `x` is a reference: what is said of `x`, or `other` if that has no name.
fn behind_reference(names: &[&str], why: &str, other: &str) -> String {
    let (place, reference) = (names[0], names[1]);
    let base = place.strip_prefix('*').unwrap_or(place).split('.').next().unwrap_or("");
    let is_name = base.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric());
    if is_name && !(place.starts_with('*') && place.contains('.')) {
        format!("`{base}` is a `{reference}` reference, {why}")
    } else {
        other.into()
    }
}

/// The struct, enum or union of this program that a message calls so, with or without arguments.
pub fn own_type<'a>(g: &'a G, text: &str) -> Option<&'a Adt> {
    let name = text.split('<').next()?;
    let mut found = (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .filter(|a| a.tok != 0 && g.name(a.name) == name);
    found.next().filter(|_| found.next().is_none())
}

/// What type `of` has by the name `name` that is no method.
fn no_method(g: &G, name: &str, of: &str) -> Option<String> {
    let adt = own_type(g, of)?;
    let mut fields = (adt.fields..adt.fields + adt.nfields).map(|i| &g.fields[i as usize]);
    if !adt.is_enum() && fields.any(|field| g.name(field.name) == name) {
        return Some("field, not a method".into());
    }
    let is_own = |f: &Func| !f.has_self && g.name(f.name) == name && g.adt(f.self_ty).is_some_and(|a| a.tok == adt.tok);
    let is_function = (g.base.fns as usize..g.fns.len()).any(|i| is_own(&g.fns[i]));
    is_function.then(|| "this is an associated function, not a method".into())
}

/// Traits that rustc proposes to derive.
const DERIVABLE: [&str; 9] = ["Copy", "Clone", "PartialEq", "PartialOrd", "Eq", "Ord", "Hash", "Debug", "Default"];

/// `bound`: `A: B`
fn unsatisfied(g: &G, bound: &str) -> Derived {
    let Some((of, wanted)) = split_bound(bound).filter(|x| !x.1.starts_with("const ")) else {
        return Derived::default();
    };
    let why = format!("the trait `{wanted}` is not implemented for `{of}`");
    match own_type(g, of).filter(|_| !DERIVABLE.contains(&wanted)) {
        Some(adt) => {
            let definition = Labelled { tok: head_of(g, adt.tok), extent: Extent::Definition, label: String::new() };
            Derived {
                label: Some("unsatisfied trait bound".into()),
                remark: Some(Remark { level: "help", text: why, places: vec![definition], ..Remark::default() }),
                ..Derived::default()
            }
        }
        None => Derived { label: Some(why), ..Derived::default() },
    }
}

/// Where the item begins whose name is at `name`: at its `pub`, or `struct`.
pub fn head_of(g: &G, name: u32) -> u32 {
    let mut q = name;
    let is_word = |q: u32| g.tok(q) == kw(s::STRUCT) || g.tok(q) == kw(s::ENUM) || g.tok(q) == kw(s::UNION);
    while q > 1 && !is_word(q) {
        q -= 1;
    }
    if g.tok(q - 1).kind() == k::RP {
        q = crate::lint::open(g, q - 1);
    }
    if g.tok(q - 1) == kw(s::PUB) {
        q - 1
    } else {
        q
    }
}

/// `A: B` at the first `: ` that is not within angle brackets.
fn split_bound(bound: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    let bytes = bound.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            b'<' | b'(' | b'[' | b'{' => depth += 1,
            b'>' if i > 0 && bytes[i - 1] != b'-' => depth -= 1,
            b')' | b']' | b'}' => depth -= 1,
            b':' if depth == 0 && bytes.get(i + 1) == Some(&b' ') => return Some((&bound[..i], &bound[i + 2..])),
            _ => {}
        }
    }
    None
}

/// The path of the constant or static in whose value `tok` is, unless it belongs to an impl or a trait, or `tok` is in
/// a closure or fn within it.
fn constant_around(g: &G, tok: u32) -> Option<String> {
    let first = g.base.consts as usize;
    let around = (first..g.consts.len())
        .map(|i| &g.consts[i])
        .filter(|c| c.tok != 0 && c.tok < tok)
        .max_by_key(|c| c.tok)?;
    let within = (around.tok..tok).all(|q| g.tok(q) != k::SEMI || in_braces(g, around.tok, q));
    let in_fn = (g.base.fns as usize..g.fns.len()).any(|i| (around.tok + 1..tok).contains(&g.fns[i].sig));
    if !within || in_fn || !around.home.is_own() || around.self_ty != NONE {
        return None;
    }
    let path = g.module_path(around.module);
    let (_, modules) = path.split_once("::").unwrap_or(("", ""));
    let name = g.name(around.name);
    Some(if modules.is_empty() {
        name.into()
    } else {
        format!("{modules}::{name}")
    })
}

/// Is `q` within braces, brackets or parentheses that begin behind `from`?
fn in_braces(g: &G, from: u32, q: u32) -> bool {
    (from..q).any(|p| matches!(g.tok(p).kind(), k::LC | k::LB | k::LP) && p + g.tok(p).payload() > q)
}
