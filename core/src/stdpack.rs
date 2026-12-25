//! The text of the real library that is in the compiler, `lib/std.z`, made by tools/stdpack.py: the files that our
//! targets need, without the lines that are only a comment, and the notices of all licences. First come lines that say
//! what is there, `NAME ROOT PACKED LENGTH`, up to an empty one, then one stream (RFC 1951) for each of them: a crate
//! of the library with the files that it needs, or `notices`. A stream of files has `PATH LENGTH` and the text for
//! each. See docs/design/shipping-std.md.
use std::collections::HashMap;

static PACK: &[u8] = include_bytes!("lib/std.z");
/// The path of the first file of `name` below `library/`, its stream, and how long that is when it is unpacked.
fn find(name: &str) -> Option<(&'static str, &'static [u8], usize)> {
    let end = PACK.windows(2).position(|w| w == b"\n\n")?;
    let mut at = end + 2;
    for l in std::str::from_utf8(&PACK[..end]).ok()?.lines() {
        let mut l = l.split(' ');
        let (n, root, packed, len) = (l.next()?, l.next()?, l.next()?.parse::<usize>().ok()?, l.next()?.parse().ok()?);
        if n == name {
            return Some((root, PACK.get(at..at + packed)?, len));
        }
        at += packed;
    }
    None
}
pub fn root(name: &str) -> Option<&'static str> {
    find(name).map(|x| x.0)
}
/// All that is needed to compile the crate `name`: path below `library/`, text.
pub fn files(name: &str) -> Option<HashMap<&'static str, &'static [u8]>> {
    let (_, z, len) = find(name)?;
    let (mut t, mut m): (&'static [u8], _) = (inflate(z, len)?.leak(), HashMap::new());
    while !t.is_empty() {
        let n = t.iter().position(|c| *c == b'\n')?;
        let (path, len) = std::str::from_utf8(&t[..n]).ok()?.rsplit_once(' ')?;
        let (text, rest) = t[n + 1..].split_at_checked(len.parse().ok()?)?;
        m.insert(path, text);
        t = rest;
    }
    Some(m)
}
pub fn notices() -> Option<Vec<u8>> {
    let (_, z, len) = find("notices")?;
    inflate(z, len)
}

/// The bits of a stream, from the lowest of each byte on. Behind its end come zeros: `inflate` sees in the length that
/// something is missing.
struct Bits<'a> {
    from: &'a [u8],
    word: u64,
    n: u32,
}
impl Bits<'_> {
    #[inline]
    fn fill(&mut self) {
        while self.n <= 56 {
            let b = match self.from.split_first() {
                Some((b, r)) => {
                    self.from = r;
                    *b
                }
                None => 0,
            };
            self.word |= (b as u64) << self.n;
            self.n += 8;
        }
    }
    #[inline]
    fn drop(&mut self, n: u32) {
        self.word >>= n;
        self.n -= n;
    }
    #[inline]
    fn take(&mut self, n: u32) -> usize {
        if self.n < n {
            self.fill();
        }
        let r = self.word & ((1 << n) - 1);
        self.drop(n);
        r as usize
    }
    /// The next symbol, by a table with all words of `MOST` bits.
    #[inline]
    fn symbol(&mut self, t: &[u16]) -> Option<usize> {
        if self.n < MOST {
            self.fill();
        }
        let e = t[(self.word & ((1 << MOST) - 1)) as usize];
        self.drop(e as u32 & 15);
        (e != 0).then_some(e as usize >> 4)
    }
}
const MOST: u32 = 15;
/// For each word of `MOST` bits, symbol << 4 | length of the code that it begins with, or 0. `lens`: how long the code
/// of each symbol is.
fn table(lens: &[u8]) -> Option<Vec<u16>> {
    let (mut t, mut code) = (vec![0u16; 1 << MOST], 0u32);
    for n in 1..=MOST {
        for (s, _) in lens.iter().enumerate().filter(|x| *x.1 as u32 == n) {
            if code >> n != 0 {
                return None;
            }
            // Codes come with their first bit lowest.
            let first = (code.reverse_bits() >> (32 - n)) as usize;
            for i in (first..1 << MOST).step_by(1 << n) {
                t[i] = (s as u16) << 4 | n as u16;
            }
            code += 1;
        }
        code <<= 1;
    }
    Some(t)
}
/// `len` bytes.
pub fn inflate(z: &[u8], len: usize) -> Option<Vec<u8>> {
    const FAR: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097,
        6145, 8193, 12289, 16385, 24577,
    ];
    const LONG: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227,
        258,
    ];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let (mut b, mut out) = (Bits { from: z, word: 0, n: 0 }, Vec::with_capacity(len));
    loop {
        let last = b.take(1) == 1;
        let (symbols, distances) = match b.take(2) {
            0 => {
                let k = b.n % 8;
                b.drop(k);
                let (n, not) = (b.take(16), b.take(16));
                if n ^ not != 0xffff || out.len() + n > len {
                    return None;
                }
                for _ in 0..n {
                    let c = b.take(8) as u8;
                    out.push(c);
                }
                if last {
                    break;
                }
                continue;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (table(&l)?, table(&[5; 30])?)
            }
            2 => {
                let (nl, nd, nc) = (b.take(5) + 257, b.take(5) + 1, b.take(4) + 4);
                let mut l = [0u8; 19];
                for i in &ORDER[..nc] {
                    l[*i] = b.take(3) as u8;
                }
                let (t, mut l) = (table(&l)?, vec![]);
                while l.len() < nl + nd {
                    let (v, n) = match b.symbol(&t)? {
                        16 => (*l.last()?, 3 + b.take(2)),
                        17 => (0, 3 + b.take(3)),
                        18 => (0, 11 + b.take(7)),
                        v => (v as u8, 1),
                    };
                    l.resize(l.len() + n, v);
                }
                (table(&l[..nl])?, table(l.get(nl..nl + nd)?)?)
            }
            _ => return None,
        };
        loop {
            match b.symbol(&symbols)? {
                c @ 0..256 => {
                    if out.len() == len {
                        return None;
                    }
                    out.push(c as u8);
                }
                256 => break,
                s => {
                    let s = s - 257;
                    let n = *LONG.get(s)? as usize
                        + if (8..28).contains(&s) {
                            b.take(s as u32 / 4 - 1)
                        } else {
                            0
                        };
                    let d = b.symbol(&distances)?;
                    let d = *FAR.get(d)? as usize + if d > 3 { b.take(d as u32 / 2 - 1) } else { 0 };
                    let from = out.len().checked_sub(d)?;
                    if out.len() + n > len {
                        return None;
                    }
                    if d >= n {
                        out.extend_from_within(from..from + n);
                    } else {
                        for i in from..from + n {
                            out.push(out[i]);
                        }
                    }
                }
            }
        }
        if last {
            break;
        }
    }
    (out.len() == len).then_some(out)
}
