//! How far the mark below a line goes, and what stands beside it. rustc mostly says the same beside errors of the same
//! text, and marks the same: a name, an expression, the head of an item. So the text decides, as with the codes.
use crate::codes::ByText;
use crate::fail::{unless_wrong, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s};
use crate::spans;

/// A line for each text: what is marked, the text as in `codes.txt`, and what stands beside the mark, where `{0}` is
/// the first name between backquotes in the text. `|` is between them. Made by `tools/marks.py`.
const TABLE: &str = include_str!("marks.txt");

/// What of the source is marked, from its first token on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extent {
    Token,
    /// `a::b::<C>`
    Path,
    /// What the text names between backquotes, as `a.b`.
    Named,
    /// `&a.b(c)?`, without the operators around it.
    Operand,
    /// `a::b` of `a::b(c)`, or another expression that has nothing behind it.
    Callee,
    Expr,
    Type,
    Pattern,
    Statement,
    Item,
    /// An item up to its `{`, `;` or `where`.
    Head,
    /// An item up to the end of its name and its parameter list.
    NameOfItem,
    /// One token, or all up to the bracket that closes.
    Group,
    /// `#[a(b)]`
    Attribute,
    /// `a(b)` or `a = "b"` within an attribute.
    Meta,
    /// Behind the token.
    Behind,
    /// A type or an expression, whatever is there, or the name of a method.
    Thing,
    /// What is borrowed or moved: `&mut a`, or `a.b[c]` up to the method that is called.
    Place,
    /// An item without what it consists of: `struct A<B>`, `fn f(a: A) -> B`, `const C: D`, but `use a::b;`.
    Definition,
    /// The same of the item that has the token in its head.
    DefinitionAround,
    /// `a::b as c` in a `use`.
    Import,
    /// `move |a|`
    Closure,
    /// `a: T` in the head of a fn.
    Parameter,
    /// What a `match`, `if let` or `for` looks at, up to its `{`.
    Scrutinee,
    /// `a::b!(c)`
    Call,
    /// Nothing: the line is shown, as what is marked belongs to it.
    Line,
    /// Up to this token, and not the token itself.
    UpTo(u32),
}
pub const EXTENTS: [(&str, Extent); 25] = [
    ("token", Extent::Token),
    ("path", Extent::Path),
    ("named", Extent::Named),
    ("operand", Extent::Operand),
    ("callee", Extent::Callee),
    ("expr", Extent::Expr),
    ("type", Extent::Type),
    ("pattern", Extent::Pattern),
    ("statement", Extent::Statement),
    ("item", Extent::Item),
    ("head", Extent::Head),
    ("name", Extent::NameOfItem),
    ("group", Extent::Group),
    ("attribute", Extent::Attribute),
    ("meta", Extent::Meta),
    ("behind", Extent::Behind),
    ("thing", Extent::Thing),
    ("place", Extent::Place),
    ("definition", Extent::Definition),
    ("around", Extent::DefinitionAround),
    ("import", Extent::Import),
    ("closure", Extent::Closure),
    ("parameter", Extent::Parameter),
    ("scrutinee", Extent::Scrutinee),
    ("line", Extent::Line),
];

/// Offsets in the whole text: from where to where is marked what begins with the token at `q`?
#[cold]
pub fn stretch(g: &G, q: u32, extent: Extent, msg: &str) -> (usize, usize) {
    if extent == Extent::Meta {
        return (g.offset(q), behind_meta(&g.src, g.offset(q)));
    }
    let mut end = unless_wrong(|| behind(g, q, extent, msg)).unwrap_or(q + 1).max(q + 1);
    // `$name` in a macro is one thing.
    if end > q + 1 && g.tok(end - 1) == odd::DOLLAR && g.tok(end).kind() == k::IDENT {
        end += 1;
    }
    let last = if matches!(g.tok(end), k::SHR | k::SHREQ) && is_half_open(g, q, end) {
        g.offset(end) + 1
    } else {
        g.offset(end - 1) + g.text_len(end - 1)
    };
    debug_assert!(last >= g.offset(q), "the mark at token {q} ends before it begins: {extent:?}");
    if extent == Extent::Behind {
        (last, last)
    } else {
        (g.offset(q), last)
    }
}

/// Does the first `>` of a `>>` at `end` belong to what begins at `from`, as in `A<B<C>>` to `B<C>`?
fn is_half_open(g: &G, from: u32, end: u32) -> bool {
    let depth = |q: u32| match g.tok(q) {
        k::LT => 1,
        k::GT => -1,
        k::SHR => -2,
        _ => 0,
    };
    (from..end).map(depth).sum::<i32>() == 1
}

/// Behind the word at `at` in an attribute and what belongs to it. By its text, as the tokens of attributes that were
/// read may be gone.
fn behind_meta(text: &[u8], mut at: usize) -> usize {
    let mut depth = 0;
    loop {
        match text[at] {
            b'"' => at += crate::lex::lit_end(&text[at..]) - 1,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' | b',' | 0 if depth == 0 => break,
            b')' | b']' | b'}' => depth -= 1,
            0 => break,
            _ => {}
        }
        at += 1;
    }
    while text[at - 1].is_ascii_whitespace() {
        at -= 1;
    }
    at
}

/// Does `a` or `b` of `for _ in a..b {` or `if a == b {` begin at `q`? The `{` belongs to neither then.
fn is_before_block(g: &G, q: u32) -> bool {
    let ends =
        |t: u32| t.kind() == k::KW || crate::mac::opens(t) || matches!(t.kind(), k::SEMI | k::RC | k::COMMA | k::EOF);
    let first = (q.saturating_sub(12)..q).rev().find(|p| ends(g.tok(*p)));
    first.is_some_and(|p| [s::IN, s::IF, s::WHILE, s::MATCH].iter().any(|word| g.tok(p) == kw(*word)))
}

/// The token behind it.
pub fn behind(g: &G, q: u32, extent: Extent, msg: &str) -> u32 {
    if matches!(extent, Extent::Expr | Extent::Thing) && is_before_block(g, q) {
        return behind(g, q, Extent::Scrutinee, msg);
    }
    match extent {
        Extent::Token | Extent::Behind => q + 1,
        Extent::Path => g.skip_path(q),
        Extent::Named => behind_named(g, q, msg),
        Extent::UpTo(end) => end,
        Extent::Operand => g.skip_operand(q),
        Extent::Callee => g.skip_callee(q),
        Extent::Expr => g.skip_expr(q),
        Extent::Type => spans::end_of_type(g, q),
        Extent::Pattern => g.skip_alts(q),
        Extent::Statement => g.stmt_end(q),
        Extent::Item => g.skip_item(q),
        Extent::Head => behind_head(g, q),
        Extent::NameOfItem => behind_name(g, q),
        Extent::Group => g.behind_tree(q),
        Extent::Attribute => {
            let bang = (g.tok(q + 1) == k::BANG) as u32;
            g.behind_tree(q + 1 + bang)
        }
        Extent::Thing => behind_thing(g, q),
        Extent::Place => behind_place(g, q),
        Extent::Definition | Extent::DefinitionAround => behind_definition(g, q),
        Extent::Import => {
            let mut p = q + 1;
            while g.tok(p) == k::PATH && matches!(g.tok(p + 1).kind(), k::IDENT | k::KW | k::STAR | k::MACID) {
                p += 2;
            }
            p + if g.tok(p) == kw(s::AS) { 2 } else { 0 }
        }
        Extent::Closure => {
            let mut p = q;
            while g.tok(p).kind() == k::KW {
                p += 1;
            }
            if g.tok(p) == k::OR {
                p += 1;
                while g.tok(p) != k::OR {
                    p = g.behind_tree(p);
                }
            }
            p + 1
        }
        Extent::Parameter => {
            let mut p = q;
            while !matches!(g.tok(p).kind(), k::COMMA | k::RP | k::OR) && !matches!(g.tok(p), k::GT | k::SHR) {
                p = if g.tok(p) == k::LT {
                    g.skip_angles(p)
                } else {
                    g.behind_tree(p)
                };
            }
            p
        }
        Extent::Scrutinee => {
            let mut p = g.behind_tree(q);
            let ends = |t: u32| matches!(t.kind(), k::LC | k::SEMI | k::ANDAND | k::EOF) || t == kw(s::ELSE);
            while !ends(g.tok(p)) {
                p = g.behind_tree(p);
            }
            p
        }
        Extent::Call => {
            let mut p = q;
            while g.tok(p) != k::BANG {
                p += 1;
            }
            g.behind_tree(p + 1)
        }
        Extent::Meta | Extent::Line => q + 1,
    }
}

/// Behind the tokens that the first name in the message consists of.
fn behind_named(g: &G, q: u32, msg: &str) -> u32 {
    let named: String = msg.split('`').nth(1).unwrap_or("").split_whitespace().collect();
    let mut text = String::new();
    let mut p = q;
    while text.len() < named.len() {
        text += &g.tok_text(g.tok(p));
        p += 1;
    }
    if text == named {
        p
    } else {
        q + 1
    }
}

fn behind_thing(g: &G, q: u32) -> u32 {
    let before = g.tok(q - 1);
    let words = [s::AS, s::FOR, s::IMPL, s::DYN];
    let of_type = matches!(before.kind(), k::COLON | k::LT | k::ARROW) || words.iter().any(|word| before == kw(*word));
    if before == k::DOT || crate::fx::prec(g.tok(q).kind()) != 0 && spans::ends_operand(before) {
        q + 1
    } else if of_type {
        g.skip_ty(q)
    } else {
        g.skip_expr(q)
    }
}

fn behind_place(g: &G, mut q: u32) -> u32 {
    if g.tok(q) == k::AND {
        return g.skip_operand(q);
    }
    while g.tok(q) == k::STAR {
        q += 1;
    }
    q = g.behind_tree(q);
    loop {
        let field = g.tok(q) == k::DOT && !matches!(g.tok(q + 2).kind(), k::LP | k::PATH);
        if field {
            q += 2;
        } else if g.tok(q).kind() == k::LB {
            q = g.behind_tree(q);
        } else {
            return q;
        }
    }
}

fn behind_definition(g: &G, q: u32) -> u32 {
    let mut p = q;
    while g.tok(p) == kw(s::PUB) || g.tok(p).kind() == k::LP {
        p = g.behind_tree(p);
    }
    let is = |words: &[u32]| words.iter().any(|word| g.tok(p) == kw(*word));
    if is(&[s::USE]) || is(&[s::EXTERN]) && g.tok(p + 1) == kw(s::CRATE) {
        return g.skip_item(q);
    }
    if is(&[s::STRUCT, s::ENUM, s::UNION, s::TRAIT, s::MOD, s::MACRO]) {
        return behind_name(g, p);
    }
    if is(&[s::CONST, s::STATIC, s::TYPE]) && g.tok(p + 1) != kw(s::FN) {
        while !matches!(g.tok(p).kind(), k::EQ | k::LC | k::SEMI | k::EOF) {
            p = if g.tok(p) == k::LT {
                g.skip_angles(p)
            } else {
                g.behind_tree(p)
            };
        }
        return p;
    }
    // A fn without a body has its `;`.
    let end = behind_head(g, p);
    end + u32::from(g.tok(end).kind() == k::SEMI)
}

fn behind_head(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) && g.tok(q) != kw(s::WHERE) {
        q = g.behind_tree(q);
    }
    q
}

fn behind_name(g: &G, mut q: u32) -> u32 {
    while g.tok(q).kind() == k::KW || g.tok(q).kind() == k::STR || g.tok(q).kind() == k::LP {
        q = g.behind_tree(q);
    }
    if g.tok(q + 1) == k::LT {
        g.skip_angles(q + 1)
    } else {
        q + 1
    }
}

/// Behind it stands what the program says.
const PANICKED: &str = "evaluation panicked: ";

/// A line for each note or help without a place that rustc always says below a first line: that, and `note: text`, in
/// their order. Made by `tools/marks.py`.
const NOTES: &str = include_str!("notes.txt");
/// When Rust 1.101.0 was made: rustc says that where it asks for a newer one.
const RELEASED: &str = "2026-12-22";

/// What is always said below an error or warning with this first line.
#[cold]
pub fn notes(msg: &str) -> Vec<Remark> {
    let first = line_in_tables(msg);
    let remark = |line: &str| {
        let (level, text) = line.split_once(": ").unwrap();
        let level = ["note", "help", "warning"].into_iter().find(|x| *x == level).unwrap();
        // Only a compiler that has unstable features proposes them.
        let of_nightly = text.starts_with("add `#![feature(") || text.contains("YYYY-MM-DD");
        let text = with_names(text, first).replace("\\n", "\n").replace("YYYY-MM-DD", RELEASED);
        let is_said = !of_nightly || crate::UNSTABLE.load(std::sync::atomic::Ordering::Relaxed);
        is_said.then(|| Remark { level, text, ..Remark::default() })
    };
    static BY_TEXT: ByText = ByText::new();
    let said = BY_TEXT.get(&crate::codes::pattern(first), NOTES, |line| line.split_once('|'));
    said.iter().filter_map(|line| remark(line)).collect()
}

/// The first line of a message as the tables have it.
fn line_in_tables(msg: &str) -> &str {
    let first = msg.lines().next().unwrap_or("");
    if first.starts_with(PANICKED) {
        PANICKED
    } else {
        first
    }
}

/// `text` with the names that `line` has between backquotes in the places of `{0}`, `{1}`..
fn with_names(text: &str, line: &str) -> String {
    let mut text = text.to_string();
    for (i, name) in line.split('`').skip(1).step_by(2).enumerate() {
        text = text.replace(&format!("{{{i}}}"), name);
    }
    text
}

/// What is marked, and what stands beside it, for an error or warning with this first line.
#[cold]
pub fn of(msg: &str) -> Option<(Extent, String)> {
    let first = line_in_tables(msg);
    let wanted = crate::codes::pattern(first);
    // What is marked stands before the text: the line is `extent|text|label`.
    static BY_TEXT: ByText = ByText::new();
    let line = BY_TEXT
        .get(&wanted, TABLE, |line| Some((line.split('|').nth(1)?, line)))
        .first()?;
    let (extent, label) = (line.split('|').next()?, line.splitn(3, '|').nth(2)?);
    let extent = EXTENTS.iter().find(|x| x.0 == extent).map_or(Extent::Token, |x| x.1);
    Some((extent, with_names(label, first)))
}
