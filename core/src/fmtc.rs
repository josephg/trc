//! Format strings: `format_args!` in bodies, the messages of panics, and `derive(Debug)`. The form is that of rustc:
//! `fmt::Arguments` is a template (`fmt/mod.rs` of the library says how it is encoded) and an array of
//! `fmt::rt::Argument`, both of which are made here.
use super::*;
use crate::load::X0;

/// The traits, by their place in `KINDS`; then what is not a value to print but a width or a precision.
pub const KINDS: [La; 9] = [
    La::DISPLAY,
    La::DEBUG,
    La::LOWER_HEX,
    La::UPPER_HEX,
    La::OCTAL,
    La::BINARY,
    La::LOWER_EXP,
    La::UPPER_EXP,
    La::POINTER,
];
const COUNT: u8 = KINDS.len() as u8;
/// Flags of a placeholder without any.
const PLAIN: u32 = 0x6000_0020;
#[derive(Clone, Copy, PartialEq)]
enum Count {
    No,
    Is(u16),
    Arg(usize),
}
/// A parsed format string; type and address of each argument, and the token of those that are a string or a number, or
/// the object with the text of a `format_args!` that is no more than that.
type Pieces = (Vec<Piece>, Vec<(Ty, Ref)>, Vec<Lit>);
#[derive(Clone, Copy, PartialEq)]
enum Lit {
    No,
    Tok(u32),
    Obj(u32),
}
/// What `panic!`, `unreachable!`, `todo!` and `unimplemented!` say before the message.
const WHAT: [&str; 2] = ["", "internal error: entered unreachable code"];
enum Piece {
    Text(Vec<u8>),
    Arg {
        arg: usize,
        kind: u8,
        flags: u32,
        width: Count,
        prec: Count,
    },
}

/// A format string and the names it may use: those of its arguments and then those it takes from around it.
struct Parse<'a> {
    g: &'a G,
    tk: u32,
    c: Vec<char>,
    i: usize,
    next: usize,
    given: usize,
    names: Vec<(String, usize)>,
    used: Vec<bool>,
    /// Where the arguments begin.
    starts: &'a [u32],
    out: Vec<Piece>,
    all: &'a mut Vec<String>,
    /// Where the text names an argument, or could, and which one is meant.
    named: Vec<(std::ops::Range<usize>, usize)>,
}
impl Parse<'_> {
    fn bad(&self, m: &str) -> ! {
        self.wrong(format!("invalid format string: {m}"))
    }
    /// An error at the character that was read last, if the string is one literal of the source.
    #[cold]
    fn wrong(&self, msg: String) -> ! {
        let at = self.g.within_string(self.g.srcpos(self.tk), self.i.saturating_sub(1));
        CompileError { at, ..CompileError::new(self.tk, msg) }.raise()
    }
    fn at(&self, n: usize) -> char {
        self.c.get(self.i + n).copied().unwrap_or('\0')
    }
    fn eat(&mut self, c: char) -> bool {
        let r = self.at(0) == c && self.i < self.c.len();
        self.i += r as usize;
        r
    }
    fn spaces(&mut self) {
        while self.at(0).is_whitespace() {
            self.i += 1;
        }
    }
    fn text(&mut self, c: char) {
        let mut b = [0; 4];
        let s = c.encode_utf8(&mut b).as_bytes();
        if let Some(Piece::Text(l)) = self.out.last_mut() {
            l.extend(s);
        } else {
            self.out.push(Piece::Text(s.to_vec()));
        }
    }
    fn int(&mut self) -> Option<usize> {
        let i = self.i;
        let mut n = 0usize;
        while let Some(d) = self.at(0).to_digit(10) {
            n = n * 10 + d as usize;
            if n > 65535 {
                self.bad("integer is too large");
            }
            self.i += 1;
        }
        (self.i > i).then_some(n)
    }
    fn word(&mut self) -> Option<String> {
        let s: String = self.c[self.i..].iter().collect();
        if !crate::unicode::first(s.as_bytes()).is_some_and(|c| crate::unicode::starts(c.0)) && !s.starts_with('_') {
            return None;
        }
        let s = &s[..crate::unicode::more(s.as_bytes())];
        if s == "_" {
            self.bad("invalid argument name `_`");
        }
        self.i += s.chars().count();
        if s == "r" && self.at(0) == '#' {
            self.bad("raw identifiers are not supported");
        }
        Some(crate::unicode::nfc(s).unwrap_or(s.to_string()))
    }
    fn position(&mut self, n: usize) -> usize {
        if n >= self.given {
            if let Some(e) = crate::placeholders::too_few(self.g, self.tk, self.starts) {
                e.raise();
            }
            self.wrong(if self.given == 0 {
                let holes = self.c.iter().filter(|c| **c == '{').count().max(n + 1);
                match n {
                    _ if n + 1 < holes && self.next == 0 => {
                        format!("invalid reference to positional argument {n} (no arguments were given)")
                    }
                    _ if holes == 1 => "1 positional argument in format string, but no arguments were given".into(),
                    _ => format!("{holes} positional arguments in format string, but no arguments were given"),
                }
            } else {
                format!(
                    "invalid reference to positional argument {n} (there {} {} argument{})",
                    if self.given == 1 { "is" } else { "are" },
                    self.given,
                    if self.given == 1 { "" } else { "s" }
                )
            });
        }
        self.used[n] = true;
        if let Some(x) = self.names.iter().find(|x| x.1 == n) {
            if self.g.mine(self.tk) {
                self.g.lint.note(
                    self.g,
                    self.tk,
                    crate::lint::l::named_arguments_used_positionally,
                    format!("named argument `{}` is not used by name", x.0),
                );
            }
        }
        n
    }
    fn variable(&mut self, s: String) -> usize {
        if let Some(x) = self.names.iter().find(|x| x.0 == s) {
            let n = x.1;
            if n < self.given {
                self.used[n] = true;
            }
            return n;
        }
        let n = self.given + self.all.len();
        self.all.push(s.clone());
        self.names.push((s, n));
        n
    }
    fn next(&mut self) -> usize {
        self.next += 1;
        self.position(self.next - 1)
    }
    /// A number, or an argument and `$`.
    fn count(&mut self) -> Count {
        let i = self.i;
        if let Some(n) = self.int() {
            let end = self.i;
            return if self.eat('$') {
                let n = self.position(n);
                self.named.push((i..end, n));
                Count::Arg(n)
            } else {
                Count::Is(n as u16)
            };
        }
        if let Some(s) = self.word() {
            let end = self.i;
            if self.eat('$') {
                let n = self.variable(s);
                self.named.push((i..end, n));
                return Count::Arg(n);
            }
            self.i = i;
        }
        Count::No
    }
    /// All arguments must be used.
    fn check_used(&self) {
        if let Some(i) = self.used.iter().position(|x| !x) {
            let unused = self.used.iter().filter(|x| !**x).count();
            let named: Vec<usize> = self.names.iter().map(|x| x.1).filter(|i| *i < self.given).collect();
            if let Some(e) = crate::placeholders::unused(self.g, self.tk, self.starts, &self.used, &named) {
                e.raise();
            }
            fail(
                self.tk,
                if unused > 1 {
                    "multiple unused formatting arguments"
                } else if self.names.iter().any(|x| x.1 == i) {
                    "named argument never used"
                } else {
                    "argument never used"
                },
            );
        }
    }
    fn run(&mut self) {
        while self.i < self.c.len() {
            let c = self.at(0);
            self.i += 1;
            if c == '}' && !self.eat('}') {
                self.bad("unmatched `}` found");
            }
            if c != '{' || self.eat('{') {
                self.text(c);
                continue;
            }
            let open = self.i - 1;
            self.spaces();
            let start = self.i;
            let arg = match self.int() {
                Some(n) => Some(self.position(n)),
                None => self.word().map(|s| self.variable(s)),
            };
            let name = start..self.i;
            self.spaces();
            let (mut fill, mut align, mut more, mut kind) = (' ', 3, 0, 0);
            let (mut width, mut prec) = (Count::No, Count::No);
            if self.eat(':') {
                let side = |c| "<>^".find(c);
                if let Some(a) = side(self.at(1)).filter(|_| self.i + 1 < self.c.len()) {
                    fill = self.at(0);
                    align = a as u32;
                    self.i += 2;
                } else if let Some(a) = side(self.at(0)) {
                    align = a as u32;
                    self.i += 1;
                }
                if self.eat('+') {
                    more |= 1 << 21;
                } else if self.eat('-') {
                    more |= 1 << 22;
                }
                if self.eat('#') {
                    more |= 1 << 23;
                }
                if self.at(0) == '0' && self.at(1) != '$' {
                    self.i += 1;
                    more |= 1 << 24;
                }
                width = self.count();
                if self.eat('.') {
                    prec = if self.eat('*') {
                        let n = self.next();
                        self.named.push((self.i - 1..self.i, n));
                        Count::Arg(n)
                    } else {
                        self.count()
                    };
                }
                let i = self.i;
                while !matches!(self.at(0), '}' | '\0') && !self.at(0).is_whitespace() {
                    self.i += 1;
                }
                let s: String = self.c[i..self.i].iter().collect();
                kind = match s.as_str() {
                    "" => 0,
                    "?" => 1,
                    "x?" => {
                        more |= 1 << 25;
                        1
                    }
                    "X?" => {
                        more |= 1 << 26;
                        1
                    }
                    "x" => 2,
                    "X" => 3,
                    "o" => 4,
                    "b" => 5,
                    "e" => 6,
                    "E" => 7,
                    "p" => 8,
                    _ => {
                        let msg = format!("unknown format trait `{s}`");
                        crate::placeholders::at(self.g, self.tk, i, self.i, msg).raise()
                    }
                };
                self.spaces();
            }
            let arg = arg.unwrap_or_else(|| self.next());
            self.named.push((name, arg));
            if !self.eat('}') {
                if self.i >= self.c.len() {
                    crate::placeholders::not_closed(self.g, self.tk, open, self.i).raise();
                }
                if self.at(0) == '.' {
                    crate::placeholders::of_field(self.g, self.tk, open, self.starts);
                }
                let m = format!("expected `}}`, found `{}`", self.at(0));
                self.bad(&m);
            }
            let flags = fill as u32
                | more
                | align << 29
                | ((width != Count::No) as u32) << 27
                | ((prec != Count::No) as u32) << 28;
            self.out.push(Piece::Arg { arg, kind, flags, width, prec });
        }
    }
}

/// A text for `format_args!` that names its arguments by numbers alone.
pub(super) struct Numbered {
    pub text: String,
    /// The variables that it named: they come behind the arguments that were given.
    pub captured: Vec<String>,
}
/// That of `text`, whose arguments begin at `starts`; `names`: those that have one.
pub(super) fn numbered(g: &G, tk: u32, text: &[u8], names: Vec<(String, usize)>, starts: &[u32]) -> Numbered {
    let mut captured = vec![];
    let mut p = Parse {
        g,
        tk,
        c: String::from_utf8_lossy(text).chars().collect(),
        i: 0,
        next: 0,
        given: starts.len(),
        names,
        used: vec![false; starts.len()],
        starts,
        out: vec![],
        all: &mut captured,
        named: vec![],
    };
    p.run();
    p.check_used();
    p.named.sort_by_key(|(at, _)| at.start);
    let (mut text, mut done) = (String::new(), 0);
    for (at, n) in &p.named {
        text.extend(&p.c[done..at.start]);
        text += &n.to_string();
        if p.c[at.start..at.end] == ['*'] {
            text.push('$')
        }
        done = at.end;
    }
    text.extend(&p.c[done..]);
    // What a macro makes names no variables.
    if let Some(name) = captured.first() {
        let mut q = tk;
        while g.tok(q).kind() == k::NTO {
            q += 1;
        }
        if g.tok(q).kind() != k::STR {
            fail(tk, format!("there is no argument named `{name}`"));
        }
    }
    Numbered { text, captured }
}

/// The fn `name` in module `m` of a crate that comes with the compiler.
fn fn_named(g: &G, m: ModId, name: &str) -> FnId {
    let def = g.syms.find(name).map_or(Def::NONE, |n| g.lookup(m, n, 1));
    if dk(def) != d::FN {
        fail(0, format!("internal compiler error: the compiler's own crate for this has no fn `{name}`"));
    }
    FnId::of(def)
}

impl Fx<'_> {
    /// `~n (message, arguments)`: evaluates the arguments and stops. `n` is a place in `WHAT`, or 4 for `assert!`,
    /// whose condition is in the brackets. `~[message, arguments]` is `format_args!`, with another `~` in front of the
    /// message `format_args_nl!`.
    pub(super) fn trap(&mut self) -> E {
        let at = self.p;
        self.p += 1;
        if self.t().kind() == k::LB {
            return self.format_args();
        }
        if self.t().kind() != k::INT || self.peek(1).kind() != k::LP {
            self.err("expected `(`");
        }
        let what = self.t().payload();
        self.p += 1;
        let end = self.p + self.t().payload();
        self.p += 1;
        let tk = self.p;
        let make = self.g.loud && !self.cmode && !self.dead;
        let (mut a, mut b, mut kind) = (0, 0, pn::EXPLICIT);
        if what == 4 {
            self.p = end;
            if make {
                // Where it was written: the copies in macros do not last until the text is made. If it comes from
                // several places that is done now.
                let g = self.g;
                let (mut s, mut e) = (tk, end);
                while g.tok(s).kind() == k::NTO && s + g.tok(s).payload() + 1 == e {
                    s += 1;
                    e -= 1;
                }
                let from = |q: u32| g.origin(q).place();
                let first = from(s).unwrap_or(X0);
                (a, b, kind) = (first, first + (e - s), pn::COND);
                if a >= X0 || b > X0 || (s..e).any(|q| from(q) != Some(a + (q - s))) {
                    let mut t = "assertion failed: ".to_string();
                    g.write_text(s, e, &mut t);
                    (a, b, kind) = (
                        g.obj(Obj {
                            unset: vec![],
                            bytes: t.into_bytes(),
                            relocs: vec![],
                            align: 1,
                            cst: false,
                            own: None,
                            var: false,
                            val: false,
                        }),
                        0,
                        pn::TEXT,
                    );
                }
            }
        } else if make
            && what == 0
            && !self.kctx
            && self.p < end
            && self.g.edition_of(tk) < "2021"
            && !self.texts(tk)
            && self.any_panic(at, end)
        {
        } else if self.p < end || make && what != 0 {
            let old = if self.p < end && what < 2 && self.g.edition_of(tk) < "2021" {
                self.any_message(tk, end, what, make)
            } else {
                None
            };
            let given = self.p < end || old.is_some();
            let (mut out, args, mut lits) = old.unwrap_or_else(|| {
                if self.p < end {
                    self.format(end, false, make)
                } else {
                    Default::default()
                }
            });
            // `panic!("{}", x)` alone does not look at what `x` is: its payload is a `String`.
            if what == 0 && matches!(&out[..], [Piece::Arg { .. }]) {
                lits.fill(Lit::No);
            }
            if make && !self.dead {
                let s = WHAT[what as usize];
                if !s.is_empty() {
                    out.insert(0, Piece::Text(format!("{s}{}", if given { ": " } else { "" }).into_bytes()));
                }
                match self.template(&out, &args, &lits) {
                    Ok(e) => {
                        let base = self.args.len();
                        if let L(p, o) = e.v() {
                            let p = self.addr(p, o);
                            self.push_mem(p, e.ty());
                        }
                        self.st = at;
                        // In a `const fn` a message may be one that is given as a `&str`.
                        let text = self.kctx && matches!(&out[..], [Piece::Arg { kind: 0, .. }]) && {
                            let t = self.sh(args[0].0);
                            let t = if mods(t) != 0 && self.der(t).0 <= MUTREF {
                                self.sh(self.der(t).1)
                            } else {
                                t
                            };
                            t == t::STR
                        };
                        let old = self.kctx;
                        self.kctx = old && !text;
                        let Some(f) = self.panic_fn() else {
                            self.err("unsupported: a panic without the core of Rust")
                        };
                        self.call_end(f, base, ND, 0, Ty::NONE);
                        self.kctx = old;
                    }
                    Err(text) => {
                        a = self.g.obj(Obj {
                            unset: vec![],
                            bytes: text,
                            relocs: vec![],
                            align: 1,
                            cst: false,
                            own: None,
                            var: false,
                            val: false,
                        });
                        kind = pn::TEXT;
                    }
                }
            }
        }
        self.p += 1;
        if !self.dead {
            let loud = self.g.loud;
            self.raw(
                op::TRAP,
                Mode::NONE,
                t::UNIT,
                if loud { a } else { 0 },
                if loud && self.cmode {
                    at
                } else if loud {
                    b
                } else {
                    0
                },
            );
            let st = std::mem::replace(&mut self.st, at);
            self.tell(kind);
            self.st = st;
            self.dead = true;
        }
        self.div = true;
        Self::never()
    }
    /// Is the message at `tk` that of an `unreachable!` before 2021?
    #[cold]
    fn old_unreachable(&self, tk: u32) -> bool {
        let g = self.g;
        g.tok(tk - 1).kind() == k::LP
            && g.tok(tk - 2) == tok(k::INT, 1)
            && g.tok(tk - 3) == odd::TRAP
            && g.edition_of(tk) < "2021"
    }
    /// Until 2018, `panic!(value)` panics with the value itself, whatever it is.
    #[cold]
    fn any_panic(&mut self, at: u32, end: u32) -> bool {
        let g = self.g;
        let Some(f) = g
            .real_std("rt", "begin_panic", 1)
            .filter(|_| !g.feat(Feature::NoStd))
            .map(FnId::of)
        else {
            return false;
        };
        let (fun, base, gv) = (&g.fns[f], self.args.len(), self.fresh(1));
        let ty = self.inst(g.list(fun.params)[0], gv);
        let tk = self.p;
        self.arg(ty, self.hints.len());
        if self.t() == k::COMMA {
            self.p += 1;
        }
        if self.p != end {
            fail(tk, "format argument must be a string literal");
        }
        self.st = at;
        if !self.dead {
            self.call_end(f, base, ND, gv, Ty::NONE);
        }
        true
    }
    /// Until 2018, one argument alone is a value of any type, not a format string. For `unreachable!` it is printed.
    #[cold]
    fn any_message(&mut self, tk: u32, end: u32, what: u32, make: bool) -> Option<Pieces> {
        let mut text = vec![];
        if self.texts(tk) {
            self.x.module = self.module;
            self.x.live = self.scope[self.g.nsym.peek()];
            let q = self.x.piece(tk, false, &mut text);
            if q != end && (self.g.tok(q) != k::COMMA || q + 1 != end) {
                return None;
            }
            self.p = end;
        } else {
            let a = if what != 0 {
                self.fmt_arg(false, make)
            } else {
                let e = self.expr(Ty::NONE, ND);
                let e = self.rv(e);
                let ty = self.sh(e.ty());
                if (self.cmode || self.kctx && !self.of_lib()) && ty != t::STR.with_pointer(REF) {
                    fail(tk, "argument to `panic!()` in a const context must have type `&str`");
                }
                if ty != t::STR.with_pointer(REF) {
                    text.extend(b"Box<dyn Any>");
                    (ty, NOREF)
                } else if !make || self.dead {
                    (ty, NOREF)
                } else {
                    let L(p, _) = self.temp(e).v() else { unreachable!() };
                    (ty, p)
                }
            };
            if self.t() == k::COMMA {
                self.p += 1;
            }
            if self.p != end {
                fail(tk, "format argument must be a string literal");
            }
            if what != 0 {
                self.oblige(self.lang_tr(La::DISPLAY).into(), a.0, Written::at(tk));
            }
            if text.is_empty() {
                return Some((
                    vec![Piece::Arg { arg: 0, kind: 0, flags: PLAIN, width: Count::No, prec: Count::No }],
                    vec![a],
                    vec![Lit::No],
                ));
            }
        }
        Some((vec![Piece::Text(text)], vec![], vec![]))
    }
    /// Is what starts at `q` a string literal, or a macro that gives one?
    fn texts(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        let t = self.g.tok(q);
        t.kind() == k::STR && !matches!(self.g.tok(q + 1).kind(), k::DOT | k::LB)
            || t.kind() == k::MACID
                && matches!(
                    self.g.name(t.payload()),
                    "concat" | "stringify" | "include_str" | "env" | "file" | "module_path"
                )
    }
    #[inline(never)]
    fn format_args(&mut self) -> E {
        let (end, at) = (self.p + self.t().payload(), self.p);
        self.p += 1;
        let line = self.eat(odd::TRAP);
        if self.p == end && !line {
            self.err("requires at least a format string argument");
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        let old = std::mem::replace(&mut self.fmtm, at);
        let (out, args, lits) = self.format(end, line, true);
        (self.nostruct, self.fmtm) = (ns, old);
        self.p += 1;
        if self.dead {
            let ty = self.g.adts[self.lang_adt(La::ARGUMENTS)].ty;
            let v = self.poison(ty);
            return E::new(ty, v);
        }
        match self.template(&out, &args, &lits) {
            Ok(e) => e,
            Err(text) => {
                let d = self.memlocal(self.g.adts[self.lang_adt(La::ARGUMENTS)].ty);
                self.fmt_text(d, text)
            }
        }
    }
    /// The message and the arguments from the cursor to `end`. `line`: with a line feed at the end, and there may be no
    /// message. Gives what `template` wants if `make`; else it is only checked.
    #[inline(never)]
    fn format(&mut self, end: u32, line: bool, make: bool) -> Pieces {
        let g = self.g;
        let tk = self.p;
        let ext = std::mem::take(&mut self.d.ext);
        let mut text = vec![];
        if self.p < end {
            self.x.module = self.module;
            self.x.live = self.scope[g.nsym.peek()];
            if !matches!(self.t().kind(), k::STR | k::NTO | k::MACID) {
                crate::placeholders::no_text(g, tk, end);
            }
            self.p = self.x.piece(tk, false, &mut text);
        }
        // Type and address of each argument, and the text of those that are a string.
        let (mut args, mut names, mut lits): (Vec<(Ty, Ref)>, Vec<(String, usize)>, Vec<Lit>) =
            (vec![], vec![], vec![]);
        // Where the arguments begin, for errors.
        let mut starts: Vec<u32> = vec![];
        while self.p < end {
            self.want(k::COMMA, "`,`");
            if self.p == end {
                break;
            }
            if matches!(self.t().kind(), k::IDENT | k::KW) && self.peek(1) == k::EQ {
                let s = g.name(self.t().payload()).to_string();
                if names.iter().any(|x| x.0 == s) {
                    self.err(format!("duplicate argument named `{s}`"));
                }
                names.push((s, args.len()));
                self.p += 2;
            } else if !names.is_empty() {
                self.err("positional arguments cannot follow named arguments");
            }
            let mut q = self.p;
            while g.tok(q).kind() == k::NTO {
                q += 1;
            }
            lits.push(
                (matches!(g.tok(q).kind(), k::STR | k::INT)
                    && matches!(g.tok(q + 1).kind(), k::COMMA | k::NTC | k::RB | k::RP)
                    && names.is_empty())
                .then(|| g.tok(q))
                .map_or(Lit::No, Lit::Tok),
            );
            self.last_text.0 = NOREF;
            starts.push(self.p);
            let a = self.fmt_arg(ext, make);
            if a.1 == self.last_text.0 && a.1 != NOREF {
                *lits.last_mut().unwrap() = Lit::Obj(self.last_text.1);
            }
            args.push(a);
        }
        if self.p != end {
            self.err("expected `,`");
        }
        let mut all = vec![];
        let mut p = Parse {
            g,
            tk,
            c: String::from_utf8_lossy(&text).chars().collect(),
            i: 0,
            next: 0,
            given: args.len(),
            names,
            used: vec![false; args.len()],
            starts: &starts,
            out: vec![],
            all: &mut all,
            named: vec![],
        };
        p.run();
        if line {
            p.text('\n');
        }
        p.check_used();
        let out = p.out;
        // What a macro makes names no variables.
        if let Some(s) = all.first() {
            let mut q = tk;
            while g.tok(q).kind() == k::NTO {
                q += 1;
            }
            if g.tok(q).kind() != k::STR || self.old_unreachable(tk) {
                fail(tk, format!("there is no argument named `{s}`"));
            }
        }
        for s in all {
            let (a, z) = self.x.word(tk, &s);
            self.p = a;
            starts.push(a);
            let e = self.fmt_arg(ext, make);
            if self.p != z {
                self.err("invalid format string");
            }
            args.push(e);
            lits.push(Lit::No);
        }
        self.p = end;
        for x in &out {
            if let Piece::Arg { arg, kind, width, prec, .. } = x {
                self.oblige(self.lang_tr(KINDS[*kind as usize]).into(), args[*arg].0, Written::at(starts[*arg]));
                for c in [width, prec] {
                    if let Count::Arg(a) = c {
                        self.must(t::USIZE, args[*a].0);
                    }
                }
            }
        }
        (out, args, lits)
    }
    /// Templates, the text behind the last of them, and the arguments that they name in order, each with its kind.
    fn encoded(g: &G, out: &[Piece], lits: &[Lit]) -> (Vec<u8>, Vec<u8>, Vec<(usize, u8)>) {
        let (mut code, mut text, mut slots) = (vec![], vec![], vec![]);
        let mut slot = |x: (usize, u8)| {
            slots.iter().position(|y| *y == x).unwrap_or_else(|| {
                slots.push(x);
                slots.len() - 1
            })
        };
        let flush = |code: &mut Vec<u8>, text: &mut Vec<u8>| {
            let mut s = &text[..];
            while !s.is_empty() {
                let mut n = s.len().min(65535);
                while n < s.len() && s[n] & 0xc0 == 0x80 {
                    n -= 1;
                }
                if n < 0x80 {
                    code.push(n as u8);
                } else {
                    code.push(0x80);
                    code.extend((n as u16).to_le_bytes());
                }
                code.extend(&s[..n]);
                s = &s[n..];
            }
            text.clear();
        };
        let mut next = 0;
        for x in out {
            match x {
                Piece::Text(s) => text.extend(s),
                Piece::Arg { arg, kind: 0, flags: PLAIN, .. } if lits[*arg] != Lit::No => {
                    let t = match lits[*arg] {
                        Lit::Tok(t) => t,
                        Lit::Obj(o) => {
                            text.extend(&g.ob(o as usize).bytes);
                            continue;
                        }
                        Lit::No => unreachable!(),
                    };
                    if t.kind() == k::INT {
                        text.extend(t.payload().to_string().as_bytes())
                    } else {
                        text.extend(str_bytes(g.lit(t.payload()), 0))
                    }
                }
                &Piece::Arg { arg, kind, flags, width, prec } => {
                    flush(&mut code, &mut text);
                    let at = code.len();
                    code.push(0xc0);
                    let i = slot((arg, kind));
                    if flags != PLAIN {
                        code[at] |= 1;
                        code.extend(flags.to_le_bytes());
                    }
                    for (c, one) in [(width, 2), (prec, 4)] {
                        let v = match c {
                            Count::No | Count::Is(0) => continue,
                            Count::Is(n) => n,
                            Count::Arg(a) => {
                                code[at] |= one << 3;
                                slot((a, COUNT)) as u16
                            }
                        };
                        code[at] |= one;
                        code.extend(v.to_le_bytes());
                    }
                    if i != next {
                        code[at] |= 8;
                        code.extend((i as u16).to_le_bytes());
                    }
                    next = i + 1;
                }
            }
        }
        if !code.is_empty() {
            flush(&mut code, &mut text);
            code.push(0);
        }
        (code, text, slots)
    }
    /// What `fmt::Arguments` consists of for this text and so many arguments: a template with the arguments that it
    /// names, or a text. None if it names variables.
    pub(super) fn template_of(&self, text: &str, count: usize) -> Option<Result<(Vec<u8>, Vec<(usize, u8)>), Vec<u8>>> {
        let mut captured = vec![];
        let mut p = Parse {
            g: self.g,
            tk: self.p,
            c: text.chars().collect(),
            i: 0,
            next: 0,
            given: count,
            names: vec![],
            used: vec![false; count],
            starts: &vec![self.p; count],
            out: vec![],
            all: &mut captured,
            named: vec![],
        };
        p.run();
        let out = p.out;
        if !captured.is_empty() {
            return None;
        }
        let (code, text, slots) = Self::encoded(self.g, &out, &vec![Lit::No; count]);
        Some(if code.is_empty() { Err(text) } else { Ok((code, slots)) })
    }
    /// The fn that shows an argument of type `ty` in this way; none for a width or a precision.
    pub(super) fn shown_by(&mut self, kind: u8, ty: Ty) -> Option<Ty> {
        if kind == COUNT {
            return None;
        }
        let f = self.g.traits[self.lang_tr(KINDS[kind as usize])].f0;
        let args = self.g.intern_tuple(&[ty]);
        Some(self.g.intern(Tk::FnDef(f, args)))
    }
    /// The fn that makes a `fmt::Argument` of a width or a precision.
    pub(super) fn maker_of_count(&mut self) -> FnId {
        let ty = self.g.adts[self.lang_adt(La::ARGUMENT)].ty;
        self.core_def(ty, "from_usize")
    }
    /// An array of so many `fmt::Argument`.
    pub(super) fn array_of_arguments(&mut self, count: u32) -> Ty {
        let ty = self.g.adts[self.lang_adt(La::ARGUMENT)].ty;
        self.g.intern(Tk::Array(ty, Len::of(count)))
    }
    /// `fmt::Arguments`, or the text if there is nothing else in it.
    #[inline(never)]
    fn template(&mut self, out: &[Piece], args: &[(Ty, Ref)], lits: &[Lit]) -> Result<E, Vec<u8>> {
        let g = self.g;
        let (code, text, slots) = Self::encoded(g, out, lits);
        let ty = g.adts[self.lang_adt(La::ARGUMENTS)].ty;
        if code.is_empty() {
            return Err(text);
        }
        let d = self.memlocal(ty);
        let o = mk(
            OBJ,
            g.obj(Obj {
                unset: vec![],
                bytes: code,
                relocs: vec![],
                align: 1,
                cst: false,
                own: None,
                var: false,
                val: false,
            }),
        );
        self.store(t::USIZE, d.p, 0, o);
        let a = self.fmt_slots(&slots, args);
        self.store(t::USIZE, d.p, g.pw, a);
        Ok(E::new(ty, L(d.p, 0)))
    }
    /// `fmt::Arguments` at `d` of a text only.
    fn fmt_text(&mut self, d: Dst, text: Vec<u8>) -> E {
        let n = self.imm((text.len() << 1 | 1) as i64);
        let o = self.g.obj(Obj {
            unset: vec![],
            bytes: text,
            relocs: vec![],
            align: 1,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        self.last_text = (d.p, o);
        self.store(t::USIZE, d.p, 0, mk(OBJ, o));
        self.store(t::USIZE, d.p, self.g.pw, n);
        E::new(self.g.adts[self.lang_adt(La::ARGUMENTS)].ty, L(d.p, 0))
    }
    /// The argument at the cursor, as if behind `&`.
    fn fmt_arg(&mut self, ext: bool, make: bool) -> (Ty, Ref) {
        let r = self.fmt_arg1(ext, make);
        self.d.extm = false;
        r
    }
    fn fmt_arg1(&mut self, ext: bool, make: bool) -> (Ty, Ref) {
        (self.d.ext, self.d.under) = (ext, ext);
        let e = self.expr(Ty::NONE, ND);
        (self.d.ext, self.d.under, self.d.extm) = (false, false, ext);
        let ty = self.sh(e.ty());
        if ty == t::NEVER {
            return (ty, self.imm(0));
        }
        // Nobody reads it. A field of a packed struct has to be looked at, but not in the library, whose code would
        // depend on whether any crate has such a struct.
        if !make && !self.incl && matches!(e.v(), Var(_)) && (!self.pk || self.g.in_lib(self.module)) {
            return (ty, NOREF);
        }
        if self.pk {
            self.aligned(e);
        }
        self.fmt = self.fmtm;
        let v = self.addr_of(e);
        self.fmt = 0;
        if self.incl {
            self.note_ref(v, REF, e.ty());
        }
        let r = match v {
            S(r) => r,
            _ => self.no_size(ty, self.p - 1),
        };
        if !make || rk(r) != TMP {
            return (ty, r);
        }
        // What follows may have branches.
        let l = self.newlocal(t::USIZE, 0);
        self.set(l, r);
        (ty, mk(LOC, l))
    }
    /// The array of `rt::Argument`.
    fn fmt_slots(&mut self, slots: &[(usize, u8)], args: &[(Ty, Ref)]) -> Ref {
        let g = self.g;
        let ty = g.adts[self.lang_adt(La::ARGUMENT)].ty;
        let d = self.memlocal(self.g.intern(Tk::Array(ty, Len::of(slots.len() as u32))));
        for (i, &(a, kind)) in slots.iter().enumerate() {
            let off = d.off + i as u32 * 2 * g.pw;
            let (at, r) = args[a];
            if kind == COUNT {
                let base = self.args.len();
                self.push_arg(E::new(t::USIZE.with_pointer(REF), S(r)));
                let e = self.core_fn(ty, "from_usize", base, Dst { p: d.p, off });
                self.put(Dst { p: d.p, off }, e);
                continue;
            }
            // `ArgumentType::Placeholder`.
            let gv = self.ltl.len() as u32;
            self.ltl.push(at);
            let f = g.traits[self.lang_tr(KINDS[kind as usize])].f0;
            let l = self.tuple(&[self.ltl[gv as usize]]);
            let f = self.mkfndef(f, l);
            self.store(t::USIZE, d.p, off, r);
            let f = self.raw(op::FNADDR, Mode::NONE, t::USIZE, 0, f.bits());
            self.store(t::USIZE, d.p, off + g.pw, f);
        }
        d.p
    }
    /// The body of a derived `Debug::fmt` for the value at `a`: calls of the formatter's `debug_struct_fields_finish`
    /// and others, which take the name of the type or variant and those of the fields as one string.
    #[inline(never)]
    pub(super) fn debug(&mut self, ad: &Adt, ty: Ty, a: (Ref, u32), am: Ref, f: E) {
        let g = self.g;
        let f = self.rv(f);
        let ft = g.adts[self.lang_adt(La::FORMATTER)].ty;
        let list = if ad.is_enum() {
            ad.variants
                .run(ad.nvariants)
                .map(|v| {
                    let x = &g.variants[v];
                    (Some(v), x.name, x.kind, x.fields, x.nfields)
                })
                .collect()
        } else {
            vec![(None, ad.name, ad.kind, ad.fields, ad.nfields)]
        };
        // The name of a variant without fields goes to where one call prints it.
        let (short, plain) = (self.label(), list.iter().filter(|x| x.4 == 0).count() > 1);
        let (p, n) = if plain {
            (self.newlocal(t::USIZE, 0), self.newlocal(t::USIZE, 0))
        } else {
            (0, 0)
        };
        for (i, &(v, name, kind, f0, nf)) in list.iter().enumerate() {
            let next = self.label();
            if i + 1 < list.len() {
                let c = self.has(ty, a.0, a.1, v.expect("one of several is a variant"));
                self.br(false, c, next);
            }
            // `Name` or `Name field1 field2`.
            let mut text = g.name(name).as_bytes().to_vec();
            if kind == Form::Named {
                for x in g.fields.slice(f0, nf as usize) {
                    text.push(b' ');
                    text.extend(g.name(x.name).as_bytes());
                }
            }
            let len = self.imm(text.len() as i64);
            let o = mk(
                OBJ,
                g.obj(Obj {
                    unset: vec![],
                    bytes: text,
                    relocs: vec![],
                    align: 1,
                    cst: false,
                    own: None,
                    var: false,
                    val: false,
                }),
            );
            if nf == 0 && plain {
                self.set(p, o);
                self.set(n, len);
                self.jmp(short);
                self.bind(next);
                continue;
            }
            let mut vals = vec![];
            for i in f0.run(nf) {
                let (ft, v) = self.part_at(ty, a.0, a.1, i, am);
                let v = self.addr_of(E::new(ft, v));
                let ft = self.sh(ft);
                vals.push(if let S(r) = v {
                    (r, ft)
                } else {
                    let r = self.ptr_to(ft, REF);
                    let e = self.temp(E::new(r, v));
                    let L(p, _) = e.v() else { unreachable!() };
                    (p, r)
                });
            }
            let base = self.args.len();
            self.push_arg(f);
            self.push_arg(E::new(t::STR.with_pointer(REF), F(o, len)));
            let name = if nf == 0 {
                "write_str".to_string()
            } else {
                format!("debug_struct_field{}_finish", if nf > 5 { "s".to_string() } else { nf.to_string() })
            };
            let d = self.core_def(ft, if nf == 0 { "debug_struct_field1_finish" } else { &name });
            // The list of values, or the last of them.
            let dynd = *g.list(g.fns[d].params).last().unwrap();
            let (dynt, arr) = if nf > 5 {
                let Some(Tk::Slice(e)) = g.itself(g.deref(dynd).1) else {
                    unreachable!()
                };
                (g.deref(e).1, self.memlocal(g.intern(Tk::Array(e, Len::of(nf)))))
            } else {
                (g.deref(dynd).1, ND)
            };
            for (i, &(r, t)) in vals.iter().enumerate() {
                let l = self.tuple(&[t, dynt]);
                let m = self.raw(op::FNADDR, Mode::NONE, t::USIZE, 1, l.bits());
                if nf > 5 {
                    let off = arr.off + i as u32 * 2 * g.pw;
                    self.store(t::USIZE, arr.p, off, r);
                    self.store(t::USIZE, arr.p, off + g.pw, m);
                } else {
                    self.push_arg(E::new(dynd, F(r, m)));
                }
            }
            if nf > 5 {
                let n = self.imm(nf as i64);
                self.push_arg(E::new(dynd, F(arr.p, n)));
            }
            let e = self.core_fn(ft, &name, base, self.rdst);
            self.ret_(E::new(self.ret, e.v()));
            self.bind(next);
        }
        self.bind(short);
        if plain && !self.dead {
            let base = self.args.len();
            self.push_arg(f);
            self.push_arg(E::new(t::STR.with_pointer(REF), F(mk(LOC, p), mk(LOC, n))));
            let e = self.core_fn(ft, "write_str", base, self.rdst);
            self.ret_(E::new(self.ret, e.v()));
        }
        // An enum without variants.
        if !self.dead {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.dead = true;
        }
    }
    /// Calls the fns in statics like `#[link_section = ".init_array"] static F: extern "C" fn() = f;` with what the
    /// program is called with. The loader would do so, but then each format of programs would need such a table.
    #[cold]
    fn before_main(&mut self, args: &[E]) {
        let g = self.g;
        let mut l: Vec<_> = g
            .firsts
            .lock()
            .unwrap()
            .iter()
            .filter(|x| x.1 >= crate::linknames::FIRST)
            .copied()
            .collect();
        // A linker takes those of the program first, then those of what it stands on.
        l.sort_by_key(|x| (x.1, std::cmp::Reverse(g.crate_of(g.consts[x.0].module)), x.0));
        for (c, _) in l {
            let k = &g.consts[c];
            if mods(k.ty.peek()) == 0 && g.hasp(k.ty.peek()) || g.layout(k.ty.peek()).size % 8 != 0 {
                fail(k.tok, "unsupported: a static of this type with code that runs before `main`");
            }
            let u = std::mem::replace(&mut self.uns, true);
            let (L(p, o) | M(p, o)) = self.const_place(c).v() else {
                continue;
            };
            self.uns = u;
            // One fn pointer, or an array of them.
            let mut sig: Vec<Ty> = args.iter().map(|a| a.ty()).collect();
            sig.extend([t::UNIT, t::CABI]);
            let ty = g.intern(Tk::FnPtr(g.intern_tuple(&sig), t::UNMARKED));
            for i in 0..g.layout(k.ty.peek()).size / 8 {
                let base = self.args.len();
                let f = self.load(ty, p, o + 8 * i as u32);
                self.push_arg(E::new(ty, S(f)));
                for a in args {
                    let a = self.pre(*a);
                    self.push_arg(a);
                }
                let a = self.b.gargs.len() as u32;
                self.b.gargs.push(ty);
                self.b.gcalls.push((FPTR.into(), a, 1));
                self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), t::UNIT, base, ND, 1);
            }
        }
    }
    /// The body of the fn that calls `main`: `lang_start(main, argc, argv, 0)`.
    pub(super) fn start(&mut self, args: &[E]) {
        let g = self.g;
        if !g.firsts.lock().unwrap().is_empty() {
            self.before_main(args);
        }
        // `main` may be one of another crate.
        let start = g.start.peek().unwrap();
        let sig = g.fns[start].sig;
        let f = FnId::at(0).run(start.bits()).rev().find(|f| g.fns[*f].sig == sig).unwrap();
        let base = self.args.len();
        let ty = self.mkfndef(f, g.intern_tuple(&[]));
        let e = self.reify(E::new(ty, V::Unit));
        self.push_arg(e);
        for a in args {
            let a = self.pre(*a);
            self.push_arg(a);
        }
        // With WASI the arguments do not come this way.
        if args.is_empty() {
            let z = self.imm(0);
            self.push_arg(E::new(t::ISIZE, S(z)));
            let z = self.imm(0);
            self.push_arg(E::new(g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR), S(z)));
        }
        let z = self.imm(0);
        self.push_arg(E::new(t::U8, S(z)));
        let gv = self.fresh_on(g.fns[f].ret, 1);
        let e = self.call_end(FnId::of(g.real_std("rt", "lang_start", 1).unwrap()), base, ND, gv, Ty::NONE);
        self.ret_(e)
    }
    /// The program of `--test`, with the crate `test` of the library: what is called here is in `lib/test_main.rs`.
    pub(super) fn tests(&mut self, args: &[E]) {
        let (g, base) = (self.g, self.args.len());
        if !g.firsts.lock().unwrap().is_empty() {
            self.before_main(args);
        }
        let (l, start) = (g.test_fns(), FnId::of(g.real_std("rt", "lang_start", 1).unwrap()));
        let m = g
            .crates
            .iter()
            .find(|c| c.name == "derust_tests" && c.metadata == "std")
            .map_or(ModId::TOP, |c| c.root);
        let of = |n: &str| fn_named(g, m, n);
        for t in &l {
            let f = &g.fns[t.f];
            let ty = self.mkfndef(t.f, g.intern_tuple(&[]));
            let e = self.reify(E::new(ty, V::Unit));
            self.push_arg(e);
            self.text_arg(t.name.as_bytes());
            let n = self.imm(t.flags as i64);
            self.push_arg(E::new(t::U32, S(n)));
            self.text_arg(&t.why);
            self.text_arg(&t.expected);
            self.text_arg(t.file.as_bytes());
            for n in [t.line, t.col, t.end] {
                let n = self.imm(n as i64);
                self.push_arg(E::new(t::USIZE, S(n)));
            }
            let gv = self.fresh_on(f.ret, 1);
            self.call_end(of(if t.flags & BENCH != 0 { "bench" } else { "add" }), base, ND, gv, Ty::NONE);
        }
        self.start_with(of("run"), args, start);
    }
    fn text_arg(&mut self, b: &[u8]) {
        let n = self.imm(b.len() as i64);
        let o = self.g.obj(Obj {
            unset: vec![],
            bytes: b.to_vec(),
            relocs: vec![],
            align: 1,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        self.push_arg(E::new(t::STR.with_pointer(REF), F(mk(OBJ, o), n)));
    }
    /// The program of a crate of macros: see `lib/pm_main.rs`.
    pub(super) fn macros(&mut self, args: &[E]) {
        if !self.g.firsts.lock().unwrap().is_empty() {
            self.before_main(args);
        }
        let (g, base) = (self.g, self.args.len());
        let m = g
            .crates
            .iter()
            .find(|c| c.name == "derust_macros" && c.metadata == "std")
            .map_or(ModId::TOP, |c| c.root);
        let of = |n: &str| fn_named(g, m, n);
        let l = g.mac_fns();
        let mut t = format!("derust proc-macro 1\nedition {}\n", g.crates.last().unwrap().edition);
        for x in &l {
            t += ["", "bang ", "attribute ", "derive "][x.kind as usize];
            t += &x.name;
            for h in &x.helpers {
                t.push(' ');
                t += h;
            }
            t.push('\n');
        }
        let n = self.imm(t.len() as i64);
        t.push('\0');
        let o = g.obj(Obj {
            unset: vec![],
            bytes: t.into_bytes(),
            relocs: vec![],
            align: 16,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        self.push_arg(E::new(t::STR.with_pointer(REF), F(mk(OBJ, o), n)));
        self.call_end(of("table"), base, ND, 0, Ty::NONE);
        for x in &l {
            // Its own type parameters, if there are any, are `TokenStream`.
            let ty = self.mkfndef(x.f, g.intern_tuple(&vec![g.token_stream(); g.fns[x.f].np as usize]));
            // For a generic parameter: by address, though there is nothing.
            let l = self.newlocal(ty, MEM);
            self.push_mem(mk(ADDR, l), ty);
            self.text_arg(x.name.as_bytes());
            let gv = self.fresh_on(ty, 1);
            self.call_end(of(["", "bang", "attribute", "derive"][x.kind as usize]), base, ND, gv, Ty::NONE);
        }
        let Some(start) = g.real_std("rt", "lang_start", 1) else {
            self.err("unsupported: a crate of macros without the real std")
        };
        self.start_with(of("serve"), args, FnId::of(start));
    }
    /// `lang_start(run, argc, argv, 0)`.
    fn start_with(&mut self, run: FnId, args: &[E], start: FnId) {
        let (g, base) = (self.g, self.args.len());
        let ty = self.mkfndef(run, g.intern_tuple(&[]));
        let e = self.reify(E::new(ty, V::Unit));
        self.push_arg(e);
        for a in args {
            let a = self.pre(*a);
            self.push_arg(a);
        }
        if args.is_empty() {
            let z = self.imm(0);
            self.push_arg(E::new(t::ISIZE, S(z)));
            let z = self.imm(0);
            self.push_arg(E::new(g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR), S(z)));
        }
        let z = self.imm(0);
        self.push_arg(E::new(t::U8, S(z)));
        let gv = self.fresh_on(g.fns[run].ret, 1);
        let e = self.call_end(start, base, ND, gv, Ty::NONE);
        self.ret_(e)
    }
    /// The fn `name` of core's type `ty`.
    pub(super) fn core_def(&mut self, ty: Ty, name: &str) -> FnId {
        let mut f = self.assoc(ty, self.g.syms.find(name).unwrap());
        if dk(f) == d::CANDS {
            f = self.pick(f, ty, self.p);
        }
        if dk(f) != d::FN {
            self.err(format!("the library has no `{name}`"));
        }
        FnId::of(f)
    }
    /// The fn `core::panicking::panic_fmt`.
    fn panic_fn(&self) -> Option<FnId> {
        let g = self.g;
        let m = g.lookup(g.core.peek().first, g.syms.find("panicking")?, 0);
        if dk(m) != d::MOD {
            return None;
        }
        let f = g.lookup(ModId::of(m), g.syms.find("panic_fmt")?, 1);
        (dk(f) == d::FN).then(|| FnId::of(f))
    }
    /// Does the target have an instruction for this one of LLVM's?
    #[cold]
    pub(super) fn has_simd(&self, fun: &Func) -> bool {
        self.g.llvm_name(fun).is_some_and(|n| match self.g.target.arch {
            crate::target::Arch::Arm64 => crate::neon::knows(n),
            crate::target::Arch::X64 => crate::sse::knows(n),
            crate::target::Arch::Wasm32 => crate::v128::knows(n),
        })
    }
    /// The vector instructions of x86-64 that this fn may use: 0 SSE2, 1 SSSE3, 2 SSE4.1, 3 SSE4.2, 4 AVX, 5 AVX2, 6
    /// AVX512F, 7 AVX512BW, and 8 more with FMA.
    pub(super) fn level(&self) -> u32 {
        if self.g.target.arch == crate::target::Arch::X64 {
            self.g.level(self.cur) << LEVEL
        } else {
            0
        }
    }
    /// The call of an intrinsic that we do not have: that is an error only for a program that comes there.
    #[cold]
    pub(super) fn no_body(&mut self, fun: &Func, ret: Ty, base: usize) -> E {
        let text = format!("unsupported: intrinsic `{}`", self.g.llvm_name(fun).unwrap_or(self.g.name(fun.name)));
        // As if from the image also where such a fn is compiled anew, as with `-C opt=-all`.
        let made = crate::inside() || self.cur.is_some_and(|f| self.g.fns[f].np == 0);
        if !made || !self.g.in_core(self.module) {
            self.err(text);
        }
        self.args.truncate(base);
        if !self.dead {
            let a = self.g.obj(Obj {
                unset: vec![],
                bytes: text.into_bytes(),
                relocs: vec![],
                align: 1,
                cst: false,
                own: None,
                var: false,
                val: false,
            });
            self.raw(op::TRAP, Mode::NONE, t::UNIT, a, 0);
            self.tell(pn::TEXT);
            self.dead = true;
        }
        E::new(ret, self.poison(ret))
    }
    pub(super) fn core_fn(&mut self, ty: Ty, name: &str, base: usize, dst: Dst) -> E {
        let f = self.core_def(ty, name);
        self.call_end(f, base, dst, 0, Ty::NONE)
    }
}
