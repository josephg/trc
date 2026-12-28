//! Macros that are not `macro_rules!`: what the compiler does itself, such as `stringify!` and `include!`.
use super::*;

/// What stands for macros of `core` that say `rustc_builtin_macro`, see `X::builtin`. `~` is `odd::TRAP`, the number
/// behind it says what, see `Fx::trap`.
pub const PRELUDE: &str = r#"
macro_rules! panic { ($($t:tt)*) => { ~0 ($($t)*) } }
macro_rules! unreachable { ($($t:tt)*) => { ~1 ($($t)*) } }
macro_rules! assert { ($c:expr $(,)?) => { if !$c { ~4 ($c) } }; ($c:expr, $($t:tt)+) => { if !$c { ~0 ($($t)+) } } }
macro_rules! format_args { ($($t:tt)*) => { ~[$($t)*] } }
macro_rules! format_args_nl { ($($t:tt)*) => { ~[~ $($t)*] } }
macro_rules! __asm { ($($t:tt)*) => { builtin # asm($($t)*) } }
macro_rules! __naked_asm { ($($t:tt)*) => { builtin # naked_asm($($t)*) } }
macro_rules! __global_asm { ($($t:tt)*) => { const _: () = { #[rustc_global_asm] extern "C" fn global_asm_() { builtin # global_asm($($t)*) } }; } }
macro_rules! pattern_type { ($($t:tt)*) => { ~8 ($($t)*) } }
"#;

impl X<'_> {
    pub(super) fn native(&mut self, n: Native, call: u32, open: u32) -> (u32, u32) {
        let g = self.g;
        let (s, e) = (open + 1, open + g.tok(open).payload());
        let string = |b: &[u8]| tok(k::STR, g.new_str(b));
        let number = |n: usize| tok(k::INTBIG, g.new_text(format!("{n}u32").as_bytes()));
        let none = || {
            if s != e {
                fail(s, "this macro takes no arguments");
            }
        };
        let t = match n {
            Native::Stringify => string(g.text(s, e).as_bytes()),
            Native::Concat => {
                self.depth += 1;
                let mut b = vec![];
                for x in arguments(g, s, e) {
                    if self.piece(x.start, true, &mut b) != x.end {
                        fail(x.start, "expected a literal");
                    }
                }
                self.depth -= 1;
                string(&b)
            }
            Native::ConcatBytes => {
                if g.own(call) && !g.feature("concat_bytes") {
                    fail(call, "use of unstable library feature `concat_bytes`");
                }
                let (mut b, mut q) = (vec![], s);
                while q < e {
                    q = self.bytes(q, false, &mut b);
                    if q < e && g.tok(q) != k::COMMA {
                        fail(q, "expected `,`");
                    }
                    q += 1;
                }
                tok(k::BSTR, g.new_bytes(&b))
            }
            Native::Line => {
                none();
                self.g.note_lined(call);
                number(g.place(g.callpos(call)).0)
            }
            Native::Column => {
                none();
                self.g.note_lined(call);
                number(g.place(g.callpos(call)).1)
            }
            Native::File => {
                none();
                let q = g.srcpos(call);
                string(g.shown_path(g.cut(q).map_or(&g.path, |c| &c.file.path), q).as_bytes())
            }
            Native::ModulePath => {
                none();
                string(g.module_path(self.module).as_bytes())
            }
            Native::Cfg => {
                let mut q = s;
                let r = g.cfg(&mut q);
                if q < e && g.tok(q) == k::COMMA {
                    q += 1;
                }
                if q != e {
                    fail(q, "expected `)`");
                }
                kw(if r { s::TRUE } else { s::FALSE })
            }
            Native::CompileError => {
                let mut b = vec![];
                let q = self.piece(s, false, &mut b);
                if q < e && (q + 1 != e || g.tok(q) != k::COMMA) {
                    fail(q, "compile_error! takes 1 argument");
                }
                fail(call, String::from_utf8_lossy(&b).into_owned())
            }
            Native::CfgSelect => return self.select(call, s, e),
            Native::Include => {
                let p = self.one_str(call, s, e);
                let p = g.beside(call, &p);
                return self.include(call, &p);
            }
            Native::IncludeStr | Native::IncludeBytes => {
                let p = self.one_str(call, s, e);
                let p = g.beside(call, &p);
                let c = g
                    .asset(call, &format!("{}{p}", crate::load::TEXT), NONE)
                    .unwrap_or_else(|e| fail(call, format!("couldn't read `{p}`: {e}")));
                let b = &g.src[c.s..c.e];
                if matches!(n, Native::IncludeStr) {
                    if std::str::from_utf8(b).is_err() {
                        fail(call, format!("`{p}` wasn't a utf-8 file"));
                    }
                    string(b)
                } else {
                    tok(k::BSTR, g.new_bytes(b))
                }
            }
            Native::Env | Native::OptionEnv => {
                let opt = matches!(n, Native::OptionEnv);
                if !opt && !(1..3).contains(&arguments(g, s, e).len()) {
                    fail(call, "`env!()` takes 1 or 2 arguments");
                }
                let mut b = vec![];
                let mut q = self.piece(s, false, &mut b);
                let v = String::from_utf8_lossy(&b).into_owned();
                let mut say = vec![];
                if !opt && q + 1 < e && g.tok(q) == k::COMMA {
                    q = self.piece(q + 1, false, &mut say);
                }
                if q < e && (q + 1 != e || g.tok(q) != k::COMMA) {
                    fail(
                        q,
                        if opt {
                            "option_env! takes 1 argument"
                        } else {
                            "`env!()` takes 1 or 2 arguments"
                        },
                    );
                }
                let c = g
                    .asset(call, &format!("{}{v}", crate::load::ENV), NONE)
                    .unwrap_or_else(|e| fail(call, e));
                let set = !c.file.path.starts_with(crate::load::UNSET);
                let t = string(&g.src[c.s..c.e]);
                if opt {
                    self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
                    let name = |n: &str| tok(k::IDENT, g.sym_of(n, false));
                    let mut l = vec![kw(g.crates[0].dollar), k::PATH, name("option"), k::PATH, name("Option"), k::PATH];
                    // `None::<&'static str>`
                    if set {
                        l.push(name("Some"));
                    } else {
                        l.extend([
                            name("None"),
                            k::PATH,
                            k::LT,
                            k::AND,
                            tok(k::LIFE, s::STATIC),
                            tok(k::IDENT, s::TSTR),
                            k::GT,
                        ]);
                    }
                    for t in l {
                        self.own1(t);
                    }
                    if set {
                        let at = self.pos - self.start;
                        self.own1(k::LP);
                        self.own1(t);
                        self.close(at, k::RP);
                    }
                    return self.done(1);
                }
                if !set {
                    fail(
                        call,
                        if say.is_empty() {
                            format!("environment variable `{v}` not defined at compile time")
                        } else {
                            String::from_utf8_lossy(&say).into()
                        },
                    );
                }
                t
            }
            _ => unreachable!(),
        };
        self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        self.own1(t);
        self.done(1)
    }
    /// What an argument of `concat_bytes!` at `q` adds to `out`; `inner`: an element of an array in there. Returns the
    /// token behind.
    #[cold]
    fn bytes(&mut self, q: u32, inner: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        let close = q + t.payload();
        let whole = |end: u32, e: u32| {
            if end != e {
                fail(end, "expected a byte literal")
            }
        };
        match t.kind() {
            k::NTO => {
                whole(self.bytes(q + 1, inner, out), close);
                return close + 1;
            }
            k::MACID | k::IDENT | k::PATH if at_mac(g, q) => {
                let Expansion { first: s, end: e, after } = self.call(q);
                self.depth += 1;
                whole(self.bytes(s, inner, out), e);
                self.depth -= 1;
                return after;
            }
            k::BYTE => out.push(t.payload() as u8),
            k::BSTR if !inner => out.extend(str_bytes(g.lit(t.payload()), 0)),
            k::BSTR | k::LB if inner => fail(q, "cannot concatenate doubly nested array"),
            k::LB => {
                self.byte_array(q + 1, close, out);
                return close + 1;
            }
            k::INT | k::INTBIG if !inner => fail(q, "cannot concatenate numeric literals"),
            k::INT | k::INTBIG => {
                let (v, suffix) = if t.kind() == k::INT {
                    (t.payload() as u128, 0)
                } else {
                    int_lit(g.lit(t.payload()), 0).unwrap_or_else(|| fail(q, "invalid integer literal"))
                };
                if suffix != 0 && suffix != s::U8 {
                    fail(q, "numeric literal is not a `u8`");
                }
                if v > 255 {
                    fail(q, "numeric literal is out of bounds");
                }
                out.push(v as u8);
            }
            k::STR => fail(q, "cannot concatenate string literals"),
            k::FLOAT => fail(q, "cannot concatenate float literals"),
            k::CHAR => fail(q, "cannot concatenate character literals"),
            k::KW if t == kw(s::TRUE) || t == kw(s::FALSE) => fail(q, "cannot concatenate boolean literals"),
            _ => fail(q, "expected a byte literal"),
        }
        q + 1
    }
    /// The same for what is between brackets, `q..end`: elements, or one and how often.
    #[cold]
    fn byte_array(&mut self, mut q: u32, end: u32, out: &mut Vec<u8>) {
        let g = self.g;
        let mut semi = q;
        while semi < end && g.tok(semi) != k::SEMI {
            semi += if opens(g.tok(semi)) { g.tok(semi).payload() } else { 0 } + 1;
        }
        if semi < end {
            let mut n = semi + 1;
            while g.tok(n).kind() == k::NTO {
                n += 1;
            }
            let times = match g.tok(n).kind() {
                k::INT => g.tok(n).payload() as usize,
                k::INTBIG => int_lit(g.lit(g.tok(n).payload()), 0).map_or(0, |x| x.0 as usize),
                _ => fail(semi + 1, "repeat count is not a positive number"),
            };
            let mut b = vec![];
            if self.bytes(q, true, &mut b) != semi {
                fail(q, "expected a byte literal");
            }
            out.extend(b.repeat(times));
            return;
        }
        while q < end {
            q = self.bytes(q, true, out);
            if q < end && g.tok(q) != k::COMMA {
                fail(q, "expected `,`");
            }
            q += 1;
        }
    }
    /// The only argument, a string.
    fn one_str(&mut self, call: u32, s: u32, e: u32) -> String {
        if s == e {
            fail(call, format!("{}! takes 1 argument", self.g.name(self.g.tok(call).payload())));
        }
        let mut b = vec![];
        let q = self.piece(s, false, &mut b);
        if q < e && (q + 1 != e || self.g.tok(q) != k::COMMA) {
            fail(q, format!("{}! takes 1 argument", self.g.name(self.g.tok(call).payload())));
        }
        String::from_utf8_lossy(&b).into()
    }
    /// The items or the expression in the file `p`.
    fn include(&mut self, call: u32, p: &str) -> (u32, u32) {
        let g = self.g;
        let items = self.scope.is_some() && !self.expr;
        let c = g
            .asset(call, p, if items { self.module } else { NONE })
            .unwrap_or_else(|e| fail(call, format!("couldn't read `{p}`: {e}")));
        let (s, mut e) = (c.base, c.base + c.n);
        if !items {
            if s == e || !begins_expr(g.tok(s)) {
                fail(s, "expected expression");
            }
            let x = skim(g).frag(Fragment::Expr, s);
            // A lint; what follows counts for nothing.
            if x != e && !g.writes("incomplete_include") {
                fail(call, "include macro expected single expression in source");
            }
            e = x;
        }
        self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        self.flat(s, e, None);
        self.done(1)
    }
    /// `cfg_select!`: what the first branch that holds has in its braces, or its expression.
    fn select(&mut self, call: u32, s: u32, e: u32) -> (u32, u32) {
        let g = self.g;
        let (mut q, mut hit) = (s, None);
        while q < e {
            let on = if g.tok(q) == kw(s::UNDERSCORE) {
                q += 1;
                true
            } else {
                g.cfg(&mut q)
            };
            if q >= e || g.tok(q) != k::FATARROW {
                fail(q, "expected `=>`");
            }
            q += 1;
            if q >= e {
                fail(q, "expected expression, found the end of the macro call");
            }
            let (a, b);
            if g.tok(q).kind() == k::LC {
                a = q + 1;
                b = q + g.tok(q).payload();
                q = b + 1;
                if q < e && g.tok(q) == k::COMMA {
                    q += 1;
                }
            } else {
                a = q;
                b = skim(g).frag(Fragment::Expr, q);
                q = b;
                if q < e {
                    if g.tok(q) == k::COMMA {
                        q += 1;
                    } else if !blocklike(g.tok(a)) {
                        fail(q, "expected `,`");
                    }
                }
            }
            if on && hit.is_none() {
                hit = Some((a, b));
            } else if g.tok(a - 1).kind() == k::LC {
                g.cut_group(a - 1);
            }
        }
        let Some((a, b)) = hit else {
            fail(call, "none of the predicates in this `cfg_select` evaluated to true")
        };
        self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        self.flat(a, b, None);
        self.done(1)
    }
    /// The literal at `q`, or what a macro called there expands to, as text; returns the position after it. `any`: not
    /// only strings.
    pub fn piece(&mut self, q: u32, any: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        if t.kind() == k::NTO {
            let e = q + t.payload();
            if self.piece(q + 1, any, out) != e {
                fail(q, "expected a literal");
            }
            return e + 1;
        }
        if t.kind() == k::MACID || matches!(t.kind(), k::IDENT | k::PATH | k::KW) && at_mac(g, q) {
            let Expansion { first: s, end: e, after } = self.call(q);
            self.depth += 1;
            if self.piece(s, any, out) != e {
                fail(q, "expected a literal");
            }
            self.depth -= 1;
            return after;
        }
        if t.kind() == k::STR {
            out.extend(str_bytes(g.lit(t.payload()), 0));
            return q + 1;
        }
        if !any {
            fail(q, "argument must be a string literal");
        }
        let neg = t == k::MINUS;
        if neg {
            out.push(b'-');
        }
        let q = q + neg as u32;
        let t = g.tok(q);
        match t.kind() {
            k::INT => out.extend(t.payload().to_string().as_bytes()),
            k::INTBIG => {
                let Some((v, _)) = int_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid integer literal")
                };
                out.extend(v.to_string().as_bytes());
            }
            k::FLOAT => {
                let Some((v, _)) = float_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid suffix for float literal")
                };
                out.extend(v.as_bytes());
            }
            k::CHAR if !neg => out.extend(char::from_u32(t.payload()).unwrap_or('?').to_string().as_bytes()),
            k::KW if !neg && (t == kw(s::TRUE) || t == kw(s::FALSE)) => out.extend(g.name(t.payload()).as_bytes()),
            _ => fail(q, "expected a literal"),
        }
        q + 1
    }
}

/// Lexes the macros of `core` behind the source: `src` is the source, `end` the end of the space for its text, `out`
/// where the tokens go. Returns the number of tokens.
pub fn lex_prelude(src: crate::atoms::Text, end: usize, out: &[AtomicU32], syms: &Syms) -> usize {
    src.put(end, PRELUDE.as_bytes());
    let all = &src[..end + PRELUDE.len() + 128];
    let n = lex(all, end, end + PRELUDE.len(), out, syms, None, None).unwrap_or_else(|e| panic!("prelude: {}", e.1));
    assert!(n < PTOKS);
    for t in &out[..n] {
        if t.load(Relaxed) == odd::TILDE {
            t.store(odd::TRAP, Relaxed);
        }
    }
    n
}
/// Room for the tokens of `PRELUDE`.
pub const PTOKS: usize = 512;

/// Is `q` a token of `PRELUDE`? They lie behind those of all crates, but belong to core.
#[inline]
pub fn in_prelude(q: u32) -> bool {
    (X0 - PTOKS as u32..X0).contains(&q)
}

/// Enters the macros of `core`: `n` tokens at `p`.
pub fn prelude(g: &G, p: u32, n: u32) {
    let add = |name: u32, m: Macro| {
        g.mac.paths.row(name as usize).set(1);
        g.names
            .set(CORE, MACSYM | name, 0, mkdef(d::MACRO, g.mac.add(Box::leak(Box::new(m)))));
    };
    for (i, native) in [
        Native::Stringify,
        Native::Concat,
        Native::Line,
        Native::Column,
        Native::File,
        Native::ModulePath,
        Native::Cfg,
        Native::CompileError,
        Native::CfgSelect,
        Native::Include,
        Native::IncludeStr,
        Native::IncludeBytes,
        Native::Env,
        Native::OptionEnv,
        Native::ConcatBytes,
    ]
    .into_iter()
    .enumerate()
    {
        let name = s::STRINGIFY + i as u32;
        add(
            name,
            Macro {
                exported: true,
                ctxs: vec![None],
                ..Macro::new(name, native, 0, DefinedIn::Items)
            },
        );
    }
    g.mac.core.put(true);
    let mut q = p;
    while q < p + n {
        let Definition { name, open, after } = rules(g, q);
        add(name, define(g, name, open, DefinedIn::Items, 0));
        q = after;
    }
}
