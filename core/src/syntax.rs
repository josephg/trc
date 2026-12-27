//! The syntax of a whole program, looked at once more after an error that is not about syntax: `rustc` parses all files
//! before it looks at names and types, so an error of syntax anywhere comes first. Programs without errors never come
//! here. Built upon `Skim`, which then also looks into brackets.
use super::*;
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
    let mut cuts: Vec<_> = g
        .files
        .cuts
        .iter()
        .filter(|c| c.n != 0 && c.base >= g.base.tok && c.base < X0 && c.file.items())
        .collect();
    cuts.retain(|c| c.file.rank.load(Relaxed) != RUNTIME && !c.file.path.starts_with('<'));
    cuts.sort_by_key(|c| (c.file.rank.load(Relaxed), c.base));
    // A long file is in pieces with room between them: a `GAP` at the end of each leads to the next.
    let goes_on = |c: u32, next: u32| {
        let t = g.tok(c);
        t & 63 == k::GAP && c + (t >> 6) == next
    };
    cuts.chunk_by(|a, b| std::ptr::eq(a.file, b.file) && goes_on(a.base + a.n, b.base))
        .find_map(|pieces| {
            let (start, last) = (pieces[0].base, pieces[pieces.len() - 1]);
            let end = (last.base..last.base + last.n)
                .find(|q| g.tok(*q) & 63 == k::EOF)
                .unwrap_or(last.base + last.n);
            let mut x = Skim::<true> {
                g,
                half: false,
                eq: false,
                halfo: false,
                cmp: false,
                groups: 0,
                lets: false,
                cut: false,
            };
            guard(|| x.items(start, end, Around::Module))
                .err()
                .filter(|e| e.tok != 0 && !e.msg.starts_with("internal"))
        })
}

impl G {
    /// Skips the statement at `q` that a `cfg` cuts out, and looks at its syntax.
    #[cold]
    pub fn cut_stmt(&self, q: u32, end: u32) -> u32 {
        if self.reads_cut(q) && self.tok(q) != k::SEMI && !self.features() {
            known(self, || cut(self).statement(q, end));
        }
        self.skip_stmt(q, end)
    }
    /// The group at `q`, which is not taken by a `cfg_select`. That may stand for code, a type or a pattern.
    #[cold]
    pub fn cut_group(&self, q: u32) {
        if !self.reads_cut(q) || self.features() {
            return;
        }
        let end = q + (self.tok(q) >> 6);
        let whole = |r: Result<u32, CompileError>| r.is_ok_and(|e| e == end);
        if whole(guard(|| cut(self).ty(q + 1, true))) || whole(guard(|| cut(self).pat(q + 1, true))) {
            return;
        }
        known(self, || cut(self).inside(q, In::Block));
    }
    /// The fragment of `kind` at `q`, which a macro takes and does not use.
    #[cold]
    pub fn unused(&self, q: u32, kind: u32) {
        if self.features() {
            return;
        }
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
    /// Is the text at `q` that of a file of this crate, and not of the library? Who asks for features may use syntax
    /// that is not known here.
    pub fn reads_cut(&self, q: u32) -> bool {
        q < X0 && !crate::inside() && self.own(q)
    }
    fn features(&self) -> bool {
        !self.mac.named.lock().unwrap().is_empty()
    }
    /// The items that a `cfg` cuts out: a program has none of them, but they have to be Rust.
    pub fn cut_items(&self) -> Vec<(u32, Around)> {
        let mut l = std::mem::take(&mut *self.mac.cut.lock().unwrap());
        if self.features() {
            l.clear();
        }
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
    if open > 2 && (g.tok(open - 1) == kw(s::IMPL) || items.iter().any(|word| g.tok(open - 2) >> 6 == *word)) {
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
    }
}
/// Without the errors that say that something is not known here, or that a long file goes on in another piece in the
/// middle of an item.
fn known<T>(g: &G, f: impl FnOnce() -> T) {
    let gap = |e: &CompileError| (e.tok..e.tok + 3).any(|q| g.tok(q) & 63 == k::GAP);
    if let Err(e) = guard(f) {
        if e.tok != 0 && !gap(&e) && !e.msg.starts_with("internal") {
            std::panic::resume_unwind(Box::new(e));
        }
    }
}

impl<const DEEP: bool> Skim<'_, DEEP> {
    /// Syntax that needs a feature. In what is cut out nobody else tells of it.
    fn unstable(&self, q: u32, what: &str) -> ! {
        if self.cut {
            fail(q, format!("{what} may only be used with a feature that is not stable"));
        }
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
            if matches!(self.t(q), k::DOT2 | k::DOT2EQ) && self.t(q + 1) != k::DOT {
                fail(q, "the range pattern here has ambiguous interpretation");
            }
            q = if opens(self.t(q)) { self.group(q) } else { q + 1 };
        }
    }
    /// What stands at `q`, for a message.
    fn found(&self, q: u32) -> String {
        let t = self.g.tok(q);
        if t & 63 == k::EOF {
            return "<eof>".into();
        }
        let (a, b) = (self.g.offset(q), self.g.offset(q + 1));
        let text = self.g.src.get(a..b.max(a)).map(String::from_utf8_lossy).unwrap_or_default();
        let text = text
            .split("//")
            .next()
            .unwrap_or("")
            .split("/*")
            .next()
            .unwrap_or("")
            .trim_end();
        let text: String = text.chars().take(40).collect();
        if t == kw(s::UNDERSCORE) {
            "reserved identifier `_`".into()
        } else if t & 63 == k::KW {
            format!("keyword `{text}`")
        } else {
            format!("`{text}`")
        }
    }
    pub fn wrong(&self, q: u32, what: &str) -> ! {
        match self.found(q) {
            // The texts are not together yet. What is found is added when the error is told.
            found if found == "``" => fail(q, format!("expected {what}")),
            found => fail(q, format!("expected {what}, found {found}")),
        }
    }
    fn close(&self, q: u32) -> u32 {
        q + (self.g.tok(q) >> 6)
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
            In::Exprs => self.list(a, end, "`)`", |x, q| {
                let q = x.attrs(q);
                x.expr(q, false)
            }),
            In::Array => self.array(a, end),
            In::Index => {
                let e = self.expr(a, false);
                if e != end {
                    self.wrong(e, "`]`");
                }
            }
            In::Block => self.block(a, end),
            In::Arms => self.arms(a, end),
            In::Fields => self.fields(a, end),
            In::Types => self.list(a, end, "`)`", |x, q| x.ty(q, true)),
            In::ArrayType => {
                let e = self.ty(a, true);
                if e == end {
                    return self.back(old);
                }
                let e = self.expr(self.want(e, k::SEMI, "`;` or `]`"), false);
                if e != end {
                    self.wrong(e, "`]`");
                }
            }
            In::FnTypes => self.list(a, end, "`)`", |x, q| x.fn_type_param(q)),
            In::Pats => self.list(a, end, "`)`", |x, q| x.pat(q, true)),
            In::FieldPats => self.list(a, end, "`}`", |x, q| x.field_pat(q)),
        }
        self.back(old);
    }
    fn back(&mut self, old: (bool, bool, bool, bool)) {
        (self.half, self.eq, self.halfo, self.cmp) = old;
    }

    /// Things with commas between them.
    fn list(&mut self, mut q: u32, end: u32, close: &str, one: impl Fn(&mut Self, u32) -> u32) {
        while q < end {
            self.diff_marker(q);
            q = one(self, q);
            if q == end {
                break;
            }
            // A closure whose body has no braces.
            if self.t(q) == k::SEMI {
                give_up();
            }
            if self.t(q) != k::COMMA {
                self.wrong(q, &format!("one of `,` or {close}"));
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
            return self.list(a, end, "`]`", |x, q| {
                let q = x.attrs(q);
                x.expr(q, false)
            });
        }
        let e = self.expr(e + 1, false);
        if e != end {
            self.wrong(e, "`]`");
        }
    }
    fn fn_type_param(&mut self, q: u32) -> u32 {
        let mut q = self.attrs(q);
        if self.t(q) == k::DOT2 && self.t(q + 1) == k::DOT {
            return q + 2;
        }
        if self.is(q, s::MUT) {
            q += 1;
        }
        if (matches!(self.t(q) & 63, k::IDENT) || self.is(q, s::UNDERSCORE) || self.is(q, s::SELF))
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
    /// `[a::b]`, `[a = c]` or `[a(..)]` at `q`: what follows the path.
    pub fn attribute(&self, q: u32) {
        let (mut p, end) = (q + 1, self.close(q));
        let is_word = |p: u32| matches!(self.t(p) & 63, k::IDENT | k::KW);
        if !is_word(p) || self.is(p, s::UNSAFE) {
            return;
        }
        while self.t(p + 1) == k::PATH && is_word(p + 2) {
            p += 2;
        }
        p += 1;
        match self.t(p) & 63 {
            _ if p == end => {}
            k::LP | k::LB | k::LC => {
                let behind = self.group(p);
                if behind != end {
                    self.wrong(behind, "`]`");
                }
            }
            _ if self.t(p) == k::EQ => {
                if p + 1 == end {
                    self.wrong(end, "expression");
                }
            }
            _ => self.wrong(p, "one of `(`, `::`, `=`, `[`, `]`, or `{`"),
        }
    }
    fn field_pat(&mut self, q: u32) -> u32 {
        let mut q = self.attrs(q);
        if self.t(q) == k::DOT2 {
            return q + 1;
        }
        if self.t(q + 1) == k::COLON && matches!(self.t(q) & 63, k::IDENT | k::INT | k::INTBIG) {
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
        if self.t(q) & 63 != k::IDENT {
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
            if !matches!(self.t(q) & 63, k::IDENT | k::INT | k::INTBIG) {
                self.wrong(q, "identifier");
            }
            let named = self.t(q) & 63 == k::IDENT;
            q += 1;
            if self.t(q) == k::COLON {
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
                self.wrong(q, "one of `,`, `:`, or `}`");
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
        if self.new_line(e) {
            fail(e - 1, "expected `,` following `match` arm");
        }
        self.wrong(e, "one of `,`, `.`, `?`, `}`, or an operator")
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
            self.unstable(q, "`become` expression");
        }
        if t == kw(s::STATIC) {
            self.unstable(q, "coroutine syntax");
        }
        if t == kw(s::DO) {
            self.unstable(q, "`do yeet` expression");
        }
        if t == kw(s::FOR) && u == k::LT || t == kw(s::MOVE) && u & 63 == k::LP || t == kw(s::TRY) && u & 63 != k::LC {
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
            self.unstable(q, "return type notation");
        }
        if t == kw(s::UNSAFE) && u == k::LT {
            self.unstable(q, "unsafe binder type");
        }
        if t == kw(s::TYPEOF) || t & 63 == k::LP && u == k::DOT2 {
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
            self.bounds(e + 1)
        } else {
            e
        }
    }

    fn inner_attrs(&self, mut q: u32) -> u32 {
        while self.t(q) == k::HASH && self.t(q + 1) == k::BANG && self.t(q + 2) & 63 == k::LB {
            q = self.group(q + 2);
        }
        q
    }
    fn block(&mut self, a: u32, end: u32) {
        let mut q = self.inner_attrs(a);
        // `{ field: value }` and `{ 1, 2 }`
        if self.t(q) & 63 == k::IDENT && self.t(q + 1) == k::COLON {
            let e = self.expr(q + 2, false);
            if e == end || self.t(e) == k::COMMA {
                fail(a - 1, "struct literal body without path");
            }
        }
        let start = q;
        while q < end {
            if self.t(q) == k::SEMI {
                q += 1;
                continue;
            }
            self.diff_marker(q);
            let from = q;
            let whole;
            (q, whole) = self.statement(q, end);
            if whole || q == end {
                continue;
            }
            if self.t(q) == k::SEMI {
                q += 1;
                continue;
            }
            if from == start && self.t(q) == k::COMMA && !self.is(from, s::LET) {
                fail(a - 1, "this is a block expression, not an array");
            }
            self.no_semicolon(q);
        }
    }
    /// The statement at `q` ends there without a `;`. If something new begins behind it, that is told at its end.
    fn no_semicolon(&self, q: u32) -> ! {
        let t = self.t(q);
        let begins = begins_expr(t) && !matches!(t & 63, k::HASH)
            || t & 63 == k::HASH && self.t(q + 1) & 63 == k::LB
            || self.item_at(q);
        if begins && self.new_line(q) {
            fail(q - 1, format!("expected `;`, found {}", self.found(q)));
        }
        self.wrong(q, "one of `.`, `;`, `?`, `}`, or an operator")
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
        if matches!(self.t(q) & 63, k::IDENT | k::MACID | k::PATH) || path_kw(self.t(q)) {
            let p = self.path(q, false);
            if self.g.tok(p - 1) & 63 == k::MACID && self.t(p) == k::BANG && self.t(p + 1) & 63 == k::LC {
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
        if t & 63 == k::MACID {
            return t >> 6 == s::MACRO_RULES && self.t(q + 2) & 63 == k::IDENT;
        }
        let item = |t: u32| {
            t & 63 == k::KW
                && matches!(
                    t >> 6,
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
        if t & 63 == k::IDENT {
            let name = self.g.name(t >> 6);
            return t == UNI && u & 63 == k::IDENT
                || self.g.gen_fn(q)
                || matches!(name, "safe" | "default") && item(u)
                || name == "auto" && u == kw(s::TRAIT);
        }
        if t & 63 != k::KW {
            return false;
        }
        match t >> 6 {
            s::PUB | s::FN | s::STRUCT | s::ENUM | s::MOD | s::USE | s::TYPE | s::TRAIT | s::IMPL | s::EXTERN => true,
            s::STATIC => !matches!(u, k::OR | k::OROR) && u != kw(s::MOVE),
            s::MACRO => u & 63 == k::IDENT,
            s::UNSAFE => u & 63 != k::LC,
            s::ASYNC => u == kw(s::FN) || u == kw(s::UNSAFE) || u == GENI && self.g.gen_fn(q + 1),
            s::CONST => {
                u & 63 != k::LC
                    && !matches!(u, k::OR | k::OROR)
                    && u != kw(s::MOVE)
                    && !(u == kw(s::ASYNC) && self.t(q + 2) != kw(s::FN) && self.t(q + 2) != kw(s::UNSAFE))
            }
            _ => false,
        }
    }
    fn items(&mut self, mut q: u32, end: u32, around: Around) {
        q = self.inner_attrs(q);
        while q < end {
            // The file goes on in another piece. Only the items of modules may be in several.
            if self.t(q) & 63 == k::GAP {
                q = self.group(q) - 1;
                continue;
            }
            self.diff_marker(q);
            // An error of its own, that is told later.
            if self.t(q) == k::SEMI {
                q += 1;
                continue;
            }
            let from = q;
            q = self.attrs(q);
            if q == end {
                fail(from, "expected item after attributes");
            }
            q = self.one_item(q, around);
        }
    }
    fn one_item(&mut self, from: u32, around: Around) -> u32 {
        let mut q = self.vis(from);
        let t = self.t(q);
        self.no_default(q);
        if matches!(t & 63, k::MACID | k::PATH) || t & 63 == k::IDENT && self.t(q + 1) == k::PATH || path_kw(t) {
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
            let word =
                t & 63 == k::IDENT && matches!(self.g.name(t >> 6), "safe" | "default" | "auto") && u & 63 == k::KW;
            if word || t == kw(s::UNSAFE) || t == kw(s::ASYNC) || t == GENI && self.g.gen_fn(q) {
                q += 1;
                continue;
            }
            if t == kw(s::CONST)
                && (u == GENI && self.g.gen_fn(q + 1)
                    || u & 63 == k::KW
                        && matches!(u >> 6, s::FN | s::UNSAFE | s::ASYNC | s::EXTERN | s::TRAIT | s::IMPL))
            {
                q += 1;
                continue;
            }
            if t == kw(s::EXTERN) {
                q += 1;
                if self.t(q) & 63 == k::STR {
                    q = self.behind(q, self.t(q));
                }
                if self.t(q) & 63 == k::LC {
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
        if t & 63 != k::KW && t != UNI {
            self.wrong(q, if q > start { "`fn`" } else { "item" });
        }
        let end = match t >> 6 {
            s::FN => self.function(q + 1, around),
            s::STRUCT | s::UNION => self.structure(q + 1),
            s::ENUM => self.enumeration(q + 1),
            s::USE => {
                let e = self.use_tree(q + 1);
                self.semicolon(e)
            }
            s::MOD => self.module(q + 1),
            s::TYPE => self.alias(q + 1),
            s::CONST | s::STATIC => self.constant(q, start),
            s::TRAIT => self.trait_(q + 1),
            s::IMPL => self.implementation(q + 1),
            s::MACRO => {
                let mut q = self.name(q + 1);
                if self.t(q) & 63 == k::LP {
                    q = self.group(q);
                }
                if self.t(q) & 63 != k::LC {
                    self.wrong(q, "one of `(` or `{`");
                }
                self.group(q)
            }
            _ => self.wrong(q, "item"),
        };
        // The rest of it has to be right first.
        self.belongs(q, t >> 6, around);
        end
    }
    /// Only some items may be `default`.
    fn no_default(&self, q: u32) {
        let (t, u) = (self.t(q), self.t(q + 1));
        if t & 63 != k::IDENT || self.g.name(t >> 6) != "default" {
            return;
        }
        let what = match u & 63 {
            k::KW => match u >> 6 {
                s::USE => "a `use` import",
                s::STATIC => "a static item",
                s::MOD => "a module",
                s::ENUM => "an enum",
                s::STRUCT => "a struct",
                s::TRAIT => "a trait",
                s::EXTERN if self.is(q + 2, s::CRATE) => "an extern crate",
                _ => return,
            },
            _ if u == UNI && self.t(q + 2) & 63 == k::IDENT => "a union",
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
            self.unstable(q, "`final` on trait functions");
        }
        if t & 63 == k::IDENT && matches!(u & 63, k::IDENT | k::KW | k::PATH) {
            give_up();
        }
        if t & 63 != k::IDENT {
            self.wrong(q, "item");
        }
        if u & 63 == k::LP {
            fail(q, "missing `fn` for function definition");
        }
        self.wrong(q + 1, "one of `!` or `::`")
    }
    fn item_call(&mut self, q: u32) -> u32 {
        let start = q;
        let mut q = self.path(q, false);
        if self.g.tok(q - 1) & 63 != k::MACID {
            self.wrong(q, "one of `!` or `::`");
        }
        q += 1;
        if self.t(q) & 63 == k::IDENT && self.g.tok(start) == tok(k::MACID, s::MACRO_RULES) {
            q += 1;
        }
        if !matches!(self.t(q) & 63, k::LP | k::LB | k::LC) {
            self.wrong(q, "one of `(`, `[`, or `{`");
        }
        let braces = self.t(q) & 63 == k::LC;
        q = self.group(q);
        if braces {
            q
        } else {
            self.semicolon(q)
        }
    }
    fn semicolon(&self, q: u32) -> u32 {
        if self.t(q) != k::SEMI {
            self.no_semicolon(q);
        }
        q + 1
    }
    fn name(&self, q: u32) -> u32 {
        if !matches!(self.t(q) & 63, k::IDENT | k::MACID) {
            self.wrong(q, "identifier");
        }
        q + 1
    }
    fn extern_crate(&mut self, q: u32) -> u32 {
        if !self.is(q, s::SELF) && self.t(q) & 63 != k::IDENT {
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
        self.semicolon(q)
    }
    fn module(&mut self, q: u32) -> u32 {
        let q = self.name(q);
        if self.t(q) == k::SEMI {
            return q + 1;
        }
        if self.t(q) & 63 != k::LC {
            self.wrong(q, "one of `;` or `{`");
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
            if t & 63 == k::LC {
                let end = self.close(q);
                self.list(q + 1, end, "`}`", |x, q| x.use_tree(q));
                return end + 1;
            }
            if t & 63 != k::IDENT && !path_kw(t) {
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
            if t & 63 == k::LIFE {
                self.life(q);
                q += 1;
                if self.t(q) == k::COLON {
                    q += 1;
                    while self.t(q) & 63 == k::LIFE {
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
            } else if t & 63 == k::IDENT {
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
        let kind = self.t(start) & 63;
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
        let (ends_in_name, ends_in_args) = (is_path && last & 63 == k::IDENT, is_path && last == k::GT);
        // `Fn(A)`, and what it gives.
        let ends_in_inputs = has_bounds && kind != k::LIFE && last == k::RP;
        let is_result = has_bounds && ends_in_name && self.t(q - 2) == k::ARROW;
        let is_pointer = ends_in_name && matches!(self.t(q - 2) & 63, k::AND | k::LIFE);
        let follow = [
            ("!", (!has_bounds || is_result) && (ends_in_name || ends_in_args)),
            ("(", ends_in_name),
            ("+", !is_bare && !is_pointer && (has_bounds || ends_in_name || ends_in_args)),
            (",", true),
            ("->", ends_in_inputs),
            ("::", ends_in_name || ends_in_args || ends_in_inputs),
            (":", is_bare),
            ("<", ends_in_name),
            ("=", kind != k::LIFE && !has_default),
            (">", true),
        ];
        // At least `,` and `>`.
        let may: Vec<String> = follow
            .iter()
            .filter(|(_, may)| *may)
            .map(|(text, _)| format!("`{text}`"))
            .collect();
        let (last, others) = may.split_last().unwrap();
        let comma = if others.len() > 1 { "," } else { "" };
        self.wrong(q, &format!("one of {}{comma} or {last}", others.join(", ")));
    }
    fn const_arg(&mut self, q: u32) -> u32 {
        let t = self.t(q);
        match t & 63 {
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
        if t & 63 == k::LIFE {
            fail(q, "lifetimes are not permitted in this context");
        }
        if literal(t) || matches!(t & 63, k::LC | k::MINUS) {
            if self.cut {
                self.unstable(q, "the value of an associated constant as a bound");
            }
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
        t == odd::TILDE || t == kw(s::CONST) || t == kw(s::ASYNC) || t & 63 == k::LB || t == kw(s::USE) || t == k::BANG
    }
    /// A bound, with what may stand before the trait.
    pub fn deep_bound(&mut self, mut q: u32) -> u32 {
        let from = q;
        if self.t(q) & 63 == k::LP {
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
        if self.t(q) & 63 == k::LB && self.is(q + 1, s::CONST) {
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
            if self.cut {
                self.unstable(q, "an `async` bound");
            }
            q += 1;
        }
        if matches!(self.t(q), odd::QUEST | k::BANG) {
            if self.t(q + 1) & 63 == k::LIFE {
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
            if t & 63 == k::LIFE {
                q = self.want(q + 1, k::COLON, "`:`");
                while self.t(q) & 63 == k::LIFE {
                    q += 1;
                    if self.t(q) != k::PLUS {
                        break;
                    }
                    q += 1;
                }
            } else if t == k::HASH {
                self.unstable(q, "attributes in `where` clauses");
            } else if begins_type(t) {
                if tuple && t & 63 == k::LP && self.t(self.group(q)) == k::SEMI {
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
        let q = self.generics(self.name(q));
        if self.t(q) & 63 != k::LP {
            self.wrong(q, "one of `(` or `<`");
        }
        // Before 2018 the parameters of a trait's fn need no names.
        let types = around == Around::Trait && self.g.edition_of(q) == "2015";
        self.list(q + 1, self.close(q), "`)`", |x, q| x.parameter(q, types));
        let mut q = self.group(q);
        if self.t(q) == k::ARROW {
            q = self.ty(q + 1, true);
        }
        q = self.wheres(q, false);
        if self.t(q) == k::SEMI {
            return q + 1;
        }
        if self.t(q) & 63 != k::LC {
            fail(
                q - (self.t(q) == k::RC && self.new_line(q)) as u32,
                format!("expected one of `->`, `where`, or `{{`, found {}", self.found(q)),
            );
        }
        self.body(q)
    }
    fn parameter(&mut self, q: u32, types: bool) -> u32 {
        let q = self.attrs(q);
        let mut p = q;
        if self.t(p) == k::AND {
            p += 1;
            if self.t(p) & 63 == k::LIFE {
                p += 1;
            }
            if self.t(p) & 63 == k::IDENT && (self.is(p + 1, s::CONST) || self.is(p + 1, s::MUT)) {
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
        if self.t(q) == k::DOT2 && self.t(q + 1) == k::DOT {
            return q + 2;
        }
        if self.is(q, s::CONST) && self.t(q + 1) & 63 == k::IDENT {
            fail(q, "function arg const generics are experimental");
        }
        if types {
            let mut p = q;
            while matches!(self.t(p), k::AND | k::ANDAND) || self.is(p, s::MUT) {
                p += 1;
            }
            if !(matches!(self.t(p) & 63, k::IDENT) || self.is(p, s::UNDERSCORE)) || self.t(p + 1) != k::COLON {
                return self.ty(q, true);
            }
        }
        let e = if self.t(q) == k::OR { q } else { self.pat(q, false) };
        if self.t(e) == k::OR {
            fail(q, "function parameters require top-level or-patterns in parentheses");
        }
        if self.t(e) != k::COLON {
            self.wrong(e, "one of `:`, `@`, or `|`");
        }
        if self.t(e + 1) == k::DOT2 && self.t(e + 2) == k::DOT {
            return e + 3;
        }
        self.ty(e + 1, true)
    }
    fn structure(&mut self, q: u32) -> u32 {
        let q = self.generics(self.name(q));
        let q = self.wheres(q, true);
        match self.t(q) & 63 {
            k::SEMI => q + 1,
            k::LC => {
                self.field_types(q);
                self.group(q)
            }
            k::LP => {
                self.tuple_types(q);
                let q = self.group(q);
                let q = self.wheres(q, false);
                self.semicolon(q)
            }
            _ => self.wrong(q, "`where`, `{`, `(`, or `;` after struct name"),
        }
    }
    fn tuple_types(&mut self, q: u32) {
        self.list(q + 1, self.close(q), "`)`", |x, q| {
            let q = x.attrs(q);
            let q = x.vis(q);
            if x.is(q, s::UNSAFE) || x.is(q, s::MUT) {
                give_up();
            }
            x.ty(q, true)
        });
    }
    fn field_types(&mut self, q: u32) {
        let end = self.close(q);
        let mut q = q + 1;
        while q < end {
            self.diff_marker(q);
            q = self.attrs(q);
            if q == end {
                fail(q - 1, "expected identifier, found `}`");
            }
            q = self.vis(q);
            if self.is(q, s::UNSAFE) {
                self.unstable(q, "an `unsafe` field");
            }
            if self.is(q, s::MUT) {
                give_up();
            }
            q = self.want_colon(self.name(q));
            q = self.ty(q, true);
            if self.t(q) == k::EQ {
                q = self.expr(q + 1, false);
            }
            if q == end {
                return;
            }
            if self.t(q) != k::COMMA {
                fail(q - self.new_line(q) as u32, format!("expected `,`, or `}}`, found {}", self.found(q)));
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
        let q = self.generics(self.name(q));
        let q = self.wheres(q, false);
        if self.t(q) & 63 != k::LC {
            self.wrong(q, "one of `<`, `where`, or `{`");
        }
        self.list(q + 1, self.close(q), "`}`", |x, q| x.variant(q));
        self.group(q)
    }
    fn variant(&mut self, q: u32) -> u32 {
        let q = self.attrs(q);
        let q = self.vis(q);
        if self.t(q) & 63 == k::MACID {
            give_up();
        }
        let mut q = self.name(q);
        match self.t(q) & 63 {
            k::LC => {
                self.field_types(q);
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
        if self.t(q) == k::COLON {
            q = self.bounds_or_none(q + 1);
        }
        q = self.wheres(q, false);
        if self.eats_eq(q) {
            q = self.ty(q + 1, true);
            q = self.wheres(q, false);
        }
        self.semicolon(q)
    }
    fn constant(&mut self, q: u32, start: u32) -> u32 {
        let mut q = q + 1;
        if self.is(q, s::MUT) {
            q += 1;
        }
        if !self.is(q, s::UNDERSCORE) {
            self.name(q);
        }
        q += 1;
        if self.t(q) & 63 == k::LP {
            fail(start, "missing `fn` for function definition");
        }
        if self.t(q) == k::LT {
            give_up();
        }
        if self.t(q) == k::EQ {
            fail(q - 1, "missing type for `const` or `static` item");
        }
        q = self.ty(self.want_colon(q), true);
        if self.eats_eq(q) {
            q = self.expr(q + 1, false);
        }
        self.semicolon(q)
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
        if self.t(q) & 63 != k::LC {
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
                || matches!(t & 63, k::LIFE | k::IDENT) && matches!(u, k::GT | k::COMMA | k::COLON | k::EQ));
        let mut q = if generic { self.params(q) } else { q };
        if self.is(q, s::CONST) {
            q += 1;
        }
        // `impl(crate) trait`
        if self.t(q) & 63 == k::LP && self.t(self.group(q)) & 63 == k::KW {
            give_up();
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
            fail(q, "missing `for` in a trait impl");
        }
        q = self.wheres(q, false);
        if self.t(q) & 63 != k::LC {
            self.wrong(q, "one of `for`, `where`, or `{`");
        }
        self.items(q + 1, self.close(q), Around::Impl);
        self.group(q)
    }
}
