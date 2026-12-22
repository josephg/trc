//! Conditional compilation. A predicate is decided where the code that reads tokens meets the attribute: when items are collected, when fields are
//! read, when a body is compiled. Tokens are never changed, so what is cut out costs a jump over it, and code without `cfg` nothing. What is
//! cut out must be tokens with paired brackets; whether it would parse is not looked at (rustc does).
use crate::{collect::OFF, glob::*, lex::*};
use std::sync::OnceLock;

/// What is set: `name` or `name="value"`. As symbols (name, literal or 0), made when the first predicate is met.
pub struct Cfg { pub list: Vec<String>, set: OnceLock<Vec<(u32, u32)>>, /* some value has an escape */ esc: bool }
/// Room that the text of all names needs, in front of what macros make.
pub const TEXT: usize = 1 << 14;
impl Cfg {
    pub fn new(target: &crate::target::Target, more: &[String]) -> Self {
        let mut list = target.cfgs();
        list.extend_from_slice(more);
        let esc = list.iter().any(|x| x.contains('\\'));
        Cfg { list, set: OnceLock::new(), esc }
    }
}
impl G {
    /// Any thread may be the first to ask, also while others are lexing: adding symbols is safe at any time.
    fn cfgs(&self) -> &[(u32, u32)] {
        self.cfg.set.get_or_init(|| {
            let mut at = crate::load::X0 as usize + crate::mac::PRELUDE.len() + 128;
            let end = at + TEXT;
            let mut add = |t: &str, lit: bool| {
                if at + t.len() + 16 > end { fail(0, "too much text in `--cfg`"); }
                unsafe { std::ptr::copy_nonoverlapping(t.as_ptr(), (self.src.as_ptr() as *mut u8).add(at), t.len()); }
                let s = unsafe { std::slice::from_raw_parts(self.src.as_ptr(), at + t.len() + 16) };
                let r = self.syms.intern(key_of(s, at, t.len()) | (lit as u64) << 63, at as u32);
                at += t.len() + 16;
                r
            };
            self.cfg.list.iter().map(|x| match x.split_once('=') { Some((n, v)) => (add(n, false), add(v, true)), None => (add(x, false), 0) }).collect()
        })
    }
    /// The value of the predicate at `*q`, which moves past it.
    pub fn cfg(&self, q: &mut u32) -> bool {
        let t = self.tok(*q);
        *q += 1;
        if t == kw(s::TRUE) || t == kw(s::FALSE) { return t == kw(s::TRUE); }
        if t & 63 != k::IDENT { fail(*q - 1, "expected a `cfg` predicate"); }
        if self.tok(*q) & 63 == k::LP {
            let e = *q + (self.tok(*q) >> 6);
            *q += 1;
            let (mut all, mut any, mut n) = (true, false, 0);
            while *q < e { let r = self.cfg(q); all &= r; any |= r; n += 1; if *q < e { if self.tok(*q) != k::COMMA { fail(*q, "expected `,`"); } *q += 1; } }
            *q = e + 1;
            return match t >> 6 { s::ALL => all, s::ANY => any, s::NOT if n == 1 => !any, _ => fail(e, "invalid `cfg` predicate") };
        }
        let mut v = 0;
        if self.tok(*q) == k::EQ { v = self.tok(*q + 1); if v & 63 != k::STR { fail(*q + 1, "expected a string literal"); } v >>= 6; *q += 2; }
        if self.cfgs().contains(&(t >> 6, v)) { return true; }
        // The same value written in another way.
        let text = |v: u32| str_bytes(self.lit(v), 0);
        v != 0 && (self.cfg.esc || { let l = self.lit(v); l[1..].iter().find(|c| matches!(c, b'"' | b'\\')) == Some(&b'\\') }) && self.cfgs().iter().any(|c| c.0 == t >> 6 && c.1 != 0 && text(c.1) == text(v))
    }
    /// The end of a field at `q` in a list that ends at `end`, after the comma.
    pub fn skip_field(&self, mut q: u32, end: u32) -> u32 {
        let mut d = 0;
        while q < end {
            let t = self.tok(q);
            match t & 63 {
                k::COMMA if d <= 0 => return q + 1,
                k::LP | k::LB | k::LC | k::NTO => q += t >> 6,
                k::LT => d += 1, k::SHL => d += 2, k::GT => d -= 1, k::SHR => d -= 2, k::GE if d > 0 => d -= 1, k::SHREQ if d > 0 => d -= 2,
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
        if matches!(self.tok(q), k::GT | k::COMMA) { fail(q - 1, "expected something after this attribute"); }
        if r & OFF == 0 { return q; }
        let mut d = 0;
        loop {
            let t = self.tok(q);
            match t & 63 { k::COMMA if d == 0 => return q + 1, k::GT | k::SHR if d == 0 => return q, k::LP | k::LB | k::LC => q += t >> 6, k::LT => d += 1, k::SHL => d += 2, k::GT => d -= 1, k::SHR => d -= 2, k::GE if d > 0 => d -= 1, k::SHREQ if d > 0 => d -= 2, _ => {} }
            q += 1;
        }
    }
    /// Fails if there is nothing at `q` that the attributes before it could belong to.
    pub fn attributed(&self, q: u32, end: u32) { if q >= end || matches!(self.tok(q) & 63, k::EOF | k::RC | k::RP) { fail(q - 1, "expected something after this attribute"); } }
    /// The end of the item at `q`, after its attributes.
    pub fn skip_item(&self, mut q: u32) -> u32 {
        self.attributed(q, NONE);
        // `d`: depth of `<`. Braces in there are arguments.
        let (mut semi, mut first, mut d) = (false, true, 0);
        loop {
            let t = self.tok(q);
            match t & 63 {
                k::EOF | k::RC => fail(q, "unexpected end of an item"),
                k::LT => d += 1, k::SHL => d += 2, k::GT => d -= 1, k::SHR => d -= 2, k::GE if d > 0 => d -= 1, k::SHREQ if d > 0 => d -= 2,
                k::SEMI => return q + 1,
                // A module that ends in another chunk: only a walk in one piece can skip it.
                k::LC if t >> 6 == 0 => fail(q, "unclosed bracket"),
                k::LC if !semi && d <= 0 => return q + (t >> 6) + 1,
                k::LP | k::LB | k::LC => q += t >> 6,
                k::KW if first => match t >> 6 {
                    s::PUB => { q += 1; if self.tok(q) & 63 == k::LP { q += (self.tok(q) >> 6) + 1; } continue; }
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
    /// Skips attributes and all that they cut out, up to `end`: the position of what stays, or `end`. `skip`: finds the end of what is cut out.
    pub fn present(&self, mut p: u32, end: u32, skip: impl Fn(u32) -> u32) -> u32 {
        while p < end && self.tok(p) == k::HASH { let (q, r) = crate::collect::attrs(self, p); self.attributed(q, end); if r & OFF == 0 { return q; } p = skip(q); }
        p
    }
}
