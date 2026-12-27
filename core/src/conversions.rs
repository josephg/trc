//! How a value becomes one of the type that is wanted, which rustc proposes with `mismatched types`: a borrow, a `*`,
//! `Some(..)`, `.to_string()`. Of numbers see numbers.rs. As `emit_type_mismatch_suggestions` of rustc (MIT or
//! Apache-2.0), but found from the names of the two types. Only for errors, and in doubt nothing is proposed.
use crate::fail::{Applicability, Edit, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::numbers::{as_method, is_number, needs_parens, shorthand};
use crate::{around, attr};

/// The value at `from`, which is a `found` and should be a `wanted`.
struct Unlike<'a> {
    g: &'a G,
    from: u32,
    /// The token behind it.
    to: u32,
    wanted: &'a str,
    /// `{integer}` and `{float}` for literals without a type.
    found: &'a str,
}

/// What makes a `wanted` of it. `label` says of which type it is.
#[cold]
pub fn proposed(g: &G, from: u32, wanted: &str, label: &str) -> Vec<Remark> {
    let named = label.rsplit_once(", found ").map_or("", |x| x.1);
    let found = match named {
        "integer" => "{integer}",
        "floating-point number" => "{float}",
        _ => named.trim_matches('`'),
    };
    if from >= crate::X0 || found.is_empty() || found == "()" || around::begins_pattern(g, from) {
        return vec![];
    }
    let to = crate::marks::behind(g, from, crate::marks::Extent::Expr, "");
    let unlike = Unlike { g, from, to, wanted, found };
    let ways = [
        Unlike::other_quotes,
        Unlike::through_a_reference,
        Unlike::borrowed,
        Unlike::not_borrowed,
        Unlike::by_method,
        Unlike::wrapped,
        Unlike::taken_out,
        Unlike::as_condition,
        Unlike::as_float,
    ];
    ways.iter().find_map(|way| way(&unlike)).unwrap_or_default()
}

fn remark(text: impl Into<String>, way: Vec<Edit>, applicability: Applicability) -> Option<Vec<Remark>> {
    Some(vec![Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability,
        ..Remark::default()
    }])
}

/// Is a value of type `found` a `wanted`, perhaps by its literal?
fn is_same(wanted: &str, found: &str) -> bool {
    wanted == found
        || found == "{integer}" && is_number(wanted) && !wanted.starts_with('f')
        || found == "{float}" && is_number(wanted) && wanted.starts_with('f')
}
/// Is a `found` taken where a `wanted` is due?
pub fn coerces(wanted: &str, found: &str) -> bool {
    let through = |wanted: &str, found: &str| is_same(wanted, found) || derefs_to(found, wanted);
    is_same(wanted, found)
        || matches!((behind_reference(wanted), behind_reference(found)), (Some(a), Some(b)) if through(a, b))
        || matches!((behind_reference(wanted), found.strip_prefix("&mut ")), (Some(a), Some(b)) if through(a, b))
}
/// The arguments of `name<..>`.
fn args_of<'a>(ty: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let list = ty.strip_prefix(name)?.strip_prefix('<')?.strip_suffix('>')?;
    let (mut args, mut start, mut depth) = (vec![], 0, 0);
    for (i, c) in list.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' if list[..i].ends_with('-') => {}
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                args.push(list[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(list[start..].trim());
    Some(args)
}
/// `T` of `&T`, whose lifetime may be named.
fn behind_reference(ty: &str) -> Option<&str> {
    let inner = ty.strip_prefix('&')?;
    let inner = if inner.starts_with('\'') {
        inner.split_once(' ')?.1
    } else {
        inner
    };
    (!inner.starts_with("mut ")).then_some(inner)
}
/// Does a `&found` become a `&wanted` of itself?
fn derefs_to(found: &str, wanted: &str) -> bool {
    let element = wanted
        .strip_prefix('[')
        .and_then(|x| x.strip_suffix(']'))
        .filter(|x| !x.contains(';'));
    let is_list = |element: &str| {
        let of_array = found.strip_prefix('[').and_then(|x| x.rsplit_once("; "));
        args_of(found, "Vec").is_some_and(|args| is_same(element, args[0]))
            || of_array.is_some_and(|(of, _)| is_same(element, of))
    };
    is_same(wanted, found)
        || (wanted, found) == ("str", "String")
        || element.is_some_and(is_list)
        || args_of(found, "Box").is_some_and(|args| args[0] == wanted)
}

impl Unlike<'_> {
    /// `before` and `behind` around it.
    fn around(&self, before: &str, behind: &str) -> Vec<Edit> {
        let field = shorthand(self.g, self.from, self.to).map_or(String::new(), |edit| edit.with);
        let mut way = vec![Edit::before(self.from, field + before)];
        if !behind.is_empty() {
            way.push(Edit::behind(self.to - 1, behind));
        }
        way
    }
    /// The operator `sign` before it.
    fn prefixed(&self, sign: &str) -> Vec<Edit> {
        let is_operand = matches!(self.g.tok(self.from), k::MINUS | k::STAR | k::BANG | k::AND)
            || !needs_parens(self.g, self.from, self.to);
        if is_operand {
            self.around(sign, "")
        } else {
            self.around(&format!("{sign}("), ")")
        }
    }
    /// The place that it is assigned to.
    fn place(&self) -> Option<u32> {
        let sign = self.from - 1;
        (self.g.tok(sign) == k::EQ).then(|| attr::assignment(self.g, sign)).flatten()
    }
    fn other_quotes(&self) -> Option<Vec<Remark>> {
        let g = self.g;
        if self.to != self.from + 1 {
            return None;
        }
        let text = g.tok_text(g.tok(self.from));
        let replaced = |quote: &str, text: &str| {
            let with = format!("{quote}{text}{quote}");
            vec![Edit { from: self.from, to: self.to, is_behind: false, with }]
        };
        if self.wanted == "char" && self.found == "&str" {
            let inner = text.strip_prefix('"')?.strip_suffix('"')?;
            let is_one = inner.chars().count() == 1 && inner != "'" && inner != "\\";
            let help = "if you meant to write a `char` literal, use single quotes";
            return is_one.then(|| remark(help, replaced("'", inner), Applicability::MachineApplicable))?;
        }
        if self.wanted == "u8" && self.found == "char" {
            let is_ascii = text.starts_with('\'') && text.is_ascii() && !text.starts_with("'\\u");
            let help = "if you meant to write a byte literal, prefix with `b`";
            let way = vec![Edit::before(self.from, "b")];
            return is_ascii.then(|| remark(help, way, Applicability::MachineApplicable))?;
        }
        if self.wanted == "&str" && self.found == "char" {
            let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
            let help = "if you meant to write a string literal, use double quotes";
            return (inner != "\"").then(|| remark(help, replaced("\"", inner), Applicability::MachineApplicable))?;
        }
        None
    }
    /// `*x = 5` for a `x: &mut u8`.
    fn through_a_reference(&self) -> Option<Vec<Remark>> {
        let inner = self.wanted.strip_prefix("&mut ")?;
        let place = self.place().filter(|_| is_same(inner, self.found))?;
        let help = "consider dereferencing here to assign to the mutably borrowed value";
        remark(help, vec![Edit::before(place, "*")], Applicability::MachineApplicable)
    }
    fn borrowed(&self) -> Option<Vec<Remark>> {
        if let Some(inner) = self.wanted.strip_prefix("&mut ") {
            let fits = derefs_to(self.found, inner);
            let help = "consider mutably borrowing here";
            return fits.then(|| remark(help, self.prefixed("&mut "), Applicability::MachineApplicable))?;
        }
        let inner = behind_reference(self.wanted)?;
        let fits = derefs_to(self.found, inner);
        fits.then(|| remark("consider borrowing here", self.prefixed("&"), Applicability::MachineApplicable))?
    }
    fn not_borrowed(&self) -> Option<Vec<Remark>> {
        let g = self.g;
        if args_of(self.found, "Box").is_some_and(|args| args[0] == self.wanted) {
            return remark("consider unboxing the value", self.prefixed("*"), Applicability::MachineApplicable);
        }
        if behind_reference(self.found)? != self.wanted {
            return None;
        }
        if g.tok(self.from) == k::AND {
            let edit = Edit { from: self.from, to: self.from + 1, is_behind: false, with: String::new() };
            return remark("consider removing the borrow", vec![edit], Applicability::MachineApplicable);
        }
        let is_copied =
            is_number(self.wanted) || matches!(self.wanted, "bool" | "char") || behind_reference(self.wanted).is_some();
        if !is_copied {
            return None;
        }
        let sign = self.from - 1;
        if matches!(g.tok(sign), k::EQEQ..=k::GE) {
            return None;
        }
        remark("consider dereferencing the borrow", self.prefixed("*"), Applicability::MachineApplicable)
    }
    fn by_method(&self) -> Option<Vec<Remark>> {
        let inner = behind_reference(self.found);
        let element = inner.and_then(|x| x.strip_prefix('[')).and_then(|x| x.strip_suffix(']'));
        let method = match self.wanted {
            "String" if matches!(inner, Some("str" | "String")) || self.found == "char" => ".to_string()",
            "PathBuf" if inner == Some("Path") => ".to_path_buf()",
            "OsString" if inner == Some("OsStr") => ".to_os_string()",
            wanted if element.is_some_and(|x| args_of(wanted, "Vec").is_some_and(|args| args == [x])) => ".to_vec()",
            _ => return None,
        };
        let way = as_method(self.g, self.from, self.to, method);
        remark("try using a conversion method", way, Applicability::MaybeIncorrect)
    }
    fn wrapped(&self) -> Option<Vec<Remark>> {
        if args_of(self.wanted, "Box").is_some_and(|args| is_same(args[0], self.found)) {
            let text = "for more on the distinction between the stack and the heap, read \
                        https://doc.rust-lang.org/book/ch15-01-box.html, \
                        https://doc.rust-lang.org/rust-by-example/std/box.html, and \
                        https://doc.rust-lang.org/std/boxed/index.html";
            let help = "store this in the heap by calling `Box::new`";
            let mut all = remark(help, self.around("Box::new(", ")"), Applicability::MachineApplicable)?;
            all.insert(0, Remark { level: "note", text: text.into(), ..Remark::default() });
            return Some(all);
        }
        let option = args_of(self.wanted, "Option").filter(|args| is_same(args[0], self.found));
        let result = args_of(self.wanted, "Result").filter(|args| is_same(args[0], self.found));
        let name = match (option, result) {
            (Some(_), _) => "Some",
            // It could be an `Err`, too.
            (_, Some(args)) if args.len() == 2 && !is_same(args[1], self.found) => "Ok",
            _ => return None,
        };
        let help = format!("try wrapping the expression in `{name}`");
        remark(help, self.around(&format!("{name}("), ")"), Applicability::MaybeIncorrect)
    }
    fn taken_out(&self) -> Option<Vec<Remark>> {
        let g = self.g;
        let fits = |args: &Vec<&str>| args[0] == "_" || args[0] == self.wanted;
        let (name, none, article) = if args_of(self.found, "Option").filter(fits).is_some() {
            ("Option", "None", "an")
        } else if args_of(self.found, "Result").filter(fits).is_some() {
            ("Result", "Err", "a")
        } else {
            return None;
        };
        let around = around::own_fns(g)
            .filter(|f| f.body != 0 && (f.body..f.body + g.tok(f.body).payload()).contains(&self.from))
            .max_by_key(|f| f.body)?;
        let arrow = around.sig + g.tok(around.sig).payload() + 1;
        let given = g.tok(arrow + 1);
        let given = if g.tok(arrow) == k::ARROW && given & 63 == k::IDENT {
            g.name(given >> 6)
        } else {
            ""
        };
        let found = self.found;
        if given == name {
            let help = format!(
                "use the `?` operator to extract the `{found}` value, propagating {article} `{name}::{none}` value to \
                    the caller"
            );
            return remark(help, as_method(g, self.from, self.to, "?"), Applicability::HasPlaceholders);
        }
        let help = format!(
            "consider using `{name}::expect` to unwrap the `{found}` value, panicking if the value is {article} \
             `{name}::{none}`"
        );
        remark(help, as_method(g, self.from, self.to, ".expect(\"REASON\")"), Applicability::HasPlaceholders)
    }
    fn as_condition(&self) -> Option<Vec<Remark>> {
        let g = self.g;
        let is_condition = [kw(s::IF), kw(s::WHILE)].contains(&g.tok(self.from - 1));
        if self.wanted != "bool" || !is_condition || args_of(self.found, "Option").is_none() {
            return None;
        }
        let help = "use `Option::is_some` to test if the `Option` has a value";
        remark(help, as_method(g, self.from, self.to, ".is_some()"), Applicability::MachineApplicable)
    }
    fn as_float(&self) -> Option<Vec<Remark>> {
        let g = self.g;
        let is_literal = self.to == self.from + 1 && matches!(g.tok(self.from).kind(), k::INT | k::INTBIG);
        if !is_literal || self.found != "{integer}" || !is_number(self.wanted) || !self.wanted.starts_with('f') {
            return None;
        }
        remark("use a float literal", vec![Edit::behind(self.from, ".0")], Applicability::MachineApplicable)
    }
}
