//! Line breaks as rustfmt sets them, more or less. Expressions are strings with marks in them:
//! `{` BRACE a, SEP b END `}` or `(` PAREN a, SEP b END `)`, where all breaks of a group are taken or none, BLOCK for groups that are always broken,
//! and DOT before the calls of a chain.
pub const DOT: char = '\x01';
pub const BRACE: char = '\x03';
pub const SEP: char = '\x04';
pub const END: char = '\x05';
pub const PAREN: char = '\x06';
pub const BLOCK: char = '\x0e';
/// `{` BODY a END `}`: a block with one expression, without a comma.
pub const BODY: char = '\x0f';

const WIDTH: usize = 98;

/// Length if nothing is broken; `None` if something must be.
fn flat(s: &[char]) -> Option<usize> {
    let mut n = 0;
    let mut st = vec![];
    for &c in s {
        match c { BLOCK => return None, BRACE | BODY => { st.push(1); n += 1 } PAREN => st.push(0), END => n += st.pop().unwrap_or(0), SEP => n += 1, DOT => {} _ => n += 1 }
    }
    Some(n)
}
fn close(s: &[char], at: usize) -> usize {
    let mut d = 0;
    for (i, &c) in s.iter().enumerate().skip(at) {
        if [BRACE, PAREN, BLOCK, BODY].contains(&c) { d += 1 }
        if c == END { d -= 1; if d == 0 { return i; } }
    }
    panic!("a group is not closed: {}", s.iter().collect::<String>())
}
fn put_flat(s: &[char], out: &mut String) {
    let mut st = vec![];
    for &c in s {
        match c { BRACE | BODY => { st.push(true); out.push(' ') } PAREN => st.push(false), END => if st.pop() == Some(true) { out.push(' ') }, SEP => out.push(' '), DOT => {} _ => out.push(c) }
    }
}
fn put(s: &[char], mut col: usize, ind: usize, out: &mut String) -> usize {
    if let Some(n) = flat(s) { if col + n <= WIDTH { put_flat(s, out); return col + n; } }
    // A chain is broken if it is the outermost thing that can be, and long.
    let mut depth = 0;
    let dots = s.iter().filter(|&&c| { if [BRACE, PAREN, BLOCK, BODY].contains(&c) { depth += 1 } if c == END { depth -= 1 } depth == 0 && c == DOT }).count();
    let chain = dots >= 2;
    let mut i = 0;
    let mut ind = ind;
    let mut first = true;
    while i < s.len() {
        match s[i] {
            DOT => { if chain { if first { ind += 1; first = false; } out.push('\n'); out.push_str(&"    ".repeat(ind)); col = 4 * ind; } }
            k @ (BRACE | PAREN | BLOCK | BODY) => {
                let e = close(s, i);
                let body = &s[i + 1..e];
                let fits = flat(&s[i..=e]).is_some_and(|n| col + n <= WIDTH - 6);
                // A closure alone in brackets does not get lines of its own.
                let alone = k == PAREN && !body.contains(&SEP);
                if fits { put_flat(&s[i..=e], out); col += flat(&s[i..=e]).unwrap(); }
                else if alone { col = put(body, col, ind, out); }
                else {
                    let mut from = 0;
                    let mut d = 0;
                    let pad = "    ".repeat(ind + 1);
                    let part = |a: usize, b: usize, out: &mut String| { out.push('\n'); out.push_str(&pad); put(&body[a..b], 4 * ind + 4, ind + 1, out); };
                    for (j, &c) in body.iter().enumerate() {
                        if [BRACE, PAREN, BLOCK, BODY].contains(&c) { d += 1 }
                        if c == END { d -= 1 }
                        if c == SEP && d == 0 { part(from, j, out); from = j + 1; }
                    }
                    if from < body.len() { part(from, body.len(), out); if k != BLOCK && k != BODY && !body[from..].starts_with(&['.', '.']) { out.push(','); } }
                    out.push('\n'); out.push_str(&"    ".repeat(ind)); col = 4 * ind;
                }
                i = e;
            }
            c => { out.push(c); col += 1; }
        }
        i += 1;
    }
    col
}
/// One statement or item, indented by `ind` steps, with a line end.
pub fn line(s: &str, ind: usize, out: &mut String) {
    let c: Vec<char> = s.chars().collect();
    out.push_str(&"    ".repeat(ind));
    put(&c, 4 * ind, ind, out);
    out.push('\n');
}
