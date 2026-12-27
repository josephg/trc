//! What is wrong between the braces of a `struct`, `union` or `enum`: `rustc` tells in which one, and what may be
//! there.
use crate::fail::{CompileError, Edit, Labelled, Remark};
use crate::glob::G;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;

const VARIANTS: &str = "enum variants can be `Variant`, `Variant = <integer>`, `Variant(Type, ..., TypeN)` or \
    `Variant { fields: Types }`";
pub const MISSING: &str = "help: missing `,`";

/// The error `e` within the definition whose name is at `name`: a `struct`, for example.
#[cold]
pub fn within(e: CompileError, kind: &str, name: u32) -> CompileError {
    let is_known = |place: &Labelled| place.label.starts_with("while parsing this ");
    if e.tok == 0 || e.more.as_ref().is_some_and(|more| more.beside.iter().any(is_known)) {
        return e;
    }
    e.beside(name, Extent::Token, format!("while parsing this {kind}"))
}

/// The error `e` in a variant of the `enum` with the name at `name`.
#[cold]
pub fn within_enum(g: &G, e: CompileError, name: u32) -> CompileError {
    let q = e.tok;
    if q == 0 || e.msg.ends_with("definition cannot be nested inside `enum`") {
        return e;
    }
    // Only a `,` is missing, or it is about the fields of a variant.
    let is_whole = |place: &Labelled| place.label == MISSING || place.label.starts_with("while parsing this struct");
    if e.more.as_ref().is_some_and(|more| more.beside.iter().any(is_whole)) {
        return e;
    }
    // Of the list itself, or of one within a variant?
    let is_of_list = crate::attr::open_of(g, close_around(g, q)) == open_behind(g, name);
    let is_field = is_of_list && g.tok(q) == k::COLON && g.tok(q - 1).kind() == k::IDENT;
    if e.msg.starts_with("expected one of ") && is_of_list && !is_field {
        return e.help(VARIANTS);
    }
    if is_of_list && g.tok(q) == k::COMMA {
        return e.remark(Remark {
            level: "help",
            text: "remove this comma".into(),
            ways: vec![vec![Edit { from: q, to: q + 1, is_behind: false, with: String::new() }]],
            ..Remark::default()
        });
    }
    let e = within(e, "enum", name).help(VARIANTS);
    if !is_field {
        return e;
    }
    e.remark(Remark {
        level: "help",
        text: "perhaps you meant to use `struct` here".into(),
        ways: vec![vec![Edit { from: name - 1, to: name, is_behind: false, with: "struct".into() }]],
        ..Remark::default()
    })
}

fn close_around(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q).kind(), k::RP | k::RB | k::RC | k::EOF) {
        q += if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC) {
            g.tok(q).payload() + 1
        } else {
            1
        };
    }
    q
}

fn open_behind(g: &G, name: u32) -> u32 {
    (name..).find(|q| matches!(g.tok(*q).kind(), k::LC | k::EOF)).unwrap()
}

/// An item where a field or a variant should be: from `start` on, with its visibility, and without that at `q`. `end`:
/// where it ends, if it is one.
#[cold]
pub fn item(g: &G, kind: &str, start: u32, q: u32, end: impl FnOnce(u32) -> Option<u32>) -> Option<CompileError> {
    let is_before_fn = |q: &u32| {
        let word = g.tok(*q);
        word.kind() == k::STR
            || [s::CONST, s::ASYNC, s::UNSAFE, s::EXTERN]
                .iter()
                .any(|before| word == kw(*before))
    };
    let word = g.tok((q..).find(|q| !is_before_fn(q))?);
    if word == kw(s::FN) {
        let msg = format!("functions are not allowed in {kind} definitions");
        let e = CompileError::new(start, msg).marking(Extent::UpTo(end(q)?)).unlabelled();
        return Some(
            e.help("unlike in C++, Java, and C#, functions are declared in `impl` blocks")
                .help("see https://doc.rust-lang.org/book/ch05-03-method-syntax.html for more information"),
        );
    }
    if kind == "enum" && (word == kw(s::STRUCT) || word == kw(s::ENUM)) && g.tok(q + 1).kind() == k::IDENT {
        let end = end(q)?;
        let end = end + (g.tok(end) == k::COMMA) as u32;
        let word = g.name(word.payload());
        let help = Remark {
            level: "help",
            text: format!("consider creating a new `{word}` definition instead of nesting"),
            ways: vec![vec![Edit { from: q, to: end, is_behind: false, with: String::new() }]],
            ..Remark::default()
        };
        let msg = format!("`{word}` definition cannot be nested inside `enum`");
        return Some(CompileError::new(q, msg).unlabelled().remark(help));
    }
    if g.tok(q) == kw(s::STRUCT) && end(q).is_some() {
        let msg = format!("structs are not allowed in {kind} definitions");
        let e = CompileError::new(start, msg).marking(Extent::UpTo(q + 2)).unlabelled();
        return Some(e.help("consider creating a new `struct` definition instead of nesting"));
    }
    None
}

/// The `pub` at `at` has nothing to say there.
#[cold]
pub fn no_visibility(g: &G, at: u32, why: &str) -> ! {
    let within = [s::CRATE, s::SELF, s::SUPER, s::IN];
    let is_limited = g.tok(at + 1).kind() == k::LP && within.iter().any(|word| g.tok(at + 2) == kw(*word));
    let end = if is_limited {
        crate::lint::close(g, at + 1) + 1
    } else {
        at + 1
    };
    CompileError::new(at, "visibility qualifiers are not permitted here")
        .marking(Extent::UpTo(end))
        .note(why)
        .raise()
}
pub const OF_ENUM: &str = "enum variants and their fields always share the visibility of the enum they are in";
pub const OF_TRAIT: &str = "trait items always share the visibility of their trait";
pub const OF_ITEMS: &str = "place qualifiers on individual impl items instead";
pub const OF_FOREIGN: &str = "place qualifiers on individual foreign items instead";

/// At `q` in the list of items whose `{` is at `open`, of a trait, impl or `extern` block, no item begins.
#[cold]
pub fn non_item(g: &G, open: u32, q: u32) -> CompileError {
    let e = CompileError::new(q, "non-item in item list");
    let way =
        |text: &str, edit| Remark { level: "help", text: text.into(), ways: vec![vec![edit]], ..Remark::default() };
    if g.tok(q) == kw(s::LET) {
        let edit = Edit { from: q, to: q + 1, is_behind: false, with: "const".into() };
        return e
            .unlabelled()
            .remark(way("consider using `const` instead of `let` for associated const", edit));
    }
    let e = e
        .label("non-item starts here")
        .beside(open, Extent::Token, "item list starts here")
        .beside(open + g.tok(open).payload(), Extent::Token, "item list ends here");
    let before = g.tok(q - 1);
    let semicolon = if g.tok(q) == k::SEMI && (before == k::SEMI || before.kind() == k::RC) {
        q
    } else if g.tok(q).kind() == k::LC && before == k::SEMI {
        q - 1
    } else {
        return e;
    };
    let edit = Edit { from: semicolon, to: semicolon + 1, is_behind: false, with: String::new() };
    e.remark(way("consider removing this semicolon", edit))
}
