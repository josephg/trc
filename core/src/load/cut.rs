//! Cuts a file into tokens, and says what is wrong with its text.
use super::{Cut, File, Room, PAD};
use crate::{
    glob::*,
    lex::{self, k, Fault, LexErr, Token},
};
use std::sync::atomic::{AtomicBool, Ordering::*};

/// Lexes a file into `room`.
pub(super) fn lex_whole(g: &G, file: &'static File, p: usize, room: &mut Room) -> Result<&'static Cut, CompileError> {
    if room.te - room.t < file.e - p + 2 {
        room.toks(g, file.e - p + 2);
    }
    let c = lex_at(g, file, p, room.t)?;
    room.t += c.n as usize + 1;
    Ok(c)
}

/// The same, with its first token at `base`.
pub(super) fn lex_at(g: &G, file: &'static File, p: usize, base: usize) -> Result<&'static Cut, CompileError> {
    // `lex_whole`, or who has cut the file, has taken so much room there.
    let out = g.toks.room(base, file.e - p + 2);
    let n = lex::lex(&g.src[..file.e + PAD], p, file.e, out, &g.syms, None, None)
        .and_then(|n| text(g, p, file.e).map(|_| n))
        .map_err(|e| lex_err(g, file, p, e))?;
    Ok(Box::leak(Box::new(Cut::new(p, file.e, base as u32, n as u32, file))))
}

/// Text must be UTF-8, and a CR must be before a LF. The lexer sees that only outside of comments and literals, the CR
/// also not in documentation.
fn text(g: &G, s: usize, e: usize) -> Result<(), LexErr> {
    let t = &g.src[s..e];
    let (mut cr, mut bad, mut i) = (0, false, 0);
    while i < t.len() {
        let mut j = (i + 4096).min(t.len());
        // Not within a character.
        while j < t.len() && t[j] & 0xc0 == 0x80 {
            j += 1;
        }
        let (a, b) = t[i..j].iter().fold((0, 0), |(a, b), c| (a | c, b | (*c == b'\r') as u8));
        cr |= b;
        // Few places have any other character.
        if a >= 128 {
            if std::str::from_utf8(&t[i..j]).is_err() {
                bad = true;
                break;
            }
            if has_turn(&t[i..j]) {
                TURNED.store(true, Relaxed);
            }
        }
        i = j;
    }
    if (cr != 0 || bad) && t.windows(2).any(|w| w[0] == b'\r' && w[1] != b'\n') {
        let buf = lex::buffer(e - s + 130);
        if let Err(x) =
            lex::lex(&g.src[..e + PAD], s, e, &buf, &g.syms, Some(&mut vec![]), Some(&mut Default::default()))
        {
            if matches!(x.1, lex::Fault::BareCr(_)) {
                return Err(x);
            }
        }
    }
    if !bad {
        return Ok(());
    }
    std::str::from_utf8(t)
        .map(|_| ())
        .map_err(|x| LexErr(s + x.valid_up_to(), Fault::Else("the file is not valid UTF-8")))
}

/// Is there a character in some file that changes the direction of the text around it, so that it does not look like
/// what it is?
pub static TURNED: AtomicBool = AtomicBool::new(false);

/// U+202A to U+202E, U+2066 to U+2069.
fn turns(w: &[u8]) -> bool {
    w[0] == 0xe2 && matches!((w[1], w[2]), (0x80, 0xaa..=0xae) | (0x81, 0xa6..=0xa9))
}

#[inline(never)]
fn has_turn(mut t: &[u8]) -> bool {
    if !t.contains(&0xe2) {
        return false;
    } // many bytes at once
    while let Some(i) = t.iter().position(|b| *b == 0xe2) {
        t = &t[i..];
        if t.len() > 2 && turns(t) {
            return true;
        }
        t = &t[1..];
    }
    false
}

/// Finds these: rustc denies them in literals and comments, and elsewhere they are errors. One for each line: the token
/// before it, the lint, and the place.
#[cold]
pub fn turned(g: &G) -> Vec<(u32, u8, (&'static File, usize))> {
    let mut l: Vec<(u32, u8, (&'static File, usize))> = vec![];
    for c in g.files.cuts.iter().filter(|c| c.file.items()) {
        let toks: Vec<u32> = (0..c.n).collect();
        for i in g.src[c.s..c.e].windows(3).enumerate().filter(|x| turns(x.1)).map(|x| c.s + x.0) {
            let q = c.base + toks.partition_point(|q| g.offset(c.base + q) <= i).max(1) as u32 - 1;
            let text = &g.src[c.s..i];
            let line = text.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            if l.last().is_some_and(|x| std::ptr::eq(x.2 .0, c.file) && x.2 .1 >= c.s + line) {
                continue;
            }
            // Documentation counts as a literal.
            let literal = in_documentation(text, line) || matches!(g.tok(q).kind(), k::STR | k::CHAR);
            l.push((
                q,
                if literal {
                    crate::lint::l::text_direction_codepoint_in_literal
                } else {
                    crate::lint::l::text_direction_codepoint_in_comment
                },
                (c.file, i),
            ));
        }
    }
    l
}

/// Is what follows `text` part of documentation, if it is in a comment? `line`: where its last line begins.
fn in_documentation(text: &[u8], line: usize) -> bool {
    let starts = |t: &[u8], by: [&[u8]; 2]| by.iter().any(|b| t.starts_with(b));
    let block = text.windows(2).rposition(|w| w == b"/*");
    starts(text[line..].trim_ascii_start(), [b"///", b"//!"])
        || block.is_some_and(|i| starts(&text[i..], [b"/**", b"/*!"]))
}
/// The error with its place, which for some takes another go.
fn lex_err(g: &G, file: &'static File, p: usize, e: LexErr) -> CompileError {
    let buf = lex::buffer(file.e - p + 130);
    let e = lex::lex(&g.src[..file.e + PAD], p, file.e, &buf, &g.syms, Some(&mut vec![]), None)
        .err()
        .unwrap_or(e);
    let (is_of_brackets, why) = match e.1 {
        lex::Fault::Unmatched | lex::Fault::Mismatched | lex::Fault::Unclosed => (true, Why::Ordinary),
        lex::Fault::Unexpected => (true, Why::Syntax),
        lex::Fault::TooManyDocs => (false, Why::Unsupported),
        lex::Fault::Syntax(_) => (false, Why::Syntax),
        lex::Fault::BareCr(_) | lex::Fault::Else(_) => (false, Why::Ordinary),
    };
    if let Some(error) = is_of_brackets.then(|| crate::brackets::errors(g, file, p)).flatten() {
        return error;
    }
    if e.1 != lex::Fault::Unclosed {
        let (at, text) = crate::mistakes::in_text(&g.src, e.0, e.1.text());
        return CompileError::at((file, at), text).because(why);
    }
    // It shows at the end of the file, but where it opens says more.
    let line = g.src[file.s..e.0].iter().filter(|c| **c == b'\n').count() + 1;
    CompileError::at((file, file.e), "this file contains an unclosed delimiter")
        .label(format!("the `{}` in line {line}", g.src[e.0] as char))
}
