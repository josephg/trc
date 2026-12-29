//! Format strings: `format_args!` in bodies, the messages of panics, and `derive(Debug)`. The form is that of rustc:
//! `fmt::Arguments` is a template (`fmt/mod.rs` of the library says how it is encoded) and an array of
//! `fmt::rt::Argument`, both of which are made here.
use super::*;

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
#[derive(Clone, Copy, PartialEq)]
enum Lit {
    No,
    Tok(u32),
    Obj(u32),
}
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
pub(super) fn fn_named(g: &G, m: ModId, name: &str) -> FnId {
    let def = g.syms.find(name).map_or(Def::NONE, |n| g.lookup(m, n, 1));
    if dk(def) != d::FN {
        fail(0, format!("internal compiler error: the compiler's own crate for this has no fn `{name}`"));
    }
    FnId::of(def)
}

impl Fx<'_> {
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
}
