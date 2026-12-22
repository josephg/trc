#!/usr/bin/env python3
"""Writes core/src/unicode.rs: which characters names may have, and what NFC needs. From Python's own tables."""
import unicodedata as u, os
allc = [chr(i) for i in range(0x80, 0x110000) if not 0xd800 <= i < 0xe000]
def ranges(l):
    r = []
    for c in l:
        if r and r[-1][1] == c - 1: r[-1][1] = c
        else: r.append([c, c])
    return r
hangul = range(0xac00, 0xd7a4)
dec = [(ord(c), [int(x, 16) for x in u.decomposition(c).split()]) for c in allc if ord(c) not in hangul and u.decomposition(c) and u.decomposition(c)[0] != '<']
pairs = [(c, d[0], d[1] if len(d) > 1 else 0) for c, d in dec]
comp = [(a, b, c) for c, a, b in pairs if b and u.normalize('NFC', chr(a) + chr(b)) == chr(c)]
second = {b for _, b, _ in comp} | set(range(0x1161, 0x1176)) | set(range(0x11a8, 0x11c3))
odd = [ord(c) for c in allc if u.combining(c) or ord(c) in second or u.normalize('NFC', c) != c]
ccc = []
for c in allc:
    n = u.combining(c)
    if not n: continue
    if ccc and ccc[-1][1] == ord(c) - 1 and ccc[-1][2] == n: ccc[-1][1] = ord(c)
    else: ccc.append([ord(c), ord(c), n])
def table(doc, name, rows):
    k = len(rows[0]); s = f'/// {doc}\npub static {name}: [({", ".join(["u32"] * k)}); {len(rows)}] = ['
    line = ''
    for r in rows:
        x = '(' + ','.join(f'{v}' if v < 10 else f'{v:#x}' for v in r) + '),'
        if len(line) + len(x) > 180: s += '\n    ' + line; line = ''
        line += x
    return s + '\n    ' + line + '\n];\n'
o = f'//! Made by tools/unicode.py from Unicode {u.unidata_version}. ASCII is not in here.\n'
o += table('XID_Start: what a name may start with; first and last of each range.', 'START', ranges(ord(c) for c in allc if c.isidentifier()))
o += table('XID_Continue: what may follow.', 'MORE', ranges(ord(c) for c in allc if ('a' + c).isidentifier()))
o += table('A name with none of these is in NFC.', 'ODD', ranges(odd))
o += table('Combining classes that are not 0.', 'CLASSES', ccc)
o += table('Canonical decompositions but those of Hangul: the character, and one or two (else 0) others. Sorted by the first.', 'APART', pairs)
o += table('Compositions but those of Hangul: two characters, and the one they make. Sorted.', 'TOGETHER', sorted(comp))
open(os.path.dirname(os.path.abspath(__file__)) + '/../core/src/unicode.rs', 'w').write(o + '''
fn within(t: &[(u32, u32)], c: u32) -> bool { t.get(t.partition_point(|r| r.1 < c)).is_some_and(|r| r.0 <= c) }
pub fn starts(c: char) -> bool { c.is_ascii_alphabetic() || c == '_' || within(&START, c as u32) }
pub fn continues(c: char) -> bool { c.is_ascii_alphanumeric() || c == '_' || within(&MORE, c as u32) }
/// Bytes at the start of `t`, valid UTF-8 up to there, that a name can continue with.
pub fn more(t: &[u8]) -> usize {
    let mut p = 0;
    while let Some((c, n)) = first(&t[p..]) { if !continues(c) { break; } p += n; }
    p
}
/// The first character, and its length.
pub fn first(t: &[u8]) -> Option<(char, usize)> {
    let n = match *t.first()? { c if c < 0x80 => 1, c if c >= 0xf0 => 4, c if c >= 0xe0 => 3, _ => 2 };
    std::str::from_utf8(t.get(..n)?).ok()?.chars().next().map(|c| (c, n))
}
/// `s` in normal form C, if that is not what it is in.
pub fn nfc(s: &str) -> Option<String> {
    if !s.chars().any(|c| within(&ODD, c as u32)) { return None; }
    let class = |c: u32| CLASSES.get(CLASSES.partition_point(|r| r.1 < c)).map_or(0, |r| if r.0 <= c { r.2 } else { 0 });
    fn apart(c: u32, o: &mut Vec<u32>) {
        if (0xac00..0xd7a4).contains(&c) { let i = c - 0xac00; o.extend([0x1100 + i / 588, 0x1161 + i % 588 / 28]); if i % 28 != 0 { o.push(0x11a7 + i % 28); } return; }
        match APART.binary_search_by_key(&c, |r| r.0) { Ok(i) => { let (_, a, b) = APART[i]; apart(a, o); if b != 0 { apart(b, o); } } _ => o.push(c) }
    }
    let mut v = vec![];
    for c in s.chars() { apart(c as u32, &mut v); }
    let mut i = 0;
    while i < v.len() { let mut e = i; while e < v.len() && class(v[e]) != 0 { e += 1; } v[i..e].sort_by_key(|c| class(*c)); i = e + 1; }
    let pair = |a: u32, b: u32| if (0x1100..0x1113).contains(&a) && (0x1161..0x1176).contains(&b) { Some(0xac00 + ((a - 0x1100) * 21 + b - 0x1161) * 28) }
        else if (0xac00..0xd7a4).contains(&a) && (a - 0xac00) % 28 == 0 && (0x11a8..0x11c3).contains(&b) { Some(a + b - 0x11a7) }
        else { TOGETHER.binary_search_by_key(&(a, b), |r| (r.0, r.1)).ok().map(|i| TOGETHER[i].2) };
    let mut o: Vec<u32> = vec![];
    let (mut base, mut last) = (None, 0); // the last character of class 0, and the class of the one before this
    for c in v {
        let k = class(c);
        if let Some(b) = base { let b: usize = b; if b + 1 == o.len() || last < k && last != 0 { if let Some(x) = pair(o[b], c) { o[b] = x; continue; } } }
        if k == 0 { base = Some(o.len()); }
        last = k; o.push(c);
    }
    let r: String = o.into_iter().map(|c| char::from_u32(c).unwrap()).collect();
    (r != s).then_some(r)
}
''')
