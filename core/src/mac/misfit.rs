//! Fragments of macros where rustc never takes one: `struct $t` with a type `$t`, `return $t`, `let x: $e` with an
//! expression. Once a fragment of one token is written it looks like any other token. So this is looked at in the rule
//! itself, when the macro is defined, from the tokens around the variable. What cannot be told from those is let
//! through.
use super::*;

/// The tokens around a variable of a rule.
struct Around<'a> {
    g: &'a G,
    /// The token before it, also before a `$(` that it begins, and the one behind it.
    before: u32,
    behind: u32,
}

impl Around<'_> {
    fn new(g: &G, q: u32) -> Around<'_> {
        let mut before = q - 1;
        while g.tok(before).kind() == k::LP && g.tok(before - 1) == odd::DOLLAR {
            before -= 2;
        }
        Around { g, before, behind: q + 2 }
    }
    fn is(&self, q: u32, word: u32) -> bool {
        self.g.tok(q) == kw(word) && self.g.tok(q - 1) != odd::DOLLAR
    }
    fn after(&self, word: u32) -> bool {
        self.is(self.before, word)
    }
    fn kind_before(&self) -> u32 {
        self.g.tok(self.before).kind()
    }
    fn kind_behind(&self) -> u32 {
        self.g.tok(self.behind).kind()
    }
    /// The name that ends at `q`, also if it is a variable itself: where the token before it is.
    fn name(&self, q: u32) -> Option<u32> {
        if self.g.tok(q).kind() != k::IDENT {
            return None;
        }
        Some(if self.g.tok(q - 1) == odd::DOLLAR { q - 2 } else { q - 1 })
    }
    /// Is the name at `q` the one that `word` gives to something?
    fn named_by(&self, q: u32, word: u32) -> bool {
        self.name(q).is_some_and(|p| self.is(p, word))
    }
    /// The same for `let`, also with `mut`.
    fn variable(&self, q: u32) -> bool {
        self.name(q)
            .is_some_and(|p| self.is(p, s::LET) || self.is(p, s::MUT) && self.is(p - 1, s::LET))
    }
    /// Must a name follow what is before it?
    fn wants_name(&self, kind: Fragment) -> bool {
        let (g, q) = (self.g, self.before);
        if [s::STRUCT, s::ENUM, s::TRAIT, s::MOD, s::TYPE, s::STATIC, s::FN]
            .iter()
            .any(|w| self.is(q, *w))
        {
            return true;
        }
        if self.is(q, s::CONST) {
            // Not in `*const T`, `&raw const x`, `T: const A`, `impl const A` and `const { .. }`.
            let other = matches!(g.tok(q - 1).kind(), k::STAR | k::COLON | k::PLUS | k::ODD | k::LT)
                || g.tok(q - 2) == odd::DOLLAR
                || self.is(q - 1, s::IMPL)
                || self.is(q - 1, s::DYN)
                || g.tok(q - 1).kind() == k::IDENT;
            return kind != Fragment::Block && !other;
        }
        self.is(q, s::CRATE) && self.is(q - 1, s::EXTERN) || g.tok(q) == k::PATH || self.renames()
    }
    /// Is it behind the `as` of a `use`?
    fn renames(&self) -> bool {
        if !self.after(s::AS) {
            return false;
        }
        let mut p = self.before - 1;
        while matches!(self.g.tok(p).kind(), k::IDENT | k::PATH)
            || path_kw(self.g.tok(p))
            || self.g.tok(p) == odd::DOLLAR
        {
            p -= 1;
        }
        self.is(p, s::USE)
    }
    /// Is it the first generic parameter of an item?
    fn is_parameter(&self) -> bool {
        self.kind_before() == k::LT
            && [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE]
                .iter()
                .any(|w| self.named_by(self.before - 1, *w))
    }
    /// Is it the first field with its type, or the first variant?
    fn is_member(&self) -> bool {
        if self.kind_behind() == k::COLON {
            return self.kind_before() == k::LC || self.after(s::PUB);
        }
        self.kind_before() == k::LC && self.named_by(self.before - 1, s::ENUM)
    }
    /// Is this surely where a type is written?
    fn wants_type(&self) -> bool {
        let q = self.before;
        match self.kind_before() {
            k::ARROW => true,
            k::COLON => {
                self.variable(q - 1)
                    || self
                        .name(q - 1)
                        .is_some_and(|p| self.g.tok(p).kind() == k::LP && self.named_by(p - 1, s::FN))
            }
            k::EQ => self.named_by(q - 1, s::TYPE),
            k::LP => self.named_by(q - 1, s::STRUCT),
            _ => self.after(s::IMPL) || self.after(s::DYN) || self.after(s::FOR) && self.kind_behind() == k::LC,
        }
    }
    /// Is this surely where an expression is written, if not a type?
    fn wants_value(&self) -> bool {
        self.after(s::RETURN) || self.kind_before() == k::EQ && self.variable(self.before - 1)
    }
    /// Is it behind an operator, and not one that repeats something, as in `$(#[$m])* $p`?
    fn is_operand(&self) -> bool {
        matches!(self.kind_before(), k::PLUS | k::STAR)
            && matches!(self.g.tok(self.before - 1).kind(), k::IDENT | k::INT)
    }
    /// Is it a statement, or the first part of one that no type begins?
    fn is_statement(&self) -> bool {
        // `use a::{$t, b}`: in these braces are paths.
        let of_import =
            self.kind_before() == k::LC && (self.g.tok(self.before - 1) == k::PATH || self.is(self.before - 1, s::USE));
        !of_import
            && matches!(self.kind_before(), k::LC | k::SEMI)
            && matches!(
                self.kind_behind(),
                k::LP | k::LC | k::SEMI | k::COMMA | k::RC | k::DOT | k::EQ | k::COLON | k::FATARROW
            )
    }
}

/// What is wrong with a fragment of this kind for the variable whose `$` is at `q`.
#[cold]
pub fn why(g: &G, q: u32, kind: Fragment) -> Option<String> {
    let x = Around::new(g, q);
    let written = matches!(
        kind,
        Fragment::Expr
            | Fragment::Expr2021
            | Fragment::Literal
            | Fragment::Pat
            | Fragment::PatParam
            | Fragment::Block
            | Fragment::Ty
            | Fragment::Path
    );
    if x.wants_name(kind) || written && x.is_member() {
        return Some("expected identifier, found metavariable".into());
    }
    let wrong = |what: &str| Some(format!("expected {what}, found `{}` metavariable", g.frag_name(kind)));
    if written && x.is_parameter() {
        return wrong("one of `#`, `>`, `const`, identifier, or lifetime");
    }
    match kind {
        Fragment::Expr | Fragment::Expr2021 | Fragment::Literal | Fragment::Block if x.wants_type() => wrong("type"),
        Fragment::Pat | Fragment::PatParam if x.wants_type() => wrong("type"),
        Fragment::Pat | Fragment::PatParam if x.wants_value() || x.kind_before() == k::EQ || x.is_operand() => {
            wrong("expression")
        }
        Fragment::Ty
            if x.after(s::LET)
                || x.kind_behind() == k::FATARROW && matches!(x.kind_before(), k::LC | k::RC | k::COMMA | k::OR) =>
        {
            wrong("pattern")
        }
        Fragment::Ty if x.wants_value() || x.is_statement() => wrong("expression"),
        _ => None,
    }
}

/// Is the variable at `q` in an attribute, which may have any tokens? The rule begins at `open`.
#[cold]
fn in_attribute(g: &G, q: u32, open: u32) -> bool {
    let (mut p, mut depth) = (q - 1, 0);
    while p > open {
        match g.tok(p).kind() {
            k::RP | k::RB | k::RC => depth += 1,
            k::LP | k::LB | k::LC if depth > 0 => depth -= 1,
            k::LB if g.tok(p - 1) == k::HASH || g.tok(p - 1) == k::BANG && g.tok(p - 2) == k::HASH => return true,
            _ => {}
        }
        p -= 1;
    }
    false
}

/// What the tokens around the variable at `q`, which is not in the arguments of a macro, tell of its place. `open`: the
/// bracket that opens what the rule writes.
pub fn place(g: &G, q: u32, kind: Fragment, open: u32) -> Place {
    if kind.is_plain() {
        return Place::default();
    }
    let x = Around::new(g, q);
    // What is around the call is not known, but no type goes on like this.
    let called = kind == Fragment::Ty && matches!(x.kind_behind(), k::LP | k::LC);
    if x.before <= open && !called {
        return Place::default();
    }
    if why(g, q, kind).is_some() && !in_attribute(g, q, open) {
        return Place { is_unfit: true, ..Place::default() };
    }
    if kind == Fragment::Ty && x.after(s::AS) && g.tok(x.behind) == k::GT && g.tok(x.behind + 1) == k::PATH {
        return Place { is_trait: true, ..Place::default() };
    }
    let in_pattern = x.after(s::LET) || x.kind_behind() == k::FATARROW || x.after(s::FOR) && x.is(x.behind, s::IN);
    Place {
        is_pattern: in_pattern && (kind.is_expr() || kind == Fragment::Path),
        ..Place::default()
    }
}
