//! How a number of one type becomes one of another, which rustc proposes where the types of numbers differ: a literal
//! gets another suffix, other values `.into()` or `.try_into().unwrap()`. As `suggest_cast` of rustc (MIT or
//! Apache-2.0). Only for errors.
use crate::fail::{Applicability, Edit, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::{attr, spans};

/// A type of numbers.
struct Number<'a> {
    name: &'a str,
    /// `i`, `u` or `f`
    kind: u8,
    /// None for `usize` and `isize`, whose size rustc does not count on.
    bits: Option<u32>,
}

impl Number<'_> {
    fn named(name: &str) -> Option<Number<'_>> {
        let kind = *name.as_bytes().first()?;
        let bits = match &name[1..] {
            "size" if kind != b'f' => None,
            "8" | "16" | "32" | "64" | "128" => Some(name[1..].parse().unwrap()),
            _ => return None,
        };
        b"iuf".contains(&kind).then_some(Number { name, kind, bits })
    }
    fn with_article(&self) -> String {
        format!("{} `{}`", if self.kind == b'u' { "a" } else { "an" }, self.name)
    }
    /// Does every value of `self` fit into `other`, as far as rustc says?
    fn fits(&self, other: &Number) -> bool {
        match (self.kind, other.kind, self.bits, other.bits) {
            (a, b, Some(from), Some(to)) if a == b => from <= to,
            (a, b, Some(8 | 16), None) if a == b => true,
            (b'u', b'i', Some(from), Some(to)) => from < to,
            (b'u', b'i', Some(8), None) => true,
            _ => false,
        }
    }
}

/// What makes a `wanted` of the expression at `from`, which is a `found`.
#[cold]
pub fn converted(g: &G, from: u32, wanted: &str, found: &str) -> Option<Remark> {
    let (wanted, found) = (Number::named(wanted)?, Number::named(found)?);
    if g.tok(from - 1) == k::COLON {
        // `S { a: b }`: another field may be meant.
        return None;
    }
    if crate::around::begins_pattern(g, from) || is_conversion(g, from) {
        return None;
    }
    let left = compared_with(g, from);
    let to = if left.is_some() {
        g.skip_operand(from)
    } else {
        crate::marks::behind(g, from, crate::marks::Extent::Expr, "")
    };
    let help = |text: String, way: Vec<Edit>| {
        Some(Remark {
            level: "help",
            text,
            ways: vec![way],
            applicability: Applicability::MachineApplicable,
            ..Remark::default()
        })
    };
    if to == from + 1 && matches!(g.tok(from).kind(), k::INT | k::INTBIG | k::FLOAT) {
        let literal = source(g, from, to);
        if let Some(digits) = literal.strip_suffix(found.name) {
            let is_cut = found.kind == b'f' && wanted.kind != b'f';
            let digits = if is_cut { digits.split('.').next()? } else { digits };
            let text = format!("change the type of the numeric literal from `{}` to `{}`", found.name, wanted.name);
            let edit = Edit { from, to, is_behind: false, with: format!("{digits}{}", wanted.name) };
            return help(text, vec![edit]);
        }
    }
    let convert = format!("you can convert {} to {}", found.with_article(), wanted.with_article());
    let as_method = |method: &str| as_method(g, from, to, method);
    if wanted.kind == b'f' {
        let is_exact = found.bits.is_some() && found.bits < wanted.bits;
        if !is_exact {
            return None;
        }
        let note = if found.kind == b'f' {
            ""
        } else {
            ", producing the floating point representation of the integer"
        };
        return help(convert + note, as_method(".into()"));
    }
    if found.kind == b'f' {
        return None;
    }
    if !found.fits(&wanted) && wanted.kind == b'u' && g.tok(from).kind() == k::MINUS {
        let text = format!("`{}` cannot fit into type `{}`", source(g, from, to), wanted.name);
        return Some(Remark { level: "note", text, ..Remark::default() });
    }
    if in_constant(g, from) {
        return None;
    }
    if found.fits(&wanted) {
        return help(convert, as_method(".into()"));
    }
    if let Some(left) = left.filter(|_| wanted.fits(&found)) {
        let text = format!(
            "you can convert `{}` from `{}` to `{}`, matching the type of `{}`",
            source(g, left.0, left.1),
            wanted.name,
            found.name,
            source(g, from, to)
        );
        let way = vec![Edit::before(left.0, format!("{}::from(", found.name)), Edit::behind(left.1 - 1, ")")];
        return help(text, way);
    }
    help(convert + " and panic if the converted value doesn't fit", as_method(".try_into().unwrap()"))
}

/// The changes that call `method` on the expression `from..to`.
pub fn as_method(g: &G, from: u32, to: u32, method: &str) -> Vec<Edit> {
    let mut way: Vec<Edit> = shorthand(g, from, to).into_iter().collect();
    if needs_parens(g, from, to) {
        way.push(Edit::before(from, "("));
        way.push(Edit::behind(to - 1, format!("){method}")));
    } else {
        way.push(Edit::behind(to - 1, method));
    }
    way
}

pub fn is_number(name: &str) -> bool {
    !name.is_empty() && Number::named(name).is_some()
}

fn source(g: &G, from: u32, to: u32) -> String {
    let end = g.offset(to - 1) + g.text_len(to - 1);
    String::from_utf8_lossy(&g.src[g.offset(from)..end]).to_string()
}

/// The left operand, from where to where, if the one at `from` is the right one of a comparison.
fn compared_with(g: &G, from: u32) -> Option<(u32, u32)> {
    let is_operator = matches!(g.tok(from - 1), k::EQEQ..=k::GE) && spans::ends_operand(g.tok(from - 2));
    is_operator.then(|| (spans::operand_start(g, from - 1), from - 1))
}

/// `a: ` before the `a` in `S { a }`, which has to be there if the value becomes another.
pub fn shorthand(g: &G, from: u32, to: u32) -> Option<Edit> {
    let is_name = to == from + 1
        && g.tok(from).kind() == k::IDENT
        && matches!(g.tok(from - 1).kind(), k::LC | k::COMMA)
        && matches!(g.tok(to).kind(), k::RC | k::COMMA);
    let open = crate::around::opener(g, from);
    if !is_name || g.tok(open).kind() != k::LC {
        return None;
    }
    let mut name = open - 1;
    if matches!(g.tok(name), k::GT | k::SHR) {
        name = spans::open_angle(g, name) - 1;
        name -= u32::from(g.tok(name) == k::PATH);
    }
    // Not the block of `-> S { a }` or `if a { b }`: of these only the first names a type.
    let word = g.tok(name);
    let is_type =
        word == kw(s::SELFTY) || word.kind() == k::IDENT && g.name(word.payload()).starts_with(char::is_uppercase);
    let start = spans::path_start(g, name);
    let is_struct = is_type && g.tok(start - 1) != k::ARROW;
    is_struct.then(|| Edit::before(from, format!("{}: ", g.tok_text(g.tok(from)))))
}

/// Is a method called on the expression only if it stands in brackets?
pub fn needs_parens(g: &G, from: u32, to: u32) -> bool {
    let is_prefixed = matches!(g.tok(from).kind(), k::MINUS | k::STAR | k::BANG | k::AND | k::ANDAND | k::OR | k::OROR);
    let is_word =
        g.tok(from).kind() == k::KW && ![s::SELF, s::SUPER, s::CRATE, s::SELFTY].contains(&g.tok(from).payload());
    is_prefixed || !is_word && g.skip_operand(from) < to
}

/// `u32::from(a)`, of which rustc proposes nothing.
fn is_conversion(g: &G, from: u32) -> bool {
    let is_from = g.tok(from + 2).kind() == k::IDENT && g.name(g.tok(from + 2).payload()) == "from";
    let is_call = g.tok(from + 1) == k::PATH && is_from && g.tok(from + 3).kind() == k::LP;
    is_call && Number::named(&g.tok_text(g.tok(from))).is_some()
}

/// Is it in a constant or static, or does it number a variant?
fn in_constant(g: &G, from: u32) -> bool {
    let mut q = from;
    loop {
        q -= 1;
        match g.tok(q) {
            t if matches!(t.kind(), k::RP | k::RB | k::RC) => q = attr::open_of(g, q),
            t if t == kw(s::CONST) || t == kw(s::STATIC) => return true,
            t if t.kind() == k::LC && g.tok(q - 2) == kw(s::ENUM) => return true,
            t if matches!(t.kind(), k::SEMI | k::EOF) || t == kw(s::LET) => return false,
            _ => {}
        }
    }
}
