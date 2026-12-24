// `for` over characters leaves out the surrogates, whatever the bounds are.
fn sum(a: char, b: char) -> (u32, u64) {
    let (mut n, mut h) = (0, 0u64);
    for c in a..=b { n += 1; h = h.wrapping_mul(31).wrapping_add(c as u64); }
    for c in a..b { n += 1; h = h.wrapping_mul(33).wrapping_add(c as u64); }
    (n, h)
}
fn main() {
    for (a, b) in [('\0', char::MAX), ('a', 'z'), ('\u{d7fe}', '\u{e001}'), ('\u{d7ff}', '\u{d7ff}'), ('\u{d7ff}', '\u{e000}'), ('\u{e000}', '\u{e000}'), ('\u{e000}', '\u{e002}'), ('b', 'a')] { println!("{:?}", sum(a, b)); }
    let mut n = 0; for c in '\0'..=char::MAX { n += c.len_utf8(); } println!("{n}");
    let mut n = 0; for c in '\u{d7ff}'..'\u{e000}' { n += c as u32; } println!("{n}");
    let mut n = 0; for c in '\u{d7ff}'..='\u{e000}' { if c == '\u{d7ff}' { continue; } n += c as u32; } println!("{n}");
    let v: Vec<char> = { let mut v = vec![]; 'a: for c in '\u{d7fe}'.. { for d in '\u{d7ff}'..='\u{e001}' { v.push(d); if v.len() > 7 { break 'a; } } v.push(c); } v };
    println!("{v:?}");
    const N: u32 = { let mut n = 0; let mut c = '\u{d7f0}' as u32; while c < 0xe010 { if char::from_u32(c).is_some() { n += 1; } c += 1; } n };
    println!("{N}");
}
