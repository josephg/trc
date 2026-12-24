// Comparisons of a few bytes, whose number is known, need no call.
use std::hint::black_box;

macro_rules! sizes { ($($n:literal)*) => {
    fn all(a: &[u8], b: &[u8]) -> u32 {
        let mut same = 0;
        $(
            let (x, y): (&[u8; $n], &[u8; $n]) = (a[..$n].try_into().unwrap(), b[..$n].try_into().unwrap());
            if x == y { same |= 1 << $n; }
            if x[..] != y[..] { same ^= 1 << $n; } else { same ^= 1; }
        )*
        same
    }
} }
sizes!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 20);

#[inline(never)]
fn known(s: &str) -> u32 {
    s.starts_with("a") as u32 | (s.starts_with("abc") as u32) << 1 | (s.ends_with("xyz.rs") as u32) << 2 | ((s == "hello world") as u32) << 3 | (s.starts_with("") as u32) << 4 | (s.starts_with("abcdefghijklmnopq") as u32) << 5
}

fn itself(s: &str) -> (bool, bool) { (s == s, s != s) }

fn in_loop(words: &[&str]) -> usize {
    let mut n = 0;
    for w in words { match *w { "fn" => n += 1, "let" => n += 10, "match" => n += 100, "continue" => n += 1000, "unreachable" => n += 10000, _ => {} } }
    n
}

fn written_between(p: &mut [u8; 4]) -> (bool, bool) {
    let before = p[..] == *b"abcd";
    p[3] = black_box(b'x');
    (before, p[..] == *b"abcd")
}

fn main() {
    let a: Vec<u8> = (1..=20).collect();
    println!("{:b}", all(&a, &black_box(a.clone())));
    for k in 0..20 {
        let mut b = a.clone();
        b[k] ^= 0x80;
        println!("{k} {:b}", all(&a, &b));
    }
    for s in ["", "a", "ab", "abc", "bbc", "abcxyz.rs", "xyz.rs", "yz.rs", "hello world", "hello worlD", "Hello world", "abcdefghijklmnopq", "abcdefghijklmnopQ"] { println!("{s}: {:b}", known(black_box(s))); }
    println!("{:?}", itself(black_box("so")));
    println!("{}", in_loop(&["fn", "let", "Fn", "match", "continue", "watch", "unreachable", "unreachablf", "fn"]));
    println!("{:?}", written_between(&mut black_box(*b"abcd")));
}
