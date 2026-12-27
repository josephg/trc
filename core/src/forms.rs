//! More lints that are read from the tokens alone, see words.rs: how closures, variadic fns, and the attributes of
//! macros and messages are written.
use crate::lex::Token;
use crate::{
    lex::{k, kw, s},
    lint::{close, l, open},
    words::Reader,
};

/// Attributes of the language that a derive macro could take for its own.
pub const BUILTIN: &[&str] = &[
    "allow",
    "automatically_derived",
    "cfg",
    "cfg_attr",
    "cold",
    "crate_name",
    "crate_type",
    "debugger_visualizer",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "export_name",
    "feature",
    "forbid",
    "global_allocator",
    "ignore",
    "inline",
    "instruction_set",
    "link",
    "link_name",
    "link_ordinal",
    "link_section",
    "macro_escape",
    "macro_export",
    "macro_use",
    "must_use",
    "naked",
    "no_builtins",
    "no_implicit_prelude",
    "no_link",
    "no_main",
    "no_mangle",
    "no_std",
    "non_exhaustive",
    "panic_handler",
    "path",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
    "recursion_limit",
    "repr",
    "should_panic",
    "target_feature",
    "track_caller",
    "type_length_limit",
    "used",
    "warn",
    "windows_subsystem",
];
/// The attributes of the tool `diagnostic`, and the features that some need.
const MESSAGES: &[(&str, &str)] = &[
    ("on_unimplemented", ""),
    ("do_not_recommend", ""),
    ("on_move", "diagnostic_on_move"),
    ("on_const", "diagnostic_on_const"),
    ("on_unknown", "diagnostic_on_unknown"),
    ("on_unmatched_args", "diagnostic_on_unmatched_args"),
    ("on_type_error", "diagnostic_on_type_error"),
    ("opaque", "diagnostic_opaque"),
];
/// Something in a text: the byte of the text where it is, and what is wrong with it.
type Spot = (usize, String);

impl<'a> Reader<'a> {
    /// Is the `async` at `q` that of a block which is all that a closure gives?
    pub fn block_of_closure(&mut self, q: u32) {
        let g = self.g;
        let block = if g.tok(q + 1) == kw(s::MOVE) { q + 2 } else { q + 1 };
        if g.tok(block).kind() != k::LC {
            return;
        }
        let (mut a, mut e) = (q, close(g, block));
        while g.tok(a - 1).kind() == k::LC && close(g, a - 1) == e + 1 {
            (a, e) = (a - 1, e + 1);
        }
        let mut start = a - 1;
        if g.tok(start) == k::OR {
            loop {
                start -= 1;
                match g.tok(start).kind() {
                    k::OR => break,
                    k::RP | k::RB | k::RC => start = open(g, start),
                    k::SEMI | k::LC | k::EOF => return,
                    _ => {}
                }
            }
        } else if g.tok(start) != k::OROR {
            return;
        }
        if g.tok(start - 1) == kw(s::MOVE) {
            start -= 1;
        }
        if g.tok(start - 1) == kw(s::ASYNC) {
            return;
        }
        self.say(
            start,
            l::closure_returning_async_block,
            "closure returning async block can be made into an async closure".into(),
        );
    }

    /// `proc_macro_derive(Name, attributes(a, b))` with its list at `list`.
    pub fn derive_helpers(&mut self, list: u32) {
        let g = self.g;
        if g.tok(list).kind() != k::LP {
            return;
        }
        let end = close(g, list);
        let Some(at) = (list + 1..end).find(|q| g.name_at(*q) == Some("attributes") && g.tok(*q + 1).kind() == k::LP)
        else {
            return;
        };
        for q in at + 2..close(g, at + 1) {
            if g.name_at(q).is_some_and(|n| BUILTIN.contains(&n)) {
                self.say(q, l::ambiguous_derive_helpers, "there exists a built-in attribute with the same name".into());
            }
        }
    }

    /// `...` without a name before it, in the parameters of a fn that may have a body. The parser of rustc says so,
    /// also of what is cut out.
    pub fn unnamed_dots(&mut self, a: u32, b: u32) {
        let g = self.g;
        for q in a..b {
            if g.tok(q) != kw(s::FN) || g.tok(q + 1).kind() != k::IDENT {
                continue;
            }
            let list = if g.tok(q + 2) == k::LT {
                crate::lint::angles(g, q + 2)
            } else {
                q + 2
            };
            if g.tok(list).kind() != k::LP {
                continue;
            }
            let dots = close(g, list).saturating_sub(2);
            if dots <= list
                || g.tok(dots) != k::DOT2
                || g.tok(dots + 1) != k::DOT
                || !matches!(g.tok(dots - 1).kind(), k::LP | k::COMMA)
            {
                continue;
            }
            let named = match self.around(q) {
                Some(s::EXTERN) => false,
                Some(s::TRAIT) => g.edition_of(q) != "2015",
                _ => true,
            };
            if named {
                self.say(dots, l::varargs_without_pattern, "missing pattern for `...` argument".into());
            }
        }
    }
    /// `c_void` at `q`: is it what a fn returns, or a pointer to one, but not in a bound like `Fn() -> c_void`?
    pub fn void_returned(&mut self, q: u32) {
        let g = self.g;
        if g.tok(q + 1) == k::PATH {
            return;
        }
        let mut start = q;
        while g.tok(start - 1) == k::PATH {
            start -= if g.tok(start - 2).kind() == k::IDENT { 2 } else { 1 };
        }
        if g.tok(start - 1) != k::ARROW || g.tok(start - 2).kind() != k::RP {
            return;
        }
        let list = open(g, start - 2);
        let named = g.tok(list - 1).kind() == k::IDENT && g.tok(list - 2) != kw(s::FN);
        if g.tok(list - 1) != kw(s::FN) && named {
            return;
        }
        let foreign = g.tok(q + 1).kind() == k::SEMI && self.around(start) == Some(s::EXTERN);
        let what = if foreign {
            "declarations returning `c_void` are not compatible with C functions returning `void`"
        } else {
            "`c_void` should not be used as a return type"
        };
        self.say(start, l::c_void_returns, what.into());
    }
    /// Is the item at `q` in a `trait` or an `extern` block?
    fn around(&self, mut q: u32) -> Option<u32> {
        let g = self.g;
        while !matches!(g.tok(q).kind(), k::LC | k::EOF) {
            q -= 1;
            if matches!(g.tok(q).kind(), k::RC | k::RP | k::RB) {
                q = open(g, q) - 1;
            }
        }
        let (mut word, mut is_fn) = (None, false);
        while !matches!(g.tok(q - 1).kind(), k::SEMI | k::RC | k::RB | k::LC | k::EOF) {
            q -= 1;
            is_fn |= g.tok(q) == kw(s::FN);
            if g.tok(q) == kw(s::TRAIT) || g.tok(q) == kw(s::EXTERN) {
                word = Some(g.tok(q).payload());
            }
        }
        word.filter(|_| !is_fn)
    }

    // ------------------------------------------------------------ messages
    /// `diagnostic::name` with its name at `at`.
    pub fn message(&mut self, at: u32, end: u32) {
        let g = self.g;
        let Some(n) = g.name_at(at) else { return };
        if !MESSAGES.iter().any(|x| x.0 == n && (x.1.is_empty() || g.writes(x.1))) {
            return self.say(at, l::unknown_diagnostic_attributes, "unknown diagnostic attribute".into());
        }
        if n != "on_unimplemented" || g.tok(at + 1).kind() != k::LP {
            return;
        }
        let names = self.parameters(end);
        for q in at + 2..close(g, at + 1) {
            if g.tok(q).kind() == k::STR
                && g.tok(q - 1) == k::EQ
                && matches!(g.name_at(q - 2), Some("message" | "label" | "note"))
            {
                self.message_text(q, names.as_ref());
            }
        }
    }
    /// The name of the trait behind the attribute that ends at `end`, and those of its parameters.
    fn parameters(&self, end: u32) -> Option<(&'a str, Vec<&'a str>)> {
        let g = self.g;
        let mut q = end + 1;
        while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) && g.tok(q) != kw(s::TRAIT) {
            q = if g.tok(q).kind() == k::LB { close(g, q) } else { q } + 1;
        }
        if g.tok(q) != kw(s::TRAIT) {
            return None;
        }
        let name = g.name_at(q + 1)?;
        let mut l = vec!["Self"];
        if g.tok(q + 2) == k::LT {
            let e = crate::lint::angles(g, q + 2);
            let mut p = q + 3;
            while p < e - 1 {
                if g.tok(p) == kw(s::CONST) {
                    p += 1;
                }
                l.extend(g.name_at(p));
                p = g.skip_field(p, e - 1);
            }
        }
        Some((name, l))
    }
    fn message_text(&mut self, q: u32, names: Option<&(&str, Vec<&str>)>) {
        let g = self.g;
        let text = g.lit_str(q);
        let place = g.cut(q).map(|c| (c.file, g.offset(q)));
        for (at, m) in misused(&text, names) {
            g.lint.placed.lock().unwrap().push((
                q,
                l::malformed_diagnostic_format_literals,
                m,
                place.map(|(f, o)| (f, o + at)),
            ));
        }
    }
}

/// What the message `text`, as it is written, has in braces that it may not.
fn misused(text: &str, names: Option<&(&str, Vec<&str>)>) -> Vec<Spot> {
    let (b, mut i, mut l) = (text.as_bytes(), 0, vec![]);
    while i < b.len() {
        // `\u{..}` is a letter, and `{{` a brace.
        if b[i..].starts_with(b"\\u{") {
            i += text[i..].find('}').unwrap_or(text.len() - i);
            continue;
        }
        if b[i..].starts_with(b"{{") {
            i += 2;
            continue;
        }
        if b[i] != b'{' {
            i += 1;
            continue;
        }
        let Some(n) = text[i..].find('}') else { break };
        let (name, form) = text[i + 1..i + n]
            .split_once(':')
            .map_or((&text[i + 1..i + n], None), |(a, f)| (a, Some(f)));
        let name = name.trim();
        if name.is_empty() || name.bytes().all(|c| c.is_ascii_digit()) {
            l.push((i, "positional arguments are not permitted in diagnostic attributes".into()));
        } else if let Some((of, _)) = names.filter(|x| !x.1.contains(&name)) {
            l.push((i, format!("there is no parameter `{name}` on trait `{of}`")));
        }
        if let Some(f) = form {
            l.push((i + n - f.len(), "format specifiers are not permitted in diagnostic attributes".into()));
        }
        i += n;
    }
    l
}
