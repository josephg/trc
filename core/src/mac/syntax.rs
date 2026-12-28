//! The syntax of what nobody else reads. `rustc` parses all files before it looks at names and types, so this looks:
//!
//! - at the whole program, once more, after an error that is not about syntax: one of syntax comes first, wherever it
//!   is;
//! - at what a `cfg` cuts out, and at arguments that a macro does not use, in every program: they must be Rust.
//!
//! Built upon `Skim`, which then also looks into brackets. It does not know all syntax that needs a feature. There it
//! gives up, and says nothing of what is behind.
use super::*;
use crate::definitions;
use crate::fail::{Edit, More, Remark};
use crate::follow::{self, Ended};
use crate::load::RUNTIME;

/// What is within a pair of brackets.
#[derive(Clone, Copy, PartialEq)]
pub enum In {
    Exprs,
    Array,
    Index,
    Block,
    Arms,
    Fields,
    Types,
    ArrayType,
    FnTypes,
    Pats,
    FieldPats,
}
/// Where items are.
#[derive(Clone, Copy, PartialEq)]
pub enum Around {
    Module,
    Trait,
    Impl,
    Extern,
}

/// Groups that are looked into at most: what is before a `.` may be read twice, and that within itself.
const MOST: u32 = 1 << 21;
/// Ends the search: here is something that this parser does not know.
fn give_up() -> ! {
    fail(0, "")
}

/// The first error of syntax in the files of this crate.
#[cold]
pub fn first(g: &G) -> Option<CompileError> {
    cuts_of_program(g).into_iter().find_map(|c| look_through(g, c, None).1)
}

/// Where the statements of a block are.
struct Statements {
    /// The `{`.
    open: u32,
    first: u32,
    /// The `}`.
    end: u32,
}

/// The rest of a block that is not Rust. rustc tells that and goes on behind the block.
pub struct Broken {
    pub error: CompileError,
    /// From the start of the statement to the `}`.
    pub from: u32,
    pub to: u32,
}

/// Is `e` an error of syntax that ends more than an expansion? Its text alone does not tell: `use<..>` expects
/// lifetimes too, and a macro may make what is no Rust.
#[cold]
pub fn is_of_text(g: &G, e: &CompileError) -> bool {
    ends_reading(e) && first(g).is_some_and(|e| ends_reading(&e))
}

/// Does `e` have the text of those that end what is being read? Others know what was meant.
pub fn ends_reading(e: &CompileError) -> bool {
    e.code().is_none() && is_of_syntax(&e.msg)
}

/// The same of the text of an error without a code.
pub fn is_of_syntax(msg: &str) -> bool {
    let begins = ["expected ", "unexpected "].iter().any(|begins| msg.starts_with(begins));
    // What `use<..>` names is looked up, as all names are.
    begins && !msg.starts_with("expected lifetime parameter in ")
}

/// All that is not Rust in the blocks of this crate. None if there is such a thing outside of them: rustc reads no
/// further than that.
#[cold]
pub fn broken(g: &G) -> Option<Vec<Broken>> {
    let mut all: Vec<Broken> = vec![];
    for cut in cuts_of_program(g) {
        let (found, last) = look_through(g, cut, Some(vec![]));
        if last.is_some_and(|e| ends_reading(&e)) {
            return None;
        }
        all.extend(found);
    }
    Some(all)
}

/// Is it in the body of a fn, and not in a constant?
pub fn is_in_fn(g: &G, broken: &Broken) -> bool {
    let bodies = crate::around::own_fns(g).map(|f| f.body());
    let mut bodies = bodies.filter(|open| g.own(*open) && *open < X0 && g.tok(*open).kind() == k::LC);
    bodies.any(|open| open < broken.from && broken.to <= open + g.tok(open).payload())
}

fn cuts_of_program(g: &G) -> Vec<&crate::load::Cut> {
    let mut cuts: Vec<_> = g
        .files
        .cuts
        .iter()
        .map(|c| &**c)
        .filter(|c| c.n != 0 && c.base >= g.base.tok && c.base < X0 && c.file.items())
        .collect();
    cuts.retain(|c| c.file.rank.load(Relaxed) != RUNTIME && !c.file.path.starts_with('<'));
    cuts.sort_by_key(|c| (c.file.rank.load(Relaxed), c.base));
    cuts
}

/// The error that ends the reading of one file, and those before it if `broken` is a list to keep them.
fn look_through(g: &G, c: &crate::load::Cut, broken: Option<Vec<Broken>>) -> (Vec<Broken>, Option<CompileError>) {
    let (start, end) = (c.base, c.base + c.n);
    let end = (start..end).find(|q| g.tok(*q).kind() == k::EOF).unwrap_or(end);
    let mut x = Skim::<true> {
        g,
        half: false,
        eq: false,
        halfo: false,
        cmp: false,
        groups: 0,
        lets: false,
        cut: false,
        broken,
    };
    let last = guard(|| x.items(start, end, Around::Module))
        .err()
        .filter(|e| e.tok != 0 && !e.msg.starts_with("internal"));
    (x.broken.unwrap_or_default(), last)
}

impl G {
    /// Skips the statement at `q` that a `cfg` cuts out, and looks at its syntax.
    #[cold]
    pub fn cut_stmt(&self, q: u32, end: u32) -> u32 {
        if self.reads_cut(q) && self.tok(q) != k::SEMI {
            known(self, || cut(self).statement(q, end));
        }
        self.skip_stmt(q, end)
    }
    /// Do the attributes before the statement at `q` belong to its first operand, as in `#[cfg(..)] a = b;`? Only
    /// before a statement that is a single operand they are about all of it.
    #[cold]
    pub fn belongs_to_operand(&self, q: u32, end: u32) -> bool {
        if !self.reads_cut(q) {
            return false;
        }
        // What is no Rust is told by `cut_stmt`.
        let operand = guard(|| {
            let mut x = cut(self);
            let (e, whole) = x.statement(q, end);
            let is_let = x.is(q, s::LET) || x.is(q + 1, s::LET);
            !whole && !is_let && {
                let signs = x.signs(q);
                let operand = x.operand(signs, false);
                x.behind_operand(operand) != e
            }
        });
        operand.unwrap_or(false)
    }
    /// Skips the match arm at `q` that a `cfg` cuts out, and looks at its syntax.
    #[cold]
    pub fn cut_arm(&self, q: u32, end: u32) -> u32 {
        let behind = self.skip_arm(q, end);
        if self.reads_cut(q) {
            known(self, || cut(self).arms(q, behind));
        }
        behind
    }
    /// The element of a list from `q` to `end`, with its comma, that a `cfg` cuts out. It may be a value, a field, a
    /// pattern or a type.
    #[cold]
    pub fn cut_elem(&self, q: u32, end: u32) {
        if !self.reads_cut(q) {
            return;
        }
        let fields = |x: &mut Skim<true>| x.fields(q, end);
        let values = |x: &mut Skim<true>| x.list(q, end, Ended::Value, "`)`", |x, q| x.expr(q, false));
        let patterns = |x: &mut Skim<true>| x.list(q, end, Ended::Pattern, "`)`", |x, q| x.pat(q, true));
        let field_patterns = |x: &mut Skim<true>| x.list(q, end, Ended::Whole, "`}`", |x, q| x.field_pat(q));
        let types = |x: &mut Skim<true>| x.list(q, end, Ended::Type, "`)`", |x, q| x.ty(q, true));
        let others: [&dyn Fn(&mut Skim<true>); 4] = [&fields, &patterns, &field_patterns, &types];
        if others.iter().any(|read| guard(|| read(&mut cut(self))).is_ok()) {
            return;
        }
        let is_field = self.tok(q + 1) == k::COLON;
        known(self, || {
            if is_field {
                fields(&mut cut(self))
            } else {
                values(&mut cut(self))
            }
        });
    }
    /// The group at `q`, which is not taken by a `cfg_select`. That may stand for code, a type or a pattern.
    #[cold]
    pub fn cut_group(&self, q: u32) {
        if !self.reads_cut(q) {
            return;
        }
        let end = q + self.tok(q).payload();
        let whole = |r: Result<u32, CompileError>| r.is_ok_and(|e| e == end);
        if whole(guard(|| cut(self).ty(q + 1, true))) || whole(guard(|| cut(self).pat(q + 1, true))) {
            return;
        }
        known(self, || cut(self).inside(q, In::Block));
    }
    /// The fragment of `kind` at `q`, which a macro takes and does not use.
    #[cold]
    pub fn unused(&self, q: u32, kind: u32) {
        known(self, || {
            let mut x = cut(self);
            let q = x.attrs(q);
            match kind {
                crate::mac::fr::ITEM => x.one_item(q, Around::Module),
                crate::mac::fr::TY => x.ty(q, true),
                crate::mac::fr::BLOCK => {
                    x.inside(q, In::Block);
                    q
                }
                _ => x.expr(q, false),
            }
        });
    }
    /// Is the text at `q` that of a file of this crate, and not of the library?
    pub fn reads_cut(&self, q: u32) -> bool {
        q < X0 && !crate::inside() && self.own(q)
    }
    /// The items that a `cfg` cuts out: a program has none of them, but they have to be Rust.
    pub fn cut_items(&self) -> Vec<(u32, Around)> {
        let mut l = std::mem::take(&mut *self.mac.cut.lock().unwrap());
        l.sort_unstable_by_key(|x| x.0);
        l.dedup_by_key(|x| x.0);
        l
    }
    pub fn check_cut(&self, (q, around): (u32, Around)) {
        known(self, || cut(self).one_item(q, around));
    }
}
/// The list of parameters at `<` does not end: fails where it should, if that is in the head of an item.
#[cold]
pub fn unclosed_params(g: &G, open: u32) {
    let items = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE, s::UNION];
    if open > 2 && (g.tok(open - 1) == kw(s::IMPL) || items.iter().any(|word| g.tok(open - 2).payload() == *word)) {
        cut(g).params(open);
    }
}
fn cut(g: &G) -> Skim<'_, true> {
    Skim {
        g,
        half: false,
        eq: false,
        halfo: false,
        cmp: false,
        groups: 0,
        lets: false,
        cut: true,
        broken: None,
    }
}
/// Features with syntax that this parser takes for wrong. Of all others it knows the syntax, or where to give up.
const UNREAD: [&str; 13] = [
    "const_block_items",
    "contracts",
    "contracts_internals",
    "default_field_values",
    "ergonomic_clones",
    "fn_delegation",
    "function_arg_const_generics",
    "gca_min_const_items",
    "generic_const_items",
    "guard_patterns",
    "pin_ergonomics",
    "try_blocks_heterogeneous",
    "unnamed_enum_variants",
];
/// Without the errors that say that something is not known here.
fn known<T>(g: &G, f: impl FnOnce() -> T) {
    if let Err(e) = guard(f) {
        if e.tok != 0 && !e.msg.starts_with("internal") && !UNREAD.iter().any(|name| g.feature(name)) {
            std::panic::resume_unwind(Box::new(e));
        }
    }
}

impl<const DEEP: bool> Skim<'_, DEEP> {
    /// Fails at syntax that needs `feature` and has not got it, in what is cut out: nobody else tells of it there.
    fn needs(&self, q: u32, what: &str, feature: &str) {
        if self.cut && !self.g.feature(feature) {
            fail(q, format!("{what} may only be used with a feature that is not stable"));
        }
    }
    /// The same if this parser does not know what may follow.
    fn unknown(&self, q: u32, what: &str, feature: &str) -> ! {
        self.needs(q, what, feature);
        give_up()
    }
    pub fn life(&self, q: u32) {
        if DEEP {
            self.g.life(q);
        }
    }
    /// `&0..5` is not clear.
    pub fn no_range(&self, mut q: u32, end: u32) {
        if self.t(q) == k::DOT2 && !self.bound_starts(q + 1) {
            return;
        }
        while q < end && self.t(q) != k::AT {
            if matches!(self.t(q), k::DOT2 | k::DOT2EQ) && self.t(q + 1) != half::DOT {
                fail(q, "the range pattern here has ambiguous interpretation");
            }
            q = if opens(self.t(q)) { self.group(q) } else { q + 1 };
        }
    }
    pub fn wrong(&self, q: u32, what: &str) -> ! {
        match follow::found(self.g, q) {
            // The texts are not together yet. What is found is added when the error is told.
            found if found == "``" => fail(q, format!("expected {what}")),
            found => fail(q, format!("expected {what}, found {found}")),
        }
    }
    /// At `q` is none of `ends`, nor what goes on with the thing that ends there. If that is on the line before, what
    /// is missing is told at its end.
    #[cold]
    fn missing(&self, q: u32, ended: Ended, ends: &[&'static str]) -> ! {
        follow::missing(self.g, q, ended, ends).raise()
    }
    fn close(&self, q: u32) -> u32 {
        q + self.g.tok(q).payload()
    }
    /// Is `q` on another line than the token before it?
    fn new_line(&self, q: u32) -> bool {
        self.g.place(q - 1).0 != self.g.place(q).0
    }

    /// Looks into the brackets that open at `q`.
    pub fn inside(&mut self, q: u32, what: In) {
        self.groups += 1;
        if self.groups > MOST {
            give_up();
        }
        let old = (self.half, self.eq, self.halfo, self.cmp);
        (self.half, self.eq, self.halfo) = (false, false, false);
        let (a, end) = (q + 1, self.close(q));
        match what {
            In::Exprs => self.list(a, end, Ended::Value, "`)`", |x, q| {
                let q = x.attrs(q);
                x.expr(q, false)
            }),
            In::Array => self.array(a, end),
            In::Index => {
                let e = self.expr(a, false);
                if e != end {
                    self.missing(e, Ended::Value, &["`]`"]);
                }
            }
            In::Block => self.block(a, end),
            In::Arms => self.arms(a, end),
            In::Fields => self.fields(a, end),
            In::Types => self.list(a, end, Ended::Type, "`)`", |x, q| x.ty(q, true)),
            In::ArrayType => {
                let e = self.ty(a, true);
                if e == end {
                    return self.back(old);
                }
                let e = self.expr(self.want(e, k::SEMI, "`;` or `]`"), false);
                if e != end {
                    self.missing(e, Ended::Value, &["`]`"]);
                }
            }
            In::FnTypes => self.list(a, end, Ended::Type, "`)`", |x, q| x.fn_type_param(q)),
            In::Pats => {
                let close = if self.t(q).kind() == k::LB { "`]`" } else { "`)`" };
                self.list(a, end, Ended::Pattern, close, |x, q| x.pat(q, true));
            }
            In::FieldPats => self.list(a, end, Ended::Whole, "`}`", |x, q| x.field_pat(q)),
        }
        self.back(old);
    }
    fn back(&mut self, old: (bool, bool, bool, bool)) {
        (self.half, self.eq, self.halfo, self.cmp) = old;
    }

    /// Things with commas between them.
    fn list(&mut self, mut q: u32, end: u32, kind: Ended, close: &'static str, one: impl Fn(&mut Self, u32) -> u32) {
        let first = q;
        while q < end {
            self.diff_marker(q);
            let start = q;
            q = one(self, q);
            if q == end {
                break;
            }
            if self.t(q) == k::SEMI && kind == Ended::Value {
                let begin = self.attrs(start);
                self.open_body(begin, q, end);
            }
            if self.t(q) != k::COMMA {
                // A first value in `[` may also have a `;` behind it.
                let is_array = start == first && kind == Ended::Value && close == "`]`";
                // For one of these it goes on as if it were a `,`.
                let is_like_comma = matches!(self.t(q), k::SEMI | k::DOT | k::LT);
                let next = q + is_like_comma as u32;
                let goes_on = next < end && guard(|| one(self, next)).is_ok();
                self.no_comma(first - 1, q, kind, close, (is_array, goes_on));
            }
            q += 1;
        }
    }
    fn array(&mut self, a: u32, end: u32) {
        if a == end {
            return;
        }
        let q = self.attrs(a);
        let e = self.expr(q, false);
        if self.t(e) != k::SEMI {
            return self.list(a, end, Ended::Value, "`]`", |x, q| {
                let q = x.attrs(q);
                x.expr(q, false)
            });
        }
        let e = self.expr(e + 1, false);
        if e != end {
            self.missing(e, Ended::Value, &["`]`"]);
        }
    }
    /// If a closure begins at `start`, the `;` at `semi` is meant to be in its body, which has no braces.
    #[cold]
    fn open_body(&mut self, start: u32, semi: u32, end: u32) {
        let body = crate::recover::behind_parameters(self.g, start, semi);
        if body == start {
            return;
        }
        // `|..| -> T {..}`
        let body = if self.t(body) == k::ARROW {
            self.ty(body + 1, false)
        } else {
            body
        };
        let mut after = semi;
        while after < end && self.t(after) == k::SEMI {
            let Ok(behind) = guard(|| {
                if after + 1 == end {
                    end
                } else {
                    self.statement(after + 1, end).0
                }
            }) else {
                after += 1;
                break;
            };
            // The statement has eaten its `;`, if any.
            after = if behind > after + 1 && self.t(behind - 1) == k::SEMI {
                behind - 1
            } else {
                behind
            };
        }
        follow::open_body(self.g, start, body, semi, after).raise();
    }
    /// What ends before `q` in a list, whose bracket is at `open`, has no `,` behind it. `goes_on`: is there another?
    #[cold]
    fn no_comma(
        &mut self,
        open: u32,
        q: u32,
        kind: Ended,
        close: &'static str,
        (is_array, goes_on): (bool, bool),
    ) -> ! {
        let mut ends = vec!["`,`", close];
        if kind == Ended::Whole {
            CompileError::new(q, "expected `,`")
                .unlabelled()
                .beside(open - 1, Extent::Path, "while parsing the fields for this pattern")
                .raise();
        }
        if kind == Ended::Type && self.t(q) == k::EQ && close == "`)`" {
            let extent = guard(|| self.expr(q + 1, false)).map_or(Extent::Token, Extent::UpTo);
            CompileError::new(q, "parameter defaults are not supported")
                .marking(extent)
                .raise();
        }
        if self.is(q - 1, s::SELF) && kind == Ended::Type {
            ends.push("`:`");
        }
        if is_array {
            ends.push("`;`");
            self.missing(q, kind, &ends);
        }
        let e = follow::missing(self.g, q, kind, &ends);
        if goes_on {
            e.beside(q - 1, Extent::Behind, definitions::MISSING).raise()
        } else {
            e.raise()
        }
    }
    fn fn_type_param(&mut self, q: u32) -> u32 {
        let mut q = self.attrs(q);
        if self.t(q) == k::DOT2 && self.t(q + 1) == half::DOT {
            return q + 2;
        }
        if self.is(q, s::MUT) {
            q += 1;
        }
        if (matches!(self.t(q).kind(), k::IDENT) || self.is(q, s::UNDERSCORE) || self.is(q, s::SELF))
            && self.t(q + 1) == k::COLON
        {
            q += 2;
        }
        let e = self.ty(q, true);
        // A pattern, which is told later.
        if self.t(e) == k::COLON {
            self.ty(e + 1, true)
        } else {
            e
        }
    }
    /// `[a::b]`, `[a = c]`, `[a(..)]` or one of these in `unsafe(..)` at `q`.
    pub fn attribute(&mut self, q: u32) {
        let end = self.close(q);
        if !self.is(q + 1, s::UNSAFE) {
            return self.of_attribute(q + 1, end, "one of `(`, `::`, `=`, `[`, `]`, or `{`");
        }
        if self.t(q + 2).kind() != k::LP {
            self.wrong(q + 2, "`(`");
        }
        let behind = self.group(q + 2);
        self.of_attribute(q + 3, behind - 1, "one of `(`, `)`, `::`, `=`, `[`, or `{`");
        if behind != end {
            self.wrong(behind, "`]`");
        }
    }
    /// From `p` to `end`; `next`: what may stand behind the path.
    fn of_attribute(&mut self, mut p: u32, end: u32, next: &str) {
        let close = if self.t(end).kind() == k::RP { "`)`" } else { "`]`" };
        if self.t(p).kind() == k::NTO {
            let (of, behind) = (self.nt(p), self.group(p));
            if of == fr::META && close == "`)`" {
                fail(p, "expected identifier, found metavariable");
            }
            if of == fr::META && behind != end {
                self.wrong(behind, close);
            }
            if of != fr::PATH {
                return;
            }
            p = behind;
        } else {
            p += (self.t(p) == k::PATH) as u32;
            loop {
                let t = self.t(p);
                if t.kind() != k::IDENT && !(t.kind() == k::KW && path_kw(t)) {
                    self.wrong(p, "identifier");
                }
                p += 1;
                if self.t(p) != k::PATH {
                    break;
                }
                p += 1;
            }
        }
        match self.t(p).kind() {
            _ if p == end => {}
            k::LP | k::LB | k::LC => {
                let behind = self.group(p);
                if behind != end {
                    self.wrong(behind, close);
                }
            }
            _ if self.t(p) == k::EQ => {
                if p + 1 == end {
                    self.wrong(end, "expression");
                }
                let e = self.expr(p + 1, false);
                if e != end {
                    self.missing(e, Ended::Value, &[close]);
                }
            }
            _ => self.wrong(p, next),
        }
    }
    fn field_pat(&mut self, q: u32) -> u32 {
        let mut q = self.attrs(q);
        if self.t(q) == k::DOT2 {
            return q + 1;
        }
        if self.t(q + 1) == k::COLON && matches!(self.t(q).kind(), k::IDENT | k::INT | k::INTBIG) {
            return self.pat(q + 2, true);
        }
        if self.is(q, s::BOX) {
            give_up();
        }
        if self.is(q, s::REF) {
            q += 1;
        }
        if self.is(q, s::MUT) {
            q += 1;
        }
        if self.t(q).kind() != k::IDENT {
            self.wrong(q, "identifier");
        }
        q += 1;
        if self.t(q) == k::AT {
            self.pat(q + 1, false)
        } else {
            q
        }
    }
    fn fields(&mut self, a: u32, end: u32) {
        let mut q = a;
        while q < end {
            q = self.attrs(q);
            if q == end {
                self.wrong(q, "identifier");
            }
            if self.t(q) == k::DOT2 {
                if q + 1 == end {
                    return;
                }
                q = self.expr(q + 1, false);
                if q != end {
                    self.wrong(q, "`}`");
                }
                return;
            }
            if !matches!(self.t(q).kind(), k::IDENT | k::INT | k::INTBIG) {
                self.wrong(q, "identifier");
            }
            let named = self.t(q).kind() == k::IDENT;
            q += 1;
            let has_value = self.t(q) == k::COLON;
            if has_value {
                q = self.expr(q + 1, false);
            } else if self.t(q) == k::EQ {
                self.wrong(q, "`:`");
            } else if !named {
                self.wrong(q, "`:`");
            }
            if q == end {
                return;
            }
            if self.t(q) != k::COMMA {
                let e = if has_value {
                    follow::missing(self.g, q, Ended::Value, &["`,`", "`}`"])
                } else {
                    follow::missing(self.g, q, Ended::Whole, &["`,`", "`:`", "`}`"])
                };
                let path = follow::path_start(self.g, a - 1);
                e.beside(path, Extent::Path, "while parsing this struct")
                    .beside(q - 1, Extent::Behind, "help: try adding a comma: `,`")
                    .raise();
            }
            q += 1;
        }
    }

    fn arms(&mut self, a: u32, end: u32) {
        let mut q = self.inner_attrs(a);
        while q < end {
            q = self.attrs(q);
            let start = q;
            if q == end {
                self.wrong(q, "pattern");
            }
            q = self.pat(q, true);
            if self.is(q, s::IF) {
                self.lets = true;
                q = self.expr(q + 1, false);
            }
            if q == end || self.t(q) == k::COMMA {
                fail(start, "`match` arm with no body");
            }
            if self.t(q) != k::FATARROW {
                self.wrong(q, "one of `=>`, `if`, or `|`");
            }
            q = self.arm_body(q + 1, end);
        }
    }
    fn arm_body(&mut self, q: u32, end: u32) -> u32 {
        let q = self.attrs(q);
        if self.at_block(q) {
            let e = self.block_like(q);
            if self.t(e) != k::DOT && self.t(e) != odd::QUEST {
                return e + (e < end && self.t(e) == k::COMMA) as u32;
            }
        }
        let e = self.expr(q, false);
        if e == end {
            return e;
        }
        if self.t(e) == k::COMMA {
            return e + 1;
        }
        let is_arm = guard(|| self.pat(e, true)).is_ok_and(|behind| self.t(behind) == k::FATARROW);
        if is_arm || self.new_line(e) {
            CompileError::new(e - 1, "expected `,` following `match` arm")
                .marking(Extent::Behind)
                .remark(Remark {
                    level: "help",
                    text: "missing a comma here to end this `match` arm".into(),
                    ways: vec![vec![Edit::behind(e - 1, ",")]],
                    ..Remark::default()
                })
                .raise();
        }
        self.missing(e, Ended::Value, &["`,`", "`}`"])
    }

    fn diff_marker(&self, q: u32) {
        if self.t(q) == k::SHL && self.t(q + 1) == k::SHL && self.t(q + 2) == k::SHL && self.t(q + 3) == k::LT {
            fail(q, "encountered diff marker");
        }
    }

    // ------------------------------------------------------------ syntax that is not stable: another check tells of it
    pub fn after_dot(&self, q: u32) {
        // Unstable ones, which this parser does not know.
        if [s::YIELD, s::USE, s::MATCH].iter().any(|word| self.is(q, *word)) {
            give_up();
        }
    }
    pub fn strange_operand(&self, q: u32) {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t == kw(s::BECOME) {
            self.unknown(q, "`become` expression", "explicit_tail_calls");
        }
        if t == kw(s::STATIC) {
            self.unknown(q, "coroutine syntax", "coroutines");
        }
        if t == kw(s::DO) {
            self.unknown(q, "`do yeet` expression", "yeet_expr");
        }
        if t == kw(s::FOR) && u == k::LT
            || t == kw(s::MOVE) && u.kind() == k::LP
            || t == kw(s::TRY) && u.kind() != k::LC
        {
            give_up();
        }
        if t == tok(k::IDENT, s::BUILTIN) && u == k::HASH {
            give_up();
        }
    }
    pub fn strange_for(&self, q: u32) {
        if self.is(q + 1, s::AWAIT) || self.t(q + 1) == k::LT {
            give_up();
        }
    }
    pub fn strange_pattern(&self, q: u32) {
        if self.is(q, s::MUT) && self.is(q + 1, s::REF) || self.is(q, s::BOX) || self.t(q) == k::BANG {
            give_up();
        }
    }
    pub fn strange_type(&self, q: u32) {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t == k::DOT2 {
            self.unknown(q, "return type notation", "return_type_notation");
        }
        if t == kw(s::UNSAFE) && u == k::LT {
            self.unknown(q, "unsafe binder type", "unsafe_binders");
        }
        // `safe fn()` is no type, but rustc tells so only of what is there.
        let is_safe_fn = t.kind() == k::IDENT && self.g.name(t.payload()) == "safe" && u.kind() == k::KW;
        if t == kw(s::TYPEOF) || t.kind() == k::LP && u == k::DOT2 || is_safe_fn {
            give_up();
        }
    }
    /// An argument in `<..>`, or `Name<..> = Type`.
    pub fn deep_arg(&mut self, q: u32) -> u32 {
        let e = self.ty(q, false);
        if self.eats_eq(e) {
            return self.const_arg_or_type(e + 1);
        }
        if self.t(e) == k::COLON {
            self.bounds_or_none(e + 1)
        } else {
            e
        }
    }

    fn inner_attrs(&mut self, mut q: u32) -> u32 {
        while self.t(q) == k::HASH && self.t(q + 1) == k::BANG && self.t(q + 2).kind() == k::LB {
            self.attribute(q + 2);
            q = self.group(q + 2);
        }
        q
    }
    fn block(&mut self, a: u32, end: u32) {
        let mut q = self.inner_attrs(a);
        // `{ field: value }` and `{ 1, 2 }`
        if self.t(q).kind() == k::IDENT && self.t(q + 1) == k::COLON {
            let e = self.expr(q + 2, false);
            if e == end || self.t(e) == k::COMMA {
                fail(a - 1, "struct literal body without path");
            }
        }
        let block = Statements { open: a - 1, first: q, end };
        while q < end {
            if self.t(q) == k::SEMI {
                q += 1;
                continue;
            }
            if self.broken.is_none() {
                q = self.one_of_block(q, &block);
                continue;
            }
            let known = self.broken.as_ref().map_or(0, Vec::len);
            match guard(|| self.one_of_block(q, &block)) {
                Ok(next) => q = next,
                Err(e) if e.tok == 0 => e.raise(),
                Err(error) => {
                    let broken = self.broken.get_or_insert_default();
                    broken.truncate(known);
                    if ends_reading(&error) {
                        broken.push(Broken { error, from: q, to: end });
                    }
                    (self.half, self.eq, self.halfo, self.lets) = (false, false, false, false);
                    return;
                }
            }
        }
    }
    /// One statement at `from` with its `;`, in the block `a..end` whose first one is at `start`: where the next
    /// begins.
    fn one_of_block(&mut self, from: u32, block: &Statements) -> u32 {
        let end = block.end;
        self.diff_marker(from);
        let (q, whole) = self.statement(from, end);
        if whole {
            return q;
        }
        if q == end {
            let begin = self.attrs(from);
            if !self.is(begin, s::LET) {
                return q;
            }
        }
        if self.t(q) == k::SEMI {
            return q + 1;
        }
        if from == block.first && self.t(q) == k::COMMA && !self.is(from, s::LET) {
            fail(block.open, "this is a block expression, not an array");
        }
        let (ended, ends) = self.end_of_statement(from);
        let e = self.no_semicolon(q, ended, ends);
        match ended {
            _ if e.tok != q => e.raise(),
            Ended::Value => self.missing_dot(q, e).raise(),
            Ended::Type => {
                let colon = (from..q).find(|p| self.t(*p) == k::COLON).unwrap_or(from);
                let name = match self.t(colon - 1).kind() {
                    k::IDENT => format!("`{}`", self.g.name(self.t(colon - 1).payload())),
                    _ => "the binding".into(),
                };
                e.beside(colon, Extent::Token, format!("while parsing the type for {name}"))
                    .raise();
            }
            _ => e.raise(),
        }
    }
    /// What the statement at `from` ends with, which lacks its `;`, and what else might be there.
    #[cold]
    fn end_of_statement(&mut self, from: u32) -> (Ended, &'static [&'static str]) {
        let q = self.attrs(from);
        if !self.is(q, s::LET) {
            return (Ended::Value, &["`;`", "`}`"]);
        }
        let mut q = self.pat(q + 1, true);
        let is_name = self.t(q - 1).kind() == k::IDENT;
        let has_type = self.t(q) == k::COLON;
        if has_type {
            q = self.ty(q + 1, true);
        }
        if self.eats_eq(q) {
            (Ended::Value, &["`;`", "`else`"])
        } else if has_type {
            (Ended::Type, &["`;`", "`=`"])
        } else if is_name {
            (Ended::Whole, &["`:`", "`;`", "`=`", "`@`", "`|`"])
        } else {
            (Ended::Whole, &["`:`", "`;`", "`=`", "`|`"])
        }
    }
    /// The statement at `q` ends there without a `;`. If something new begins behind it, that is told at its end.
    fn no_semicolon(&self, q: u32, ended: Ended, ends: &[&'static str]) -> CompileError {
        let t = self.t(q);
        let begins = begins_expr(t) && !matches!(t.kind(), k::HASH)
            || t.kind() == k::HASH && self.t(q + 1).kind() == k::LB
            || self.item_at(q)
            || t.kind() == k::RC;
        let goes_on = |t: u32| t.kind() == k::RC || begins_expr(t) && t != k::COLON;
        if t == k::COLON && self.new_line(q + 1) && goes_on(self.t(q + 1)) {
            return CompileError::new(q, "statements are terminated with a semicolon")
                .unlabelled()
                .remark(Remark {
                    level: "help",
                    text: "use a semicolon instead".into(),
                    ways: vec![vec![Edit { from: q, to: q + 1, is_behind: false, with: ";".into() }]],
                    ..Remark::default()
                });
        }
        if begins && self.new_line(q) && !ends.contains(&"`,`") {
            return CompileError::new(q - 1, format!("expected `;`, found {}", follow::found(self.g, q)))
                .marking(Extent::Behind)
                .label("help: add `;` here")
                .beside(q, Extent::Token, "unexpected token");
        }
        follow::missing(self.g, q, ended, ends)
    }
    /// `e`, where a statement does not go on with the word at `q`: perhaps a `.` is missing before it.
    #[cold]
    fn missing_dot(&self, q: u32, e: CompileError) -> CompileError {
        let (last, word) = (self.t(q - 1), self.t(q));
        let is_word = word == kw(s::AWAIT)
            || word.kind() == k::IDENT && !self.g.name(word.payload()).starts_with(|c: char| c.is_uppercase());
        let has_value = last == kw(s::AWAIT) || matches!(last.kind(), k::IDENT | k::RP) || last == odd::QUEST;
        if !is_word || !has_value {
            return e;
        }
        let what = match self.t(q + 1).kind() {
            k::LP => "you might have meant to write a method call",
            _ if matches!(self.t(q + 1), k::SEMI | k::DOT | odd::QUEST) => {
                "you might have meant to write a field access"
            }
            _ => return e,
        };
        e.remark(Remark {
            level: "help",
            text: what.into(),
            ways: vec![vec![Edit { from: q, to: q, is_behind: true, with: ".".into() }]],
            ..Remark::default()
        })
    }
    /// The end of a statement, and whether it needs no `;`.
    fn statement(&mut self, from: u32, end: u32) -> (u32, bool) {
        let q = self.attrs(from);
        if q == end {
            fail(from, "expected statement after outer attribute");
        }
        let q = q + (self.is(q, s::SUPER) && self.is(q + 1, s::LET)) as u32;
        if self.is(q, s::LET) {
            return (self.let_statement(q + 1), false);
        }
        if self.item_at(q) {
            return (self.one_item(q, Around::Module), true);
        }
        self.macro_rules_without_bang(q);
        if matches!(self.t(q).kind(), k::IDENT | k::MACID | k::PATH) || path_kw(self.t(q)) {
            let p = self.path(q, false);
            if self.g.tok(p - 1).kind() == k::IDENT && self.t(p) == k::BANG && self.t(p + 1).kind() == k::IDENT {
                self.wrong(p + 1, "one of `(`, `[`, or `{`");
            }
            if self.g.tok(p - 1).kind() == k::MACID && self.t(p) == k::BANG && self.t(p + 1).kind() == k::LC {
                let e = self.group(p + 1);
                if self.t(e) != k::DOT && self.t(e) != odd::QUEST {
                    return (e, true);
                }
            }
        }
        if self.at_block(q) {
            let e = self.block_like(q);
            if self.t(e) != k::DOT && self.t(e) != odd::QUEST {
                return (e, true);
            }
        }
        (self.expr(q, false), false)
    }
    fn let_statement(&mut self, q: u32) -> u32 {
        let mut q = self.pat(q, true);
        if self.t(q) == k::COLON {
            q = self.ty(q + 1, true);
        }
        if !self.eats_eq(q) {
            return q;
        }
        q = self.expr(q + 1, false);
        if self.is(q, s::ELSE) {
            self.body(q + 1)
        } else {
            q
        }
    }

    // ------------------------------------------------------------ items
    /// Does an item begin at `q`, behind its attributes?
    fn item_at(&self, q: u32) -> bool {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t.kind() == k::MACID {
            return t.payload() == s::MACRO_RULES && self.t(q + 2).kind() == k::IDENT;
        }
        let item = |t: u32| {
            t.kind() == k::KW
                && matches!(
                    t.payload(),
                    s::FN
                        | s::UNSAFE
                        | s::EXTERN
                        | s::STATIC
                        | s::CONST
                        | s::TRAIT
                        | s::IMPL
                        | s::TYPE
                        | s::ASYNC
                        | s::MOD
                )
        };
        if t.kind() == k::IDENT {
            let name = self.g.name(t.payload());
            return t == UNI && u.kind() == k::IDENT
                || self.g.gen_fn(q)
                || matches!(name, "safe" | "default") && item(u)
                || name == "auto" && u == kw(s::TRAIT);
        }
        if t.kind() != k::KW {
            return false;
        }
        match t.payload() {
            s::PUB | s::FN | s::STRUCT | s::ENUM | s::MOD | s::USE | s::TYPE | s::TRAIT | s::IMPL | s::EXTERN => true,
            s::STATIC => !matches!(u, k::OR | k::OROR) && u != kw(s::MOVE),
            s::MACRO => u.kind() == k::IDENT,
            s::UNSAFE => u.kind() != k::LC,
            s::ASYNC => u == kw(s::FN) || u == kw(s::UNSAFE) || u == kw(s::EXTERN) || u == GENI && self.g.gen_fn(q + 1),
            s::CONST => {
                u.kind() != k::LC
                    && !matches!(u, k::OR | k::OROR)
                    && u != kw(s::MOVE)
                    && !(u == kw(s::ASYNC) && !self.g.item_at(q + 1))
            }
            _ => false,
        }
    }
    fn items(&mut self, mut q: u32, end: u32, around: Around) {
        // A crate and the file of a module have no bracket.
        let open = (around != Around::Module).then(|| q - 1);
        q = self.inner_attrs(q);
        while q < end {
            self.diff_marker(q);
            // An error of its own, that is told later.
            if self.t(q) == k::SEMI {
                if let Some(open) = open {
                    definitions::non_item(self.g, open, q).raise();
                }
                q += 1;
                continue;
            }
            let from = q;
            q = self.attrs(q);
            if q == end {
                fail(from, "expected item after attributes");
            }
            let start = q;
            q = guard(|| self.one_item(q, around)).unwrap_or_else(|e| match open {
                None if e.tok == start && e.msg.starts_with("expected item, found") => e
                    .note(
                        "for a full list of items that can appear in modules, see \
                         <https://doc.rust-lang.org/reference/items.html>",
                    )
                    .raise(),
                None => e.raise(),
                Some(open) if e.tok == start && e.msg.starts_with("expected item, found") => {
                    definitions::non_item(self.g, open, start).raise()
                }
                _ => self.in_list(start, end, e).raise(),
            });
        }
    }
    /// `e`, an error in the item at `start` of a trait, impl or `extern` block that ends at `end`: `rustc` reads on
    /// behind the block then, if the item itself was wrong and nothing in its brackets.
    #[cold]
    fn in_list(&self, start: u32, end: u32, e: CompileError) -> CompileError {
        // These end only the item.
        let is_told = |more: &More| {
            more.extent == Some(Extent::Behind) || more.beside.iter().any(|x| x.label == "while parsing this `fn`")
        };
        let is_behind = e.more.as_deref().is_some_and(is_told);
        let mut q = start;
        while q < e.tok {
            q = if opens(self.t(q)) { self.group(q) } else { q + 1 };
        }
        if is_behind || q != e.tok || !e.msg.starts_with("expected ") || e.msg.starts_with("expected item") {
            return e;
        }
        let mut open = end;
        while self.close(open) != end || !opens(self.t(open)) {
            open -= 1;
        }
        e.beside(open, Extent::Token, "while parsing this item list starting here")
            .beside(end, Extent::Token, "the item list ends here")
    }
    fn one_item(&mut self, from: u32, around: Around) -> u32 {
        let mut q = self.vis(from);
        self.no_default(q);
        q = self.impl_restriction(q);
        let t = self.t(q);
        if matches!(t.kind(), k::MACID | k::PATH) || t.kind() == k::IDENT && self.t(q + 1) == k::PATH || path_kw(t) {
            return self.item_call(q);
        }
        if !self.item_at(q) {
            self.no_item(q);
        }
        if self.is(q, s::EXTERN) && self.is(q + 1, s::CRATE) {
            return self.extern_crate(q + 2);
        }
        // `const` names a constant, unless another word of a fn or trait follows.
        let start = q;
        loop {
            let (t, u) = (self.t(q), self.t(q + 1));
            let word = t.kind() == k::IDENT
                && matches!(self.g.name(t.payload()), "safe" | "default" | "auto")
                && u.kind() == k::KW;
            if word || t == kw(s::UNSAFE) || t == kw(s::ASYNC) || t == GENI && self.g.gen_fn(q) {
                q += 1;
                continue;
            }
            if t == kw(s::CONST)
                && (u == GENI && self.g.gen_fn(q + 1)
                    || u == tok(k::IDENT, s::AUTO) && self.is(q + 2, s::TRAIT)
                    || u.kind() == k::KW
                        && matches!(u.payload(), s::FN | s::UNSAFE | s::ASYNC | s::EXTERN | s::TRAIT | s::IMPL))
            {
                q += 1;
                continue;
            }
            if t == kw(s::EXTERN) {
                q += 1;
                if self.t(q).kind() == k::STR {
                    q = self.behind(q, self.t(q));
                }
                if self.t(q).kind() == k::LC {
                    if around != Around::Module {
                        self.belongs(start, s::EXTERN, around);
                    }
                    self.items(q + 1, self.close(q), Around::Extern);
                    return self.group(q);
                }
                continue;
            }
            break;
        }
        let t = self.t(q);
        if t.kind() != k::KW && t != UNI {
            self.wrong(q, if q > start { "`fn`" } else { "item" });
        }
        let end = match t.payload() {
            s::FN => self.function(q + 1, around),
            s::STRUCT | s::UNION => self.structure(q + 1),
            s::ENUM => self.enumeration(q + 1),
            s::USE => {
                let e = self.use_tree(q + 1);
                self.semicolon(e, Ended::Import, &[])
            }
            s::MOD => self.module(q + 1),
            s::TYPE => self.alias(q + 1),
            s::CONST | s::STATIC => self.constant(q, start),
            s::TRAIT => self.trait_(q + 1),
            s::IMPL => self.implementation(q + 1),
            s::MACRO => {
                let mut q = self.name(q + 1);
                if self.t(q).kind() == k::LP {
                    q = self.group(q);
                }
                if self.t(q).kind() != k::LC {
                    self.wrong(q, "one of `(` or `{`");
                }
                self.group(q)
            }
            _ => self.wrong(q, "item"),
        };
        // The rest of it has to be right first.
        self.belongs(q, t.payload(), around);
        end
    }
    /// Skips `impl(in path)` at `q`, before a trait: only there it may be implemented.
    fn impl_restriction(&mut self, q: u32) -> u32 {
        if !self.is(q, s::IMPL) || self.t(q + 1).kind() != k::LP {
            return q;
        }
        let e = self.group(q + 1);
        let t = self.t(e);
        let is_trait = [s::TRAIT, s::UNSAFE, s::CONST].iter().any(|word| t == kw(*word))
            || t == tok(k::IDENT, s::AUTO) && self.is(e + 1, s::TRAIT);
        if !is_trait {
            return q;
        }
        let is_place = [s::CRATE, s::SELF, s::SUPER].iter().any(|word| self.is(q + 2, *word));
        if !self.is(q + 2, s::IN) && !(is_place && self.t(q + 3) == k::RP) {
            // Told by rustc in words of its own.
            give_up();
        }
        self.needs(q, "an `impl` restriction", "impl_restriction");
        e
    }
    /// Only some items may be `default`.
    fn no_default(&self, q: u32) {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t.kind() != k::IDENT || self.g.name(t.payload()) != "default" {
            return;
        }
        let what = match u.kind() {
            k::KW => match u.payload() {
                s::USE => "a `use` import",
                s::STATIC => "a static item",
                s::MOD => "a module",
                s::ENUM => "an enum",
                s::STRUCT => "a struct",
                s::TRAIT => "a trait",
                s::EXTERN if self.is(q + 2, s::CRATE) => "an extern crate",
                _ => return,
            },
            _ if u == UNI && self.t(q + 2).kind() == k::IDENT => "a union",
            _ => return,
        };
        fail(q, format!("{what} cannot be `default`"));
    }
    /// Fails if the item with the word `name` at `q` may not be in a trait, an impl or an `extern` block.
    fn belongs(&self, q: u32, name: u32, around: Around) {
        if around == Around::Module {
            return;
        }
        let what = match name {
            s::STATIC if around != Around::Extern => fail(q, "associated `static` items are not allowed"),
            s::CONST if around == Around::Extern => fail(q, "extern items cannot be `const`"),
            s::USE => "`use` import",
            s::MOD => "module",
            s::ENUM => "enum",
            s::STRUCT => "struct",
            s::UNION => "union",
            s::TRAIT => "trait",
            s::IMPL => "implementation",
            s::EXTERN => "extern block",
            s::MACRO => "macro definition",
            _ => return,
        };
        fail(
            q,
            format!(
                "{what} is not supported in {}",
                if around == Around::Extern {
                    "`extern` blocks"
                } else {
                    "`trait`s or `impl`s"
                }
            ),
        );
    }
    /// Neither a call nor the word of an item is at `q`.
    fn no_item(&self, q: u32) -> ! {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t == kw(s::FINAL) {
            self.unknown(q, "`final` on trait functions", "final_associated_functions");
        }
        if t.kind() == k::IDENT && matches!(u.kind(), k::IDENT | k::KW | k::PATH) {
            self.macro_rules_without_bang(q);
            give_up();
        }
        if t.kind() != k::IDENT {
            self.wrong(q, "item");
        }
        if u.kind() == k::LP {
            fail(q, "missing `fn` for function definition");
        }
        self.macro_rules_without_bang(q);
        self.wrong(q + 1, "one of `!` or `::`")
    }
    /// Fails if `macro_rules name {` is at `q`.
    fn macro_rules_without_bang(&self, q: u32) {
        let is_word = self.t(q).kind() == k::IDENT && self.g.name(self.t(q).payload()) == "macro_rules";
        if !is_word || self.t(q + 1).kind() != k::IDENT || !opens(self.t(q + 2)) {
            return;
        }
        CompileError::new(q, "expected `!` after `macro_rules`")
            .unlabelled()
            .remark(Remark {
                level: "help",
                text: "add a `!`".into(),
                ways: vec![vec![Edit::behind(q, "!")]],
                ..Remark::default()
            })
            .raise();
    }
    fn item_call(&mut self, q: u32) -> u32 {
        let start = q;
        let mut q = self.path(q, false);
        if self.g.tok(q - 1).kind() != k::MACID {
            self.wrong(q, "one of `!` or `::`");
        }
        q += 1;
        if self.t(q).kind() == k::IDENT && self.g.tok(start) == tok(k::MACID, s::MACRO_RULES) {
            q += 1;
        }
        if !matches!(self.t(q).kind(), k::LP | k::LB | k::LC) {
            self.wrong(q, "one of `(`, `[`, or `{`");
        }
        let open = q;
        q = self.group(q);
        if self.t(open).kind() == k::LC {
            q
        } else if self.t(q) == k::SEMI {
            q + 1
        } else {
            follow::call_without_semicolon(self.g, open).raise()
        }
    }
    /// The `;` at the end of an item. What else might be there: `ends`, and what goes on with `ended`.
    fn semicolon(&self, q: u32, ended: Ended, ends: &[&'static str]) -> u32 {
        if self.t(q) != k::SEMI {
            let e = self.no_semicolon(q, ended, &[&["`;`"], ends].concat());
            if ended == Ended::Import && self.t(q - 1) == k::STAR && e.tok == q {
                e.note("the wildcard token must be last on the path").raise();
            }
            e.raise();
        }
        q + 1
    }
    fn name(&self, q: u32) -> u32 {
        if !matches!(self.t(q).kind(), k::IDENT | k::MACID) {
            self.wrong(q, "identifier");
        }
        q + 1
    }
    fn extern_crate(&mut self, q: u32) -> u32 {
        if !self.is(q, s::SELF) && self.t(q).kind() != k::IDENT {
            self.wrong(q, "identifier");
        }
        let mut q = q + 1;
        if self.is(q, s::AS) {
            q = if self.is(q + 1, s::UNDERSCORE) {
                q + 2
            } else {
                self.name(q + 1)
            };
        }
        let ends: &[_] = if self.is(q - 2, s::AS) { &[] } else { &["`as`"] };
        self.semicolon(q, Ended::Whole, ends)
    }
    fn module(&mut self, q: u32) -> u32 {
        let q = self.name(q);
        if self.t(q) == k::SEMI {
            return q + 1;
        }
        if self.t(q).kind() != k::LC {
            self.no_semicolon(q, Ended::Whole, &["`;`", "`{`"]).raise();
        }
        self.items(q + 1, self.close(q), Around::Module);
        self.group(q)
    }
    fn use_tree(&mut self, mut q: u32) -> u32 {
        if self.t(q) == k::PATH {
            q += 1;
        }
        loop {
            let t = self.t(q);
            if t == k::STAR {
                return q + 1;
            }
            if t.kind() == k::LC {
                let end = self.close(q);
                self.list(q + 1, end, Ended::Import, "`}`", |x, q| x.use_tree(q));
                return end + 1;
            }
            if t.kind() != k::IDENT && !path_kw(t) {
                self.wrong(q, "identifier");
            }
            q += 1;
            if self.is(q, s::AS) {
                return if self.is(q + 1, s::UNDERSCORE) {
                    q + 2
                } else {
                    self.name(q + 1)
                };
            }
            if self.t(q) != k::PATH {
                return q;
            }
            q += 1;
        }
    }
    /// `<T: A, const N: usize>`, if there are any.
    fn generics(&mut self, q: u32) -> u32 {
        if self.t(q) == k::LT {
            self.params(q)
        } else {
            q
        }
    }
    /// The same, also behind `for`. Each may have a default here.
    pub fn params(&mut self, q: u32) -> u32 {
        let mut q = self.lt(q);
        while !matches!(self.t(q), k::GT | k::SHR | k::GE | k::SHREQ) {
            q = self.attrs(q);
            let (t, start) = (self.t(q), q);
            if t.kind() == k::LIFE {
                self.life(q);
                q += 1;
                if self.t(q) == k::COLON {
                    q += 1;
                    while self.t(q).kind() == k::LIFE {
                        q += 1;
                        if self.t(q) != k::PLUS {
                            break;
                        }
                        q += 1;
                    }
                }
            } else if t == kw(s::CONST) {
                q = self.want(self.name(q + 1), k::COLON, "`:`");
                q = self.ty(q, false);
                if self.t(q) == k::EQ {
                    q = self.const_arg(q + 1);
                }
            } else if t.kind() == k::IDENT {
                q += 1;
                if self.t(q) == k::COLON {
                    q = self.bounds_or_none(q + 1);
                }
                if self.eats_eq(q) || self.t(q) == k::ADDEQ {
                    q = self.ty(q + 1, false);
                }
            } else {
                self.wrong(q, "one of `#`, `>`, `const`, identifier, or lifetime");
            }
            if self.t(q) == k::COMMA {
                q += 1;
            } else if !matches!(self.t(q), k::GT | k::SHR | k::GE | k::SHREQ) {
                self.after_param(start, q);
            }
        }
        self.gt(q)
    }
    /// The parameter at `start` ends before `q`, where there is neither `,` nor `>`.
    #[cold]
    fn after_param(&self, start: u32, q: u32) -> ! {
        let kind = self.t(start).kind();
        let is_const = self.t(start) == kw(s::CONST);
        let has_default = (start..q).any(|at| self.t(at) == k::EQ);
        let has_bounds = !is_const && !has_default && self.t(start + 1) == k::COLON;
        let is_bare = q == start + 1;
        let last = self.t(q - 1);
        if is_bare && kind == k::IDENT && self.t(start - 1) == k::LT && self.t(start - 2) == kw(s::IMPL) {
            // `impl <X as Trait>::Type`
            self.wrong(q, "one of `!`, `(`, `+`, `::`, `<`, `>`, or `as`");
        }
        if has_bounds && kind != k::LIFE && matches!(last, k::COLON | k::PLUS) {
            let bound = "`?`, `[`, `async`, `const`, `for`, `use`, `~`, lifetime, or path";
            self.wrong(q, &format!("one of `!`, `(`, `,`, `=`, `>`, {bound}"));
        }
        let is_path = !is_bare && kind != k::LIFE && !(is_const && has_default);
        let (ends_in_name, ends_in_args) = (is_path && last.kind() == k::IDENT, is_path && last == k::GT);
        // `Fn(A)`, and what it gives.
        let ends_in_inputs = has_bounds && kind != k::LIFE && last == k::RP;
        let is_result = has_bounds && ends_in_name && self.t(q - 2) == k::ARROW;
        let is_pointer = ends_in_name && matches!(self.t(q - 2).kind(), k::AND | k::LIFE);
        let next = [
            ("`!`", (!has_bounds || is_result) && (ends_in_name || ends_in_args)),
            ("`(`", ends_in_name),
            ("`+`", !is_bare && !is_pointer && (has_bounds || ends_in_name || ends_in_args)),
            ("`,`", true),
            ("`->`", ends_in_inputs),
            ("`::`", ends_in_name || ends_in_args || ends_in_inputs),
            ("`:`", is_bare),
            ("`<`", ends_in_name),
            ("`=`", kind != k::LIFE && !has_default),
            ("`>`", true),
        ];
        let may: Vec<&str> = next.iter().filter(|(_, may)| *may).map(|(text, _)| *text).collect();
        self.wrong(q, &follow::listed(&may));
    }
    fn const_arg(&mut self, q: u32) -> u32 {
        let t = self.t(q);
        match t.kind() {
            k::LC => self.body(q),
            k::MINUS => q + 2,
            k::INT..=k::BSTR => self.behind(q, t),
            _ if literal(t) => q + 1,
            _ => self.path(q, true),
        }
    }
    /// The value of an associated type or constant.
    pub fn const_arg_or_type(&mut self, q: u32) -> u32 {
        let t = self.t(q);
        if t.kind() == k::LIFE {
            // `'static + Trait` begins a type, though not a right one.
            if self.cut && self.t(q + 1) == k::PLUS {
                return self.bounds(q);
            }
            fail(q, "lifetimes are not permitted in this context");
        }
        if literal(t) || matches!(t.kind(), k::LC | k::MINUS) {
            self.needs(q, "the value of an associated constant as a bound", "gca_min_const_items");
            self.const_arg(q)
        } else {
            self.ty(q, true)
        }
    }
    fn bounds_or_none(&mut self, q: u32) -> u32 {
        if self.bound(q) || self.modifier(q) {
            self.bounds(q)
        } else {
            q
        }
    }
    pub fn modifier(&self, q: u32) -> bool {
        let t = self.t(q);
        t == odd::TILDE
            || t == kw(s::CONST)
            || t == kw(s::ASYNC)
            || t.kind() == k::LB
            || t == kw(s::USE)
            || t == k::BANG
    }
    /// A bound, with what may stand before the trait.
    pub fn deep_bound(&mut self, mut q: u32) -> u32 {
        let from = q;
        if self.t(q).kind() == k::LP {
            let e = self.bounds(q + 1);
            if e != self.close(q) {
                self.wrong(e, "`)`");
            }
            return e + 1;
        }
        if self.is(q, s::USE) {
            return self.args(q + 1);
        }
        let binder = self.is(q, s::FOR);
        if binder {
            q = self.params(q + 1);
        }
        let mut konst = false;
        if self.t(q).kind() == k::LB && self.is(q + 1, s::CONST) {
            konst = true;
            q = self.group(q);
        }
        if self.t(q) == odd::TILDE {
            q += 1;
        }
        if self.is(q, s::CONST) {
            konst = true;
            q += 1;
        }
        if self.is(q, s::ASYNC) {
            self.needs(q, "an `async` bound", "async_trait_bounds");
            q += 1;
        }
        if matches!(self.t(q), odd::QUEST | k::BANG) {
            if self.t(q + 1).kind() == k::LIFE {
                fail(q, "`?` may only modify trait bounds, not lifetime bounds");
            }
            if binder {
                fail(from, "`for<...>` binder not allowed with `?` trait polarity modifier");
            }
            if konst {
                fail(from, "`[const]` trait not allowed with `?` trait polarity modifier");
            }
            q += 1;
        }
        if self.is(q, s::FOR) {
            q = self.params(q + 1);
        }
        self.path(q, true)
    }
    /// The predicates behind `where`.
    fn wheres(&mut self, q: u32, tuple: bool) -> u32 {
        if !self.is(q, s::WHERE) {
            return q;
        }
        let start = q;
        let mut q = q + 1;
        loop {
            let t = self.t(q);
            if t.kind() == k::LIFE {
                q = self.want(q + 1, k::COLON, "`:`");
                while self.t(q).kind() == k::LIFE {
                    q += 1;
                    if self.t(q) != k::PLUS {
                        break;
                    }
                    q += 1;
                }
            } else if t == k::HASH {
                self.unknown(q, "attributes in `where` clauses", "where_clause_attrs");
            } else if begins_type(t) {
                if tuple && t.kind() == k::LP && self.t(self.group(q)) == k::SEMI {
                    fail(start, "where clauses are not allowed before tuple struct bodies");
                }
                if self.is(q, s::FOR) {
                    q = self.params(q + 1);
                }
                q = self.ty(q, false);
                if self.t(q) == k::EQEQ || self.t(q) == k::EQ {
                    fail(q, "general type equality constraints are not supported");
                }
                q = self.bounds_or_none(self.want(q, k::COLON, "`:`"));
            } else {
                return q;
            }
            if self.t(q) != k::COMMA {
                return q;
            }
            q += 1;
        }
    }
    fn function(&mut self, q: u32, around: Around) -> u32 {
        let name = q;
        let q = self.generics(self.name(q));
        if self.t(q).kind() != k::LP {
            self.wrong(q, "one of `(` or `<`");
        }
        // Before 2018 the parameters of a trait's fn need no names.
        let types = around == Around::Trait && self.g.edition_of(q) == "2015";
        self.list(q + 1, self.close(q), Ended::Type, "`)`", |x, q| x.parameter(q, types));
        let mut q = self.group(q);
        let mut ended = Ended::Whole;
        let mut ends = vec!["`->`", "`where`", "`{`"];
        if self.t(q) == k::ARROW {
            q = self.ty(q + 1, true);
            ended = Ended::Type;
            ends.remove(0);
        }
        if self.is(q, s::WHERE) {
            q = self.wheres(q, false);
            (ended, ends) = (Ended::Bounds, vec!["`,`", "`{`"]);
        }
        if self.t(q) == k::SEMI {
            return q + 1;
        }
        if self.t(q).kind() != k::LC {
            let e = if matches!(around, Around::Trait | Around::Extern) {
                ends.push("`;`");
                self.no_semicolon(q, ended, &ends)
            } else {
                follow::missing(self.g, q, ended, &ends)
            };
            if self.t(q).kind() == k::RC && e.tok == q {
                e.beside(name, Extent::Token, "while parsing this `fn`").raise();
            }
            e.raise();
        }
        self.body(q)
    }
    fn parameter(&mut self, q: u32, types: bool) -> u32 {
        let q = self.attrs(q);
        let mut p = q;
        if self.t(p) == k::AND {
            p += 1;
            if self.t(p).kind() == k::LIFE {
                p += 1;
            }
            if self.t(p).kind() == k::IDENT && (self.is(p + 1, s::CONST) || self.is(p + 1, s::MUT)) {
                give_up();
            }
        }
        if self.is(p, s::MUT) {
            p += 1;
        }
        if self.is(p, s::SELF) && self.t(p + 1) != k::PATH {
            return if self.t(p + 1) == k::COLON {
                self.ty(p + 2, true)
            } else {
                p + 1
            };
        }
        if self.t(q) == k::DOT2 && self.t(q + 1) == half::DOT {
            return q + 2;
        }
        if self.is(q, s::CONST) && self.t(q + 1).kind() == k::IDENT {
            fail(q, "function arg const generics are experimental");
        }
        if types {
            let mut p = q;
            while matches!(self.t(p), k::AND | k::ANDAND) || self.is(p, s::MUT) {
                p += 1;
            }
            if !(matches!(self.t(p).kind(), k::IDENT) || self.is(p, s::UNDERSCORE)) || self.t(p + 1) != k::COLON {
                let end = self.ty(q, true);
                if matches!(self.t(end), k::COMMA | k::RP) {
                    return end;
                }
                // Another pattern is an error too, but not one of syntax.
            }
        }
        let e = if self.t(q) == k::OR { q } else { self.pat(q, false) };
        if self.t(e) == k::OR {
            fail(q, "function parameters require top-level or-patterns in parentheses");
        }
        if self.t(e) != k::COLON {
            self.wrong(e, "one of `:`, `@`, or `|`");
        }
        if self.t(e + 1) == k::DOT2 && self.t(e + 2) == half::DOT {
            return e + 3;
        }
        self.ty(e + 1, true)
    }
    fn structure(&mut self, q: u32) -> u32 {
        let name = q;
        let q = self.generics(self.name(q));
        let q = self.wheres(q, true);
        match self.t(q).kind() {
            k::SEMI => q + 1,
            k::LC => {
                self.field_types(name, q);
                self.group(q)
            }
            k::LP => {
                self.tuple_types(q);
                let q = self.group(q);
                if self.is(q, s::WHERE) {
                    let q = self.wheres(q, false);
                    self.semicolon(q, Ended::Bounds, &["`,`"])
                } else {
                    self.semicolon(q, Ended::Whole, &["`where`"])
                }
            }
            _ => self.wrong(q, "`where`, `{`, `(`, or `;` after struct name"),
        }
    }
    fn tuple_types(&mut self, q: u32) {
        self.list(q + 1, self.close(q), Ended::Type, "`)`", |x, q| {
            let q = x.attrs(q);
            let q = x.vis(q);
            if x.is(q, s::UNSAFE) || x.is(q, s::MUT) {
                give_up();
            }
            x.ty(q, true)
        });
    }
    /// `a: T` at `start` in the braces of a struct.
    fn field_type(&mut self, kind: &str, start: u32) -> u32 {
        let q = self.vis(start);
        self.no_nested_item(kind, start, q);
        if self.is(q, s::UNSAFE) {
            self.unknown(q, "an `unsafe` field", "unsafe_fields");
        }
        if self.is(q, s::MUT) {
            give_up();
        }
        let q = self.want_colon(self.name(q));
        let q = self.ty(q, true);
        if self.t(q) == k::EQ {
            self.expr(q + 1, false)
        } else {
            q
        }
    }
    /// What is at `q`, behind the visibility at `start`, is not an item, where a field or a variant should be.
    fn no_nested_item(&mut self, kind: &str, start: u32, q: u32) {
        if self.t(q).kind() != k::KW {
            return;
        }
        let g = self.g;
        let end = |q: u32| guard(|| self.one_item(q, Around::Module)).ok();
        if let Some(e) = definitions::item(g, kind, start, q, end) {
            e.raise();
        }
    }
    /// The fields at `q` of the struct or variant `name`.
    fn field_types(&mut self, name: u32, q: u32) {
        // That is no keyword.
        let is_union = self.t(name - 1).kind() == k::IDENT;
        let kind = if is_union { "union" } else { "struct" };
        let end = self.close(q);
        let mut q = q + 1;
        while q < end {
            self.diff_marker(q);
            q = self.attrs(q);
            if q == end {
                fail(q - 1, "expected identifier, found `}`");
            }
            q = match guard(|| self.field_type(kind, q)) {
                Ok(q) => q,
                Err(e) => definitions::within(e, kind, name).raise(),
            };
            if q == end {
                return;
            }
            if self.t(q) == k::SEMI {
                CompileError::new(q, format!("{kind} fields are separated by `,`"))
                    .label("help: replace `;` with `,`")
                    .beside(name, Extent::Token, format!("while parsing this {kind}"))
                    .raise();
            }
            if self.t(q) != k::COMMA {
                CompileError::new(q - 1, format!("expected `,`, or `}}`, found {}", follow::found(self.g, q)))
                    .marking(Extent::Behind)
                    .label("help: try adding a comma: `,`")
                    .raise();
            }
            q += 1;
        }
    }
    fn want_colon(&self, q: u32) -> u32 {
        if self.t(q) != k::COLON {
            self.wrong(q, "`:`");
        }
        q + 1
    }
    fn enumeration(&mut self, q: u32) -> u32 {
        let name = q;
        let q = self.generics(self.name(q));
        let q = self.wheres(q, false);
        if self.t(q).kind() != k::LC {
            self.wrong(q, "one of `<`, `where`, or `{`");
        }
        let variants = guard(|| self.list(q + 1, self.close(q), Ended::Variant, "`}`", |x, q| x.variant(q)));
        if let Err(e) = variants {
            let g = self.g;
            definitions::within_enum(g, e, name).raise();
        }
        self.group(q)
    }
    fn variant(&mut self, q: u32) -> u32 {
        let start = self.attrs(q);
        let q = self.vis(start);
        self.no_nested_item("enum", start, q);
        if self.t(q).kind() == k::MACID {
            give_up();
        }
        let name = q;
        let mut q = self.name(q);
        match self.t(q).kind() {
            k::LC => {
                self.field_types(name, q);
                q = self.group(q);
            }
            k::LP => {
                self.tuple_types(q);
                q = self.group(q);
            }
            _ => {}
        }
        if self.t(q) == k::EQ {
            self.expr(q + 1, false)
        } else {
            q
        }
    }
    fn alias(&mut self, q: u32) -> u32 {
        let mut q = self.generics(self.name(q));
        let mut ended = Ended::Whole;
        let mut ends = vec!["`:`", "`=`", "`where`"];
        if self.t(q - 1).kind() == k::IDENT {
            ends.push("`<`");
        }
        if self.t(q) == k::COLON {
            q = self.bounds_or_none(q + 1);
            (ended, ends) = (Ended::Bounds, vec!["`=`", "`where`"]);
        }
        if self.is(q, s::WHERE) {
            q = self.wheres(q, false);
            (ended, ends) = (Ended::Bounds, vec!["`,`", "`=`"]);
        }
        if self.eats_eq(q) {
            q = self.ty(q + 1, true);
            (ended, ends) = (Ended::Type, vec!["`where`"]);
            if self.is(q, s::WHERE) {
                q = self.wheres(q, false);
                (ended, ends) = (Ended::Bounds, vec!["`,`"]);
            }
        }
        self.semicolon(q, ended, &ends)
    }
    /// `word` is `const` or `static`.
    fn constant(&mut self, word: u32, start: u32) -> u32 {
        let mut q = word + 1;
        if self.is(q, s::MUT) {
            q += 1;
        }
        if !self.is(q, s::UNDERSCORE) {
            self.name(q);
        }
        q += 1;
        if self.t(q).kind() == k::LP {
            fail(start, "missing `fn` for function definition");
        }
        if self.t(q) == k::LT {
            give_up();
        }
        if self.t(q) == k::EQ {
            fail(q - 1, "missing type for `const` or `static` item");
        }
        q = self.ty(self.want_colon(q), true);
        let mut ended = Ended::Type;
        let mut ends = vec!["`=`"];
        if self.eats_eq(q) {
            q = self.expr(q + 1, false);
            (ended, ends) = (Ended::Value, vec![]);
        }
        if self.is(word, s::CONST) {
            ends.push("`where`");
        }
        self.semicolon(q, ended, &ends)
    }
    fn trait_(&mut self, q: u32) -> u32 {
        let mut q = self.generics(self.name(q));
        if self.t(q) == k::COLON {
            q = self.bounds_or_none(q + 1);
        }
        if self.t(q) == k::EQ {
            give_up();
        }
        q = self.wheres(q, false);
        if self.t(q).kind() != k::LC {
            self.wrong(q, "one of `:`, `<`, `=`, `where`, or `{`");
        }
        self.items(q + 1, self.close(q), Around::Trait);
        self.group(q)
    }
    fn implementation(&mut self, q: u32) -> u32 {
        let (t, u) = (self.t(q + 1), self.t(q + 2));
        let generic = self.t(q) == k::LT
            && (matches!(t, k::GT | k::HASH)
                || t == kw(s::CONST)
                || matches!(t.kind(), k::LIFE | k::IDENT) && matches!(u, k::GT | k::COMMA | k::COLON | k::EQ));
        let mut q = if generic { self.params(q) } else { q };
        if self.is(q, s::CONST) {
            q += 1;
        }
        // `!` is also a type.
        if self.t(q) == k::BANG && begins_type(self.t(q + 1)) {
            q += 1;
        }
        let first = q;
        q = self.ty(q, true);
        if self.is(q, s::FOR) {
            if self.t(first) == odd::QUEST {
                fail(first, "expected a trait, found type");
            }
            // `impl Trait for ..`, which was the syntax of `auto trait`.
            q = if self.t(q + 1) == k::DOT2 {
                q + 2
            } else {
                self.ty(q + 1, true)
            };
        } else if begins_type(self.t(q)) {
            // Told only if all else of the head is right.
            let second = self.ty(q, true);
            let end = self.wheres(second, false);
            if self.t(end).kind() == k::LC {
                fail(q, "missing `for` in a trait impl");
            }
            if end == second {
                follow::missing(self.g, end, Ended::Type, &["`where`", "`{`"]).raise();
            }
            q = second;
        }
        q = self.wheres(q, false);
        if self.t(q).kind() != k::LC {
            self.wrong(q, "one of `for`, `where`, or `{`");
        }
        self.items(q + 1, self.close(q), Around::Impl);
        self.group(q)
    }
}
