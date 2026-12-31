//! Literals: strings, characters and numbers.
use super::blocks::{digit, starts_name, word};
use super::names::named;
use super::{k, s, Fault, LexErr, PRE};
use crate::{glob::fail, unicode};

const NOEND: &str = "unterminated string";

const CR: &str = "bare CR not allowed in this literal";

const NONASCII: &str = "non-ASCII character in byte literal";

pub(super) const ONE: &str = "character literal may only contain one codepoint";

#[derive(Clone, Copy, PartialEq)]
enum Lit {
    Str,
    Byte,
    C,
}

/// Kind and the place of the first `#` or `"` of the string literal at `st`, and if it is raw.
fn lit_kind(t: &[u8], mut p: usize) -> (Lit, usize, bool) {
    let k = match t[p] {
        b'b' => Lit::Byte,
        b'c' => Lit::C,
        _ => Lit::Str,
    };
    p += (k != Lit::Str) as usize;
    let raw = t[p] == b'r';
    (k, p + raw as usize, raw)
}

/// End of the string literal at `st` whose quote is at `open`; everything in it is valid.
#[inline]
pub(super) fn skip_str(src: &[u8], st: usize, open: usize, end: usize) -> Result<usize, LexErr> {
    let (mut p, mut odd) = (open + 1, st != open);
    loop {
        match src[p] {
            b'"' => break,
            b'\\' => {
                odd = true;
                p += 2
            }
            b'\r' => {
                odd = true;
                p += 1
            }
            0 if p >= end => return Err(LexErr(st, Fault::Else(NOEND))),
            _ => p += 1,
        }
    }
    if odd {
        unescape(src, open + 1, p, lit_kind(src, st).0, &mut |_, _| ())?;
    }
    Ok(p + 1)
}

/// End of the raw string literal at `st`, whose first `#` or `"` is at `p`.
#[cold]
pub(super) fn skip_raw(src: &[u8], st: usize, mut p: usize, end: usize) -> Result<usize, LexErr> {
    let h = src[p..].iter().take_while(|c| **c == b'#').count();
    p += h;
    if src[p] != b'"' {
        return Err(LexErr(p, Fault::Else("found invalid character; only `#` is allowed in raw string delimitation")));
    }
    if h > 255 {
        return Err(LexErr(st, Fault::Else("too many `#` symbols: raw strings may be delimited by up to 255 `#` symbols")));
    }
    let s = p + 1;
    loop {
        p += 1;
        if p >= end {
            return Err(LexErr(st, Fault::Else("unterminated raw string")));
        }
        if src[p] == b'"' && src[p + 1..].iter().take(h).take_while(|c| **c == b'#').count() == h {
            break;
        }
    }
    plain(src, s, p, lit_kind(src, st).0)?;
    Ok(p + 1 + h)
}

/// Checks what stands for itself in a literal.
fn plain(src: &[u8], s: usize, e: usize, kind: Lit) -> Result<(), LexErr> {
    for p in s..e {
        match src[p] {
            b'\r' if src[p + 1] != b'\n' => return Err(LexErr(p, Fault::BareCr(CR))),
            0 if kind == Lit::C => return Err(LexErr(p, Fault::Else("null characters in C string literals are not supported"))),
            128.. if kind == Lit::Byte => return Err(LexErr(p, Fault::Else(NONASCII))),
            _ => {}
        }
    }
    Ok(())
}

/// The escape at `p`: its value, if that is a byte and not a character, and what follows it.
fn escape(src: &[u8], p: usize, kind: Lit) -> Result<(u32, bool, usize), LexErr> {
    let hex = |q: usize, m| (src[q] as char).to_digit(16).ok_or(LexErr(q, Fault::Else(m)));
    Ok(match src[p + 1] {
        b'n' => (10, false, p + 2),
        b'r' => (13, false, p + 2),
        b't' => (9, false, p + 2),
        b'\\' => (92, false, p + 2),
        b'\'' => (39, false, p + 2),
        b'"' => (34, false, p + 2),
        b'0' if kind != Lit::C => (0, false, p + 2),
        b'x' => {
            const M: &str = "invalid character in numeric character escape, or it is too short";
            let v = hex(p + 2, M)? * 16 + hex(p + 3, M)?;
            if kind == Lit::Str && v > 127 {
                return Err(LexErr(p, Fault::Else("out of range hex escape")));
            }
            if kind == Lit::C && v == 0 {
                return Err(LexErr(p, Fault::Else("null characters in C string literals are not supported")));
            }
            (v, kind != Lit::Str, p + 4)
        }
        b'0' => return Err(LexErr(p, Fault::Else("null characters in C string literals are not supported"))),
        b'u' if kind == Lit::Byte => return Err(LexErr(p, Fault::Else("unicode escape in byte string"))),
        b'u' => {
            const M: &str = "incorrect unicode escape sequence";
            if src[p + 2] != b'{' || src[p + 3] == b'_' {
                return Err(LexErr(p, Fault::Else(M)));
            }
            let (mut v, mut q, mut n) = (0, p + 3, 0);
            while src[q] != b'}' {
                if src[q] != b'_' {
                    let d = hex(q, M)?;
                    n += 1;
                    if n > 6 {
                        return Err(LexErr(p, Fault::Else("overlong unicode escape")));
                    }
                    v = v << 4 | d;
                }
                q += 1;
            }
            if n == 0 {
                return Err(LexErr(p, Fault::Else("empty unicode escape")));
            }
            if char::from_u32(v).is_none() {
                return Err(LexErr(p, Fault::Else("invalid unicode character escape")));
            }
            if v == 0 && kind == Lit::C {
                return Err(LexErr(p, Fault::Else("null characters in C string literals are not supported")));
            }
            (v, false, q + 1)
        }
        _ => return Err(LexErr(p, Fault::Else("unknown character escape"))),
    })
}

/// Gives `f` what is between the quotes of a string literal piece by piece: a character, or a byte.
fn unescape(src: &[u8], mut p: usize, e: usize, kind: Lit, f: &mut dyn FnMut(u32, bool)) -> Result<(), LexErr> {
    while p < e {
        let c = src[p];
        if c != b'\\' {
            if c == b'\r' && src[p + 1] == b'\n' {
                p += 1;
                continue;
            }
            if matches!(c, b'\r' | 0 | 128..) {
                plain(src, p, p + 1, kind)?;
            }
            f(c as u32, true);
            p += 1;
            continue;
        }
        // A `\` at the end of a line: the string goes on at the next character that is not white space.
        if src[p + 1] == b'\n' || src[p + 1] == b'\r' && src[p + 2] == b'\n' {
            p += 1;
            while matches!(src[p], b' ' | b'\n' | b'\t' | b'\r') {
                p += 1;
            }
            continue;
        }
        let (v, byte, q) = escape(src, p, kind)?;
        f(v, byte);
        p = q;
    }
    Ok(())
}

/// Value and end of the char or byte literal at `st` whose quote is at `q`.
pub(super) fn quoted(src: &[u8], st: usize, q: usize) -> Result<(u32, usize), LexErr> {
    let (byte, p) = (q != st, q + 1);
    let (v, e) = match src[p] {
        b'\'' => return Err(LexErr(st, Fault::Else("empty character literal"))),
        b'\n' | b'\r' | b'\t' => return Err(LexErr(p, Fault::Else("character constant must be escaped"))),
        b'\\' => {
            let (v, _, e) = escape(src, p, if byte { Lit::Byte } else { Lit::Str })?;
            (v, e)
        }
        c if c < 128 => (c as u32, p + 1),
        _ => {
            let Some((c, n)) = unicode::first(&src[p..]) else {
                return Err(LexErr(p, Fault::Else("invalid UTF-8")));
            };
            if byte {
                return Err(LexErr(p, Fault::Else(NONASCII)));
            }
            (c as u32, p + n)
        }
    };
    if src[e] != b'\'' {
        return Err(LexErr(
            st,
            if src[e..].iter().take_while(|c| **c != b'\n' && **c != 0).any(|c| *c == b'\'') {
                Fault::Else(ONE)
            } else {
                Fault::Else("unterminated character literal")
            },
        ));
    }
    Ok((v, e + 1))
}

/// The text of the string literal at the start of `t`, or of a documentation comment.
pub fn lit_end(t: &[u8]) -> usize {
    if t[0] == b'/' {
        if t[1] == b'/' {
            let e = t.iter().position(|c| matches!(c, b'\n' | 0)).unwrap();
            return e - (t[e - 1] == b'\r') as usize;
        }
        let (mut d, mut p) = (0, 0);
        loop {
            if t[p..].starts_with(b"/*") {
                d += 1;
                p += 2;
            } else if t[p..].starts_with(b"*/") {
                d -= 1;
                p += 2;
                if d == 0 {
                    return p;
                }
            } else {
                p += 1;
            }
        }
    }
    let (_, q, raw) = lit_kind(t, 0);
    if raw {
        return skip_raw(t, 0, q, t.len()).unwrap_or(q);
    }
    let mut e = q + 1;
    while t[e] != b'"' {
        e += 1 + (t[e] == b'\\') as usize;
    }
    e + 1
}

/// How the string literal at the start of `t` is written; the text of a documentation comment as a raw one.
pub fn lit_text(t: &[u8]) -> String {
    if t[0] == b'/' {
        let s = String::from_utf8_lossy(&str_bytes(t, 0)).into_owned();
        let (mut n, mut most) = (0, 0);
        for c in s.bytes() {
            n = if c == b'"' {
                1
            } else if c == b'#' && n > 0 {
                n + 1
            } else {
                0
            };
            most = most.max(n);
        }
        let h = "#".repeat(most);
        format!("r{h}\"{s}\"{h}")
    } else {
        String::from_utf8_lossy(&t[..lit_end(t)]).into()
    }
}

/// Is it a C string?
pub fn is_cstr(t: &[u8]) -> bool {
    t[0] == b'c'
}

/// The value of the byte string whose text begins at `t`, behind its quote, if it has no other escapes than those of
/// `G::new_bytes`. Included files are long: no branches for what is common.
fn hexed(t: &[u8]) -> Option<Vec<u8>> {
    const DIGIT: [u8; 256] = {
        let (mut l, mut i, hex) = ([0; 256], 0, b"0123456789abcdef");
        while i < 16 {
            l[hex[i] as usize] = i as u8;
            l[hex[i].to_ascii_uppercase() as usize] = i as u8;
            i += 1;
        }
        l
    };
    let mut v = Vec::new();
    let mut p = 0;
    loop {
        // A part at a time, as nothing tells the length.
        let mut part = [0; 4096];
        for i in 0..part.len() {
            let w: &[u8; 4] = t[p..].first_chunk()?;
            let x = w[0] == b'\\' && w[1] == b'x';
            if !x && matches!(w[0], b'\\' | b'"' | b'\r') {
                match w[..2] {
                    [b'"', _] => {
                        v.extend_from_slice(&part[..i]);
                        return Some(v);
                    }
                    [b'\\', b'r'] => part[i] = b'\r',
                    [b'\\', c @ (b'"' | b'\\')] => part[i] = c,
                    _ => return None,
                }
                p += 2;
                continue;
            }
            part[i] = std::hint::select_unpredictable(x, DIGIT[w[2] as usize] << 4 | DIGIT[w[3] as usize], w[0]);
            p += std::hint::select_unpredictable(x, 4, 1);
        }
        v.extend_from_slice(&part);
    }
}

/// The value of the string literal at `off`; the lexer has checked it.
pub fn str_bytes(src: &[u8], off: usize) -> Vec<u8> {
    let t = &src[off..];
    let (kind, q, raw) = if t[0] == b'/' {
        (Lit::Str, 0, false)
    } else {
        lit_kind(t, 0)
    };
    if kind == Lit::Byte && !raw {
        if let Some(v) = hexed(&t[q + 1..]) {
            return v;
        }
    }
    let e = lit_end(t);
    let mut v = vec![];
    if t[0] == b'/' || raw {
        let (s, e) = if raw {
            let h = t[q..].iter().take_while(|c| **c == b'#').count();
            (q + h + 1, e - h - 1)
        } else if t[1] == b'/' {
            (3, e)
        } else {
            (3, e - 2)
        };
        for p in s..e {
            if !(t[p] == b'\r' && t[p + 1] == b'\n') {
                v.push(t[p]);
            }
        }
        return v;
    }
    // Mostly as it is written.
    let own = &t[q + 1..e - 1];
    if kind != Lit::C && !own.iter().fold(false, |a, c| a | matches!(c, b'\\' | b'\r')) {
        return own.to_vec();
    }
    let r = unescape(t, q + 1, e - 1, kind, &mut |c, byte| {
        if byte {
            v.push(c as u8)
        } else {
            v.extend(char::from_u32(c).unwrap().encode_utf8(&mut [0; 4]).as_bytes())
        }
    });
    if let Err(e) = r {
        fail(0, e.1.text());
    }
    v
}

/// Does the `.` at `p`, behind a number, belong to it? Not in `1..2` and `1.max(2)`.
#[inline]
pub(super) fn fraction(src: &[u8], p: usize) -> bool {
    let c = src[p + 1];
    c != b'.' && !starts_name(c) && (c < 128 || !named(src, p + 1))
}

/// End and kind of the number at `st`.
#[inline(never)]
pub(super) fn number(src: &[u8], st: usize) -> Result<(usize, u32), LexErr> {
    let run = |p: usize, of: fn(u8) -> bool| p + src[p..].iter().take_while(|c| of(**c) || **c == b'_').count();
    let dot = |p: usize| src[p] == b'.' && fraction(src, p);
    if src[st] == b'0' && matches!(src[st + 1], b'x' | b'o' | b'b') {
        let (e, hex) = (run(st, word), src[st + 1] == b'x');
        digits(src, st, e)?;
        let bare = src[st + 2..e]
            .iter()
            .all(|c| *c == b'_' || if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() });
        return if bare && dot(e) {
            Err(LexErr(st, Fault::Else("only decimal float literals are supported")))
        } else {
            Ok((e, k::INTBIG))
        };
    }
    let mut p = run(st, digit);
    let mut kind = k::INTBIG;
    if dot(p) {
        kind = k::FLOAT;
        p += 1;
        if !digit(src[p]) {
            return Ok((p, kind));
        }
        p = run(p, digit);
    }
    if src[p] | 32 == b'e' {
        kind = k::FLOAT;
        let q = p + 1 + matches!(src[p + 1], b'+' | b'-') as usize;
        p = run(q, digit);
        if !src[q..p].iter().any(|c| *c != b'_') {
            return Err(LexErr(st, Fault::Syntax("expected at least one digit in exponent")));
        }
    }
    let e = run(p, word);
    Ok((
        e,
        if e == p + 3 && matches!(&src[p..e], b"f32" | b"f64" | b"f16") || &src[p..e] == b"f128" {
            k::FLOAT
        } else {
            kind
        },
    ))
}

/// Checks the digits of the number with a radix at `st`.
fn digits(src: &[u8], st: usize, e: usize) -> Result<(), LexErr> {
    let radix = match src[st + 1] {
        b'x' => 16,
        b'o' => 8,
        _ => 2,
    };
    let mut any = false;
    for p in st + 2..e {
        let c = src[p] as char;
        if c == '_' {
            continue;
        }
        if c.to_digit(radix).is_some() {
            any = true;
        } else if c.is_ascii_digit() {
            return Err(LexErr(p, Fault::Else("invalid digit for this base")));
        } else if radix < 16 && c.eq_ignore_ascii_case(&'e') {
            return Err(LexErr(st, Fault::Else("only decimal float literals are supported")));
        } else {
            break;
        }
    }
    if any {
        Ok(())
    } else {
        Err(LexErr(st, Fault::Else("no valid digits found for number")))
    }
}

/// Length of the number that `l` begins with.
pub fn num_end(l: &[u8]) -> usize {
    number(l, 0).map_or(1, |x| x.0)
}

/// The digits of the FLOAT literal at `off` as `f64::from_str` takes them, and its suffix symbol.
pub fn float_lit(src: &[u8], off: usize) -> Option<(String, u32)> {
    let e = number(src, off).ok()?.0;
    let t: String = src[off..e].iter().filter(|c| **c != b'_').map(|c| *c as char).collect();
    let n = t
        .bytes()
        .position(|c| !(c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')))
        .unwrap_or(t.len());
    let suf = match &t[n..] {
        "" => 0,
        "f32" => s::F32,
        "f64" => s::F64,
        "f16" => s::F16,
        "f128" => s::F128,
        _ => return None,
    };
    Some((t[..n].into(), suf))
}

/// Value and suffix symbol of an INTBIG literal at `off`.
pub fn int_lit(src: &[u8], off: usize) -> Option<(u128, u32)> {
    let mut e = off;
    while word(src[e]) {
        e += 1;
    }
    let t = &src[off..e];
    let (radix, body) = match t {
        [b'0', b'x', r @ ..] => (16, r),
        [b'0', b'o', r @ ..] => (8, r),
        [b'0', b'b', r @ ..] => (2, r),
        _ => (10, t),
    };
    let cut = body
        .iter()
        .position(|&c| c != b'_' && (c as char).to_digit(radix).is_none())
        .unwrap_or(body.len());
    let mut v = 0u128;
    let mut any = false;
    for &c in &body[..cut] {
        if c != b'_' {
            any = true;
            v = v
                .checked_mul(radix as u128)?
                .checked_add((c as char).to_digit(radix)? as u128)?;
        }
    }
    if !any {
        return None;
    }
    let suf = &body[cut..];
    if suf.is_empty() {
        return Some((v, 0));
    }
    (s::I128..=s::U128).find(|&i| PRE[i as usize].as_bytes() == suf).map(|i| (v, i))
}
