//! How far the mark below a line goes, and what stands beside it. rustc mostly says the same beside errors of the same
//! text, and marks the same: a name, an expression, the head of an item. So the text decides, as with the codes.
use crate::excerpt::Mark;
use crate::glob::*;
use crate::lex::{k, kw, s};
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
    /// `a.b(c)?`, without the operators around it.
    Operand,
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
    /// `a::b as c` in a `use`.
    Import,
    /// `move |a|`
    Closure,
}
pub const EXTENTS: [(&str, Extent); 20] = [
    ("token", Extent::Token),
    ("path", Extent::Path),
    ("named", Extent::Named),
    ("operand", Extent::Operand),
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
    ("import", Extent::Import),
    ("closure", Extent::Closure),
];

/// Offsets in the whole text: from where to where is marked what begins with the token at `q`?
#[cold]
pub fn stretch(g: &G, q: u32, extent: Extent, msg: &str) -> (usize, usize) {
    if extent == Extent::Meta {
        return (g.offset(q), behind_meta(g.src, g.offset(q)));
    }
    let end = guard(|| behind(g, q, extent, msg)).unwrap_or(q + 1).max(q + 1);
    let last = g.offset(end - 1) + g.text_len(end - 1);
    if extent == Extent::Behind {
        (last, last)
    } else {
        (g.offset(q), last)
    }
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

/// The token behind it.
fn behind(g: &G, q: u32, extent: Extent, msg: &str) -> u32 {
    match extent {
        Extent::Token | Extent::Behind => q + 1,
        Extent::Path => g.skip_path(q),
        Extent::Named => behind_named(g, q, msg),
        Extent::Operand => g.skip_operand(q),
        Extent::Expr => g.skip_expr(q),
        Extent::Type => g.skip_ty(q),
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
        Extent::Definition => behind_definition(g, q),
        Extent::Import => {
            let mut p = q + 1;
            while g.tok(p) == k::PATH && matches!(g.tok(p + 1) & 63, k::IDENT | k::KW | k::STAR | k::MACID) {
                p += 2;
            }
            p + if g.tok(p) == kw(s::AS) { 2 } else { 0 }
        }
        Extent::Closure => {
            let mut p = q;
            while g.tok(p) & 63 == k::KW {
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
        Extent::Meta => q + 1,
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
    let of_type = matches!(before & 63, k::COLON | k::LT | k::ARROW) || words.iter().any(|word| before == kw(*word));
    if before == k::DOT || crate::fx::prec(g.tok(q) & 63) != 0 && spans::ends_operand(before) {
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
        let field = g.tok(q) == k::DOT && !matches!(g.tok(q + 2) & 63, k::LP | k::PATH);
        if field {
            q += 2;
        } else if g.tok(q) & 63 == k::LB {
            q = g.behind_tree(q);
        } else {
            return q;
        }
    }
}

fn behind_definition(g: &G, q: u32) -> u32 {
    let mut p = q;
    while g.tok(p) == kw(s::PUB) || g.tok(p) & 63 == k::LP {
        p = g.behind_tree(p);
    }
    let is = |words: &[u32]| words.iter().any(|word| g.tok(p) == kw(*word));
    if is(&[s::USE]) || is(&[s::EXTERN]) && g.tok(p + 1) == kw(s::CRATE) {
        return g.skip_item(q);
    }
    if is(&[s::STRUCT, s::ENUM, s::UNION, s::TRAIT, s::MOD, s::MACRO]) {
        return behind_name(g, p);
    }
    let end = behind_head(g, p);
    (p..end).find(|p| g.tok(*p) == k::EQ).unwrap_or(end)
}

fn behind_head(g: &G, mut q: u32) -> u32 {
    while !matches!(g.tok(q) & 63, k::LC | k::SEMI | k::EOF | k::GAP) && g.tok(q) != kw(s::WHERE) {
        q = g.behind_tree(q);
    }
    q
}

fn behind_name(g: &G, mut q: u32) -> u32 {
    while g.tok(q) & 63 == k::KW || g.tok(q) & 63 == k::STR || g.tok(q) & 63 == k::LP {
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

/// What is marked, and what stands beside it, for an error or warning with this first line.
#[cold]
pub fn of(msg: &str) -> Option<(Extent, String)> {
    let first = msg.lines().next().unwrap_or("");
    let first = if first.starts_with(PANICKED) { PANICKED } else { first };
    let wanted = crate::codes::pattern(first);
    let (extent, label) = TABLE.lines().find_map(|line| {
        let (extent, rest) = line.split_once('|')?;
        let label = rest.strip_prefix(&wanted[..])?.strip_prefix('|')?;
        Some((extent, label))
    })?;
    let extent = EXTENTS.iter().find(|x| x.0 == extent).map_or(Extent::Token, |x| x.1);
    let mut label = label.to_string();
    for (i, name) in first.split('`').skip(1).step_by(2).enumerate() {
        label = label.replace(&format!("{{{i}}}"), name);
    }
    Some((extent, label))
}
