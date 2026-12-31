//! Names that are more than ASCII letters, and what stands right before a literal or a `#`.
use super::blocks::{starts_name, word};
use super::literals::ONE;
use super::{k, key_of, kw, raw_bit, s, tok, Fault, LexErr, Syms, NKW, PREFIX};
use crate::unicode;
use std::sync::atomic::Ordering::*;

/// The start of the identifier right before the character at `q`, unless it is a raw one, a number or the name of a
/// lifetime. `lit`: a suffix of a literal and `#` come before it, as in `"a"r#x`.
#[cold]
pub(super) fn prefix(src: &[u8], begin: usize, q: usize, lit: bool) -> Option<usize> {
    let n = src[begin..q].iter().rev().take_while(|c| word(**c)).count();
    let raw = |at: usize| {
        at > begin + 1
            && src[at - 2..].starts_with(b"r#")
            && (at < begin + 3 || !word(src[at - 3]) && !(lit && matches!(src[at - 3], b'"' | b'\'')))
    };
    // Of a name with others than ASCII letters this may be the end only.
    let all = q - src[begin..q].iter().rev().take_while(|c| **c > 127 || word(**c)).count();
    let life = |at: usize| at > begin && src[at - 1] == b'\'';
    let no = |at: usize| raw(at) || life(at);
    (n != 0 && src[q - n] > b'9' && !(no(q - n) || all < q - n && no(all) && all + unicode::more(&src[all..]) == q))
        .then_some(q - n)
}

/// Can a name start here?
pub(super) fn named(src: &[u8], p: usize) -> bool {
    let c = src[p];
    if c < 128 {
        starts_name(c)
    } else {
        unicode::first(&src[p..]).is_some_and(|c| unicode::starts(c.0))
    }
}

/// The end of the suffix at `p` of a literal, if there is one.
#[cold]
pub(super) fn suffix(src: &[u8], p: usize) -> Result<usize, LexErr> {
    let e = if named(src, p) { p + unicode::more(&src[p..]) } else { p };
    if e == p + 1 && src[p] == b'_' {
        return Err(LexErr(p, Fault::Else("underscore literal suffix is not allowed")));
    }
    Ok(e)
}

/// The symbol and the end of the name at `p`, which has characters that are not ASCII (or none, then it is that of a
/// raw identifier).
#[cold]
pub(super) fn wide_name(src: &[u8], p: usize, syms: &Syms) -> (u32, usize) {
    let e = p + unicode::more(&src[p..]);
    if !src[p..e].is_ascii() {
        if let Some(name) = unicode::nfc(std::str::from_utf8(&src[p..e]).unwrap()) {
            return (syms.intern_made(&name), e);
        }
    }
    (syms.intern(key_of(src, p, e - p), p as u32), e)
}

/// What a character that is not ASCII can be: white space, or part of a name (of a lifetime, if there is an `'`). The
/// kind of the token (`EOF`: none), its symbol, start and end.
#[cold]
pub(super) fn wide(
    src: &[u8],
    begin: usize,
    st: usize,
    syms: &Syms,
    strict: bool,
) -> Result<(u32, u32, usize, usize), LexErr> {
    let Some((c, n)) = unicode::first(&src[st..]) else {
        return Err(LexErr(st, Fault::Else("the file is not valid UTF-8")));
    };
    if matches!(c, '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}') {
        return Ok((k::EOF, 0, st, st + n));
    }
    let mut s = st;
    while s > begin && word(src[s - 1]) {
        s -= 1;
    }
    if s == st && !unicode::starts(c) || !unicode::continues(c) {
        return Err(LexErr(st, Fault::Else("unknown start of token")));
    }
    if s < st && src[s] <= b'9' {
        return Err(LexErr(st, Fault::Else("invalid suffix for number literal")));
    }
    let (sym, e) = wide_name(src, s, syms);
    let life = s < st && s > begin && src[s - 1] == b'\'';
    if strict && (src[e] == b'#' || !life && matches!(src[e], b'"' | b'\'')) {
        return Err(LexErr(s, Fault::Else(PREFIX)));
    }
    if life && src[e] == b'\'' {
        return Err(LexErr(s, Fault::Else(ONE)));
    }
    Ok((if life { k::LIFE } else { k::IDENT }, sym, s, e))
}

/// The token for `k#name`, whose name is at `p`. One that is no keyword is a word that nothing begins with; the real
/// core has such in macros. Contextual keywords stay identifiers. `HASH` with a name: syntax that macros of the library
/// use, `builtin # name` for the rest of the compiler.
#[cold]
pub(super) fn forced(src: &[u8], p: usize, syms: &Syms) -> Result<(u32, usize), LexErr> {
    if [&b"offset_of("[..], b"type_ascribe(", b"field_of(", b"wrap_binder(", b"unwrap_binder(", b"deref("]
        .iter()
        .any(|w| src[p..].starts_with(w))
    {
        let (sym, e) = wide_name(src, p, syms);
        return Ok((tok(k::HASH, sym), e));
    }
    if !src.windows(15).any(|w| w == b"forced_keywords") {
        return Err(LexErr(p - 2, Fault::Else("forced keywords are experimental")));
    }
    let (sym, e) = wide_name(src, p, syms);
    let weak = matches!(&src[p..e], b"auto" | b"default" | b"macro_rules" | b"raw" | b"safe" | b"union");
    Ok((
        if sym < NKW {
            kw(sym)
        } else if weak {
            tok(k::IDENT, sym)
        } else {
            kw(s::ABSTRACT)
        },
        e,
    ))
}

/// The raw identifier whose name is at `p`.
#[cold]
pub(super) fn raw_name(src: &[u8], p: usize, syms: &Syms) -> Result<(u32, usize), LexErr> {
    let (sym, e) = wide_name(src, p, syms);
    syms.raws.fetch_or(raw_bit(sym), Relaxed);
    if matches!(sym, s::CRATE | s::SELF | s::SUPER | s::SELFTY | s::UNDERSCORE) {
        return Err(LexErr(p, Fault::Else("this cannot be a raw identifier")));
    }
    Ok((sym, e))
}
