//! Conditional compilation. A predicate is decided where the code that reads tokens meets the attribute: when items are
//! collected, when fields are read, when a body is compiled. Tokens are never changed, so what is cut out costs a jump
//! over it, and code without `cfg` nothing. What is cut out must be tokens with paired brackets; whether it would parse
//! is not looked at (rustc does).
use crate::{collect::OFF, glob::*, lex::*};
use std::sync::{Mutex, OnceLock};

/// What is set: `name` or `name="value"`. As symbols (name, literal or 0), made when the first predicate is met.
struct Set {
    l: Vec<(u32, u32)>,
    // some value has an escape
    esc: bool,
}
/// `old`: of the crates that code in this one needs, by their root.
#[derive(Default)]
pub struct Cfg {
    pub seen: crate::checkcfg::Seen,
    set: OnceLock<Set>,
    old: Mutex<Vec<(u32, &'static Set)>>,
}
impl G {
    /// Is the crate whose code this thread reads of edition 2024 or later?
    pub fn since2024(&self) -> bool {
        let m = crate::image::away();
        if m == 0 { self.crates.last() } else { self.crate_with(m) }
            .unwrap()
            .edition
            .as_str()
            >= "2024"
    }
    /// Any thread may be the first to ask, also while others are lexing: adding symbols is safe at any time.
    fn cfgs(&self) -> &Set {
        let m = crate::image::away();
        if m == 0 {
            return self.cfg.set.get_or_init(|| self.cfg_set(self.crates.last().unwrap()));
        }
        let mut l = self.cfg.old.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = l.iter().find(|x| x.0 == m) {
            return x.1;
        }
        let s: &'static Set = Box::leak(Box::new(self.cfg_set(self.crate_with(m).unwrap())));
        l.push((m, s));
        s
    }
    /// The symbol of a name or, with `lit`, a string literal that no source text has.
    pub fn sym_of(&self, t: &str, lit: bool) -> u32 {
        let at = self.mac.text.0.fetch_add(t.len() + 16, std::sync::atomic::Ordering::Relaxed);
        if at + t.len() + 128 > self.src.len() {
            fail(0, "macros make too much text");
        }
        unsafe {
            std::ptr::copy_nonoverlapping(t.as_ptr(), (self.src.as_ptr() as *mut u8).add(at), t.len());
        }
        self.syms
            .intern(key_of(&self.src[..at + t.len() + 16], at, t.len()) | (lit as u64) << 63, at as u32)
    }
    fn cfg_set(&self, c: &crate::image::Crate) -> Set {
        let add = |t: &str, lit: bool| self.sym_of(t, lit);
        Set {
            l: c.cfgs()
                .map(|x| x.strip_prefix("r#").unwrap_or(x))
                .map(|x| match x.split_once('=') {
                    Some((n, v)) => (add(n, false), add(v, true)),
                    None => (add(x, false), 0),
                })
                .collect(),
            esc: c.cfgs.contains('\\'),
        }
    }
    /// The value of the predicate at `*q`, which moves past it.
    pub fn cfg(&self, q: &mut u32) -> bool {
        self.cfg_value(q, true)
    }
    /// The same for one that is met elsewhere too, or in the arguments of a macro that may drop it: no lint is told
    /// here.
    pub fn cfg_ahead(&self, q: &mut u32) -> bool {
        self.cfg_value(q, false)
    }
    fn cfg_value(&self, q: &mut u32, tell: bool) -> bool {
        let t = self.tok(*q);
        *q += 1;
        if t == kw(s::TRUE) || t == kw(s::FALSE) {
            return t == kw(s::TRUE);
        }
        // `$e:expr` of a macro.
        if t.kind() == k::NTO {
            let e = *q - 1 + t.payload();
            let r = self.cfg_value(q, tell);
            if *q != e {
                fail(*q, "expected a `cfg` predicate");
            }
            *q += 1;
            return r;
        }
        if t.kind() != k::IDENT {
            fail(*q - 1, "expected a `cfg` predicate");
        }
        if self.tok(*q).kind() == k::LP {
            let e = *q + self.tok(*q).payload();
            if !matches!(t.payload(), s::ALL | s::ANY | s::NOT) {
                self.no_predicate(t.payload(), *q - 1);
            }
            *q += 1;
            let (mut all, mut any, mut n) = (true, false, 0);
            while *q < e {
                let r = self.cfg_value(q, tell);
                all &= r;
                any |= r;
                n += 1;
                if *q < e {
                    if self.tok(*q) != k::COMMA {
                        fail(
                            *q,
                            if self.tok(*q) == k::PATH {
                                "malformed `cfg` attribute input: this is no name"
                            } else {
                                "expected `,`"
                            },
                        );
                    }
                    *q += 1;
                }
            }
            *q = e + 1;
            return match t.payload() {
                s::ALL => all,
                s::ANY => any,
                s::NOT if n == 1 => !any,
                _ => fail(e, "invalid `cfg` predicate"),
            };
        }
        let (mut v, at0) = (0, *q - 1);
        if self.tok(*q) == k::EQ {
            // `$l:literal` or `$e:expr` of a macro, perhaps one in the other.
            let (mut at, mut inner) = (*q + 1, 0);
            while self.tok(at).kind() == k::NTO {
                at += 1;
                inner += 1;
            }
            v = self.tok(at);
            if v.kind() != k::STR || (1..=inner).any(|i| self.tok(at + i).kind() != k::NTC) {
                fail(at, "expected a string literal");
            }
            v >>= 6;
            *q = at + 1 + inner;
        } else if self.name(t.payload()).starts_with("target_has_reliable_f") {
            self.needs(at0, crate::mac::RELY);
        }
        if self.own(at0) {
            let n = self.name(t.payload());
            if let Some(x) = crate::mac::CFGS.iter().find(|x| x.0 == n) {
                self.gate(at0, x.1);
            }
            if tell {
                self.expects(at0, v);
            }
        }
        let set = self.cfgs();
        if set.l.contains(&(t.payload(), v)) {
            return true;
        }
        // The same value written in another way.
        let text = |v: u32| str_bytes(self.lit(v), 0);
        v != 0
            && (set.esc || {
                let l = self.lit(v);
                l[1..].iter().find(|c| matches!(c, b'"' | b'\\')) == Some(&b'\\')
            })
            && set.l.iter().any(|c| c.0 == t.payload() && c.1 != 0 && text(c.1) == text(v))
    }
    /// `n(..)` at `q` in a `cfg` is none of `all`, `any` and `not`.
    #[cold]
    fn no_predicate(&self, n: u32, q: u32) -> ! {
        let n = self.name(n);
        let feature = match n {
            "version" => "cfg_version",
            "target" => "cfg_target_compact",
            _ => fail(q, "invalid `cfg` predicate"),
        };
        fail(
            q,
            if self.feature(feature) {
                format!("unsupported: `cfg({n}(..))`")
            } else {
                format!("`cfg({n}(..))` is experimental and subject to change: it needs `#![feature({feature})]`")
            },
        )
    }
    /// The parameter of `f` that is `#[rustc_splat]`, or `NONE`.
    #[cold]
    pub fn splat(&self, f: &crate::glob::Func, check: bool) -> u32 {
        if f.sig == 0 || f.derived() || f.import == 3 {
            return NONE;
        }
        let (mut p, end, mut i, mut r) = (f.sig + 1, f.sig + self.tok(f.sig).payload(), 0, NONE);
        while p < end {
            let (q, x) = if self.tok(p) == k::HASH {
                crate::collect::attrs(self, p)
            } else {
                (p, 0)
            };
            if x & OFF == 0 {
                let n = (p..q)
                    .filter(|q| self.tok(*q).kind() == k::IDENT && self.name(self.tok(*q).payload()) == "rustc_splat")
                    .count();
                if check && (n > 1 || n != 0 && (r != NONE || f.vari || f.cabi || self.rust_call(f))) {
                    fail(p, "`rustc_splat` can be used once in a list of parameters, and not with `extern`");
                }
                if n != 0 {
                    r = i;
                }
                i += 1;
            }
            p = self.skip_field(q, end);
        }
        r
    }
    /// The end of a field at `q` in a list that ends at `end`, after the comma.
    pub fn skip_field(&self, mut q: u32, end: u32) -> u32 {
        let mut d = 0;
        while q < end {
            let t = self.tok(q);
            match t.kind() {
                k::COMMA if d <= 0 => return q + 1,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE if d > 0 => d -= 1,
                k::SHREQ if d > 0 => d -= 2,
                _ => {}
            }
            q += 1;
        }
        end
    }
    /// The same for a generic parameter with the attributes at `q`: where it starts, or after it.
    #[cold]
    pub fn generic_attrs(&self, q: u32) -> u32 {
        let (mut q, r) = crate::collect::attrs(self, q);
        if matches!(self.tok(q).kind(), k::GT | k::SHR | k::GE | k::SHREQ) || self.tok(q) == k::COMMA {
            fail(q - 1, "attribute without generic parameters");
        }
        if r & OFF == 0 {
            return q;
        }
        let mut d = 0;
        loop {
            let t = self.tok(q);
            match t.kind() {
                k::COMMA if d == 0 => return q + 1,
                k::GT | k::SHR if d == 0 => return q,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE if d > 0 => d -= 1,
                k::SHREQ if d > 0 => d -= 2,
                _ => {}
            }
            q += 1;
        }
    }
    /// Fails if there is nothing at `q` that the attributes before it could belong to.
    pub fn attributed(&self, q: u32, end: u32) {
        if q >= end || matches!(self.tok(q).kind(), k::EOF | k::RC | k::RP) {
            fail(q - 1, "expected something after this attribute");
        }
    }
    /// Does an item start at `q`, where a statement may?
    pub fn item_at(&self, q: u32) -> bool {
        let (t, n) = (self.tok(q), self.tok(q + 1));
        t == tok(k::IDENT, s::AUTO) && n == kw(s::TRAIT)
            || t == UNI && n.kind() == k::IDENT
            || t.kind() == k::KW
                && match t.payload() {
                    s::PUB
                    | s::ENUM
                    | s::FN
                    | s::IMPL
                    | s::MOD
                    | s::STRUCT
                    | s::TRAIT
                    | s::TYPE
                    | s::USE
                    | s::EXTERN => true,
                    s::STATIC => n.kind() == k::IDENT || n == kw(s::MUT),
                    s::CONST => !matches!(n.kind(), k::LC | k::OR | k::OROR) && n != kw(s::MOVE),
                    s::MACRO => n.kind() == k::IDENT,
                    s::UNSAFE => n.kind() != k::LC,
                    s::ASYNC => {
                        n == kw(s::FN) || n == kw(s::UNSAFE) || n == kw(s::EXTERN) || n == GENI && self.gen_fn(q + 1)
                    }
                    _ => false,
                }
            || t == GENI && self.gen_fn(q)
    }
    /// Is the `gen` at `q` a keyword, before a block or a fn?
    #[cold]
    pub fn gen_at(&self, q: u32) -> bool {
        self.gen_fn(q) || {
            let n = self.tok(q + 1);
            (n.kind() == k::LC || n == kw(s::MOVE) && self.tok(q + 2).kind() == k::LC) && self.edition_of(q) >= "2024"
        }
    }
    #[cold]
    pub fn gen_fn(&self, q: u32) -> bool {
        let n = self.tok(q + 1);
        self.tok(q) == GENI
            && (n == kw(s::FN) || n == kw(s::UNSAFE) || n == kw(s::EXTERN))
            && self.edition_of(q) >= "2024"
    }
    /// What `f`, an `async` or `gen` fn, makes: `Clo::kind`.
    #[cold]
    pub fn flow_of(&self, f: &Func) -> u8 {
        let mut q = self.fn_word(f).expect("an async fn is written");
        while self.tok(q) != kw(s::ASYNC) && self.tok(q) != GENI {
            q -= 1;
        }
        match self.tok(q) {
            GENI if self.tok(q - 1) == kw(s::ASYNC) => crate::glob::AGEN,
            GENI => crate::glob::GENR,
            _ => crate::glob::CORO,
        }
    }
    /// Is the token at `q` a keyword that an item may start with, not that of `*const T` or `fn(T)`?
    pub fn item_kw(&self, q: u32) -> bool {
        let t = self.tok(q);
        t == UNI && self.tok(q + 1).kind() == k::IDENT
            || t.kind() == k::KW
                && t.payload() < 64
                && ITEMS >> (t >> 6) & 1 != 0
                && if t == kw(s::CONST) {
                    self.tok(q - 1) != k::STAR && self.tok(q + 1).kind() != k::LC
                } else {
                    t != kw(s::FN) || self.tok(q + 1).kind() != k::LP
                }
    }
    /// Is the fn with its name at `q` one with `async`?
    #[inline]
    pub fn is_async(&self, q: u32) -> bool {
        let mut q = q - 2;
        if self.tok(q).kind() == k::STR {
            q -= 1;
        }
        if self.tok(q) == kw(s::EXTERN) {
            q -= 1;
        }
        if self.tok(q) == kw(s::UNSAFE) {
            q -= 1;
        }
        self.tok(q) == kw(s::ASYNC) || self.tok(q) == GENI
    }
    /// Is the `const` at `q` that of a fn?
    #[inline]
    pub fn const_fn(&self, q: u32) -> bool {
        self.tok(q) == kw(s::CONST)
            && matches!(self.tok(q + 1), x if x == kw(s::FN) || x == kw(s::UNSAFE) || x == kw(s::EXTERN))
    }
    /// Is it that of a trait or an impl: `const unsafe trait`?
    #[inline]
    pub fn const_trait(&self, q: u32) -> bool {
        if self.tok(q) != kw(s::CONST) {
            return false;
        }
        let mut n = q + 1;
        if self.tok(n) == kw(s::UNSAFE) {
            n += 1;
        }
        if self.tok(n) == tok(k::IDENT, s::AUTO) {
            n += 1;
        }
        self.tok(n) == kw(s::TRAIT) || self.tok(n) == kw(s::IMPL)
    }
    pub fn skip_item(&self, mut q: u32) -> u32 {
        self.attributed(q, NONE);
        // `d`: depth of `<`. Braces in there are arguments.
        let (mut semi, mut first, mut d) = (false, true, 0);
        loop {
            let t = self.tok(q);
            match t.kind() {
                k::EOF | k::RC => fail(q, "unexpected end of an item"),
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE if d > 0 => d -= 1,
                k::SHREQ if d > 0 => d -= 2,
                k::KW if t == kw(s::UNSAFE) && self.tok(q + 1) == kw(s::ASYNC) => {
                    fail(q + 1, "expected `extern` or `fn`, found `async`")
                }
                k::SEMI => return q + 1,
                // A module that ends in another chunk: only a walk in one piece can skip it.
                k::LC if t.payload() == 0 => fail(q, "unclosed bracket"),
                k::LC if !semi && d <= 0 => return q + t.payload() + 1,
                // A `block` that a macro was given.
                k::NTO if !semi && d <= 0 && self.tok(q + 1).kind() == k::LC => return q + t.payload() + 1,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::IDENT if first && default_item(self, q) => {
                    q += 1;
                    continue;
                }
                k::KW if first => match t.payload() {
                    s::PUB => {
                        q += 1;
                        if self.tok(q).kind() == k::LP {
                            q += self.tok(q).payload() + 1;
                        }
                        continue;
                    }
                    s::USE | s::STATIC | s::TYPE => semi = true,
                    s::CONST => semi = matches!(self.tok(q + 2), k::COLON) || self.tok(q + 1) == kw(s::UNDERSCORE),
                    _ => {}
                },
                _ => {}
            }
            first = false;
            q += 1;
        }
    }
    /// Skips attributes and all that they cut out, up to `end`: the position of what stays, or `end`. `skip`: finds the
    /// end of what is cut out.
    pub fn present(&self, mut p: u32, end: u32, skip: impl Fn(u32) -> u32) -> u32 {
        while p < end && self.tok(p) == k::HASH {
            let (q, r) = if end == NONE {
                crate::collect::variant_attrs(self, p)
            } else {
                crate::collect::attrs(self, p)
            };
            self.attributed(q, end);
            if r & OFF == 0 {
                return q;
            }
            p = skip(q);
        }
        p
    }
}
/// Is the word at `q` the `default` of `default fn`, `default type`, `default impl` ..?
pub fn default_item(g: &G, q: u32) -> bool {
    let (t, n) = (g.tok(q), g.tok(q + 1));
    n.kind() == k::KW
        && matches!(n.payload(), s::FN | s::TYPE | s::CONST | s::UNSAFE | s::ASYNC | s::EXTERN | s::IMPL)
        && t.kind() == k::IDENT
        && g.name(t.payload()) == "default"
}
