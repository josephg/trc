//! What makes programs faster and can be switched on and off, and the numbers for divisions by a constant.

/// How much time to spend on faster programs, `-C opt-level`: 0, `quick` (also 1, 2, `s` and `z`), and `max` (also 3
/// and `-O`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    None,
    Quick,
    /// What costs the compiler much time: nothing yet that `Quick` does not do.
    Max,
}
impl Level {
    /// Numbers as in rustc: its highest is what `-O` and cargo's release builds ask for.
    pub fn of(name: &str) -> Option<Level> {
        Some(match name {
            "0" => Level::None,
            "1" | "2" | "s" | "z" | "quick" => Level::Quick,
            "3" | "max" => Level::Max,
            _ => return None,
        })
    }
}
/// Name; the first level at which it is on.
const TABLE: &[(&str, Level)] = &[
    ("floats", Level::None),
    ("div", Level::Quick),
    ("arrays", Level::None),
    ("inline", Level::Quick),
    ("split", Level::Quick),
    ("values", Level::Quick),
    ("cse", Level::Quick),
    ("jumps", Level::Quick),
    ("loops", Level::Quick),
    ("modes", Level::None),
    ("drops", Level::Quick),
    ("select", Level::Quick),
    ("fills", Level::Quick),
    ("place", Level::Quick),
    ("vectors", Level::Quick),
];
/// Temporaries that wait across jumps and calls stay in float registers if they are floats.
pub const FLOATS: u32 = 1;
/// Division by a constant without a division.
pub const DIV: u32 = 2;
/// Arrays of constants are data.
pub const ARRAYS: u32 = 4;
/// Bodies of small fns in place of calls, see `inline.rs`.
pub const INLINE: u32 = 8;
/// Aggregates whose address goes nowhere as one local per part; what is known in place of what is read (also in
/// `inline.rs`).
pub const SPLIT: u32 = 16;
pub const VALUES: u32 = 32;
/// What was computed or loaded before is not computed again (there too).
pub const CSE: u32 = 64;
/// A jump goes at once where it ends up, also through a test whose outcome is known there.
pub const JUMPS: u32 = 128;
/// What is the same in every round of a loop is loaded or computed before it.
pub const LOOPS: u32 = 256;
/// An element of an array is read and written by base and index in one instruction, a constant is written without a
/// register.
pub const MODES: u32 = 512;
/// The pass also changes and takes in bodies with something to drop.
pub const DROPS: u32 = 1024;
/// Two values are computed and one is picked, in place of a jump around one of them, see `select.rs`.
pub const SELECT: u32 = 2048;
/// A loop that only writes the same byte is a call of `memset`.
pub const FILLS: u32 = 4096;
/// Small loops lie within one line of the cache, see `nudge.rs`.
pub const PLACE: u32 = 8192;
/// Values of vector types live in registers, see `vecs.rs`.
pub const VECTORS: u32 = 16384;
/// All of that for bodies of the library that the program makes the code of, also without `-O`. Not in the table: `all`
/// does not mean it.
pub const LIB: u32 = 1 << 30;
/// The way of `max`, see `max.rs`. Not in the table until it is finished.
pub const PIPELINE: u32 = 1 << 28;
/// `opt-level=s` or `z`, which only wasm knows: fewer bodies in place of calls. Not in the table.
pub const SMALL: u32 = 1 << 29;
/// Without the checks for overflow; not in the table, since it changes what a program does.
pub const WRAP: u32 = 1 << 31;
const _: () = assert!(crate::attr::apart(&[
    FLOATS, DIV, ARRAYS, INLINE, SPLIT, VALUES, CSE, JUMPS, LOOPS, MODES, DROPS, SELECT, FILLS, PLACE, VECTORS, LIB,
    WRAP, SMALL, PIPELINE
]));

#[derive(Clone, Copy, PartialEq)]
pub struct Opt {
    pub on: u32,
    /// How many instructions a fn may have to be taken in.
    pub limit: u32,
}
impl Opt {
    #[inline(always)]
    pub fn has(self, x: u32) -> bool {
        self.on & x != 0
    }
    pub fn level(level: Level) -> Opt {
        Opt {
            on: TABLE.iter().enumerate().map(|(i, x)| ((x.1 <= level) as u32) << i).sum::<u32>() | LIB,
            limit: 16,
        }
    }
    /// `+div,-floats`, one after the other; `+all` and `-all` for every one.
    pub fn change(&mut self, l: &str) -> Result<(), String> {
        for x in l.split(',').filter(|x| !x.is_empty()) {
            let n = x.trim_start_matches(['+', '-']);
            if let Some(v) = n.strip_prefix("inline=") {
                self.limit = v.parse().map_err(|_| format!("`{n}` needs a number"))?;
                self.on |= INLINE;
                continue;
            }
            let m = match TABLE.iter().position(|t| t.0 == n) {
                Some(i) => 1 << i,
                None if n == "all" => (1 << TABLE.len()) - 1,
                None if n == "lib" => LIB,
                None if n == "pipeline" => PIPELINE,
                None => {
                    return Err(format!(
                        "unknown optimisation `{n}`; known: all, lib, {}",
                        TABLE.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")
                    ))
                }
            };
            if x.starts_with('-') {
                self.on &= !m;
            } else {
                if m == PIPELINE {
                    // It tidies up behind the inliner, and has registers for larger bodies.
                    self.limit = self.limit.max(64);
                }
                self.on |= m;
            }
        }
        Ok(())
    }
}

/// `x / d` is `x * m >> n + s` for `x` of `n` bits, where `d` is no power of two; `m` may have one bit more than `n`
/// (Granlund and Montgomery 1994).
pub fn magic(d: u64, n: u32) -> Option<(u128, u32)> {
    let mut s = 64 - (d - 1).leading_zeros();
    if s == 64 {
        return None;
    }
    let (mut lo, mut hi) = ((1u128 << (n + s)) / d as u128, ((1u128 << (n + s)) + (1 << s)) / d as u128);
    while s > 0 && lo >> 1 < hi >> 1 {
        lo >>= 1;
        hi >>= 1;
        s -= 1;
    }
    Some((hi, s))
}
/// The same for signed `x` and the absolute value `d`: `(x * m >> n + s) + (x < 0)`, where `m` has at most `n` bits.
pub fn smagic(d: u64, n: u32) -> (u64, u32) {
    let l = 64 - (d - 1).leading_zeros();
    (((1u128 << (n + l - 1)) / d as u128 + 1) as u64, l - 1)
}

#[test]
fn magic_divides() {
    let ds: Vec<u64> = (3..300)
        .chain((4..64).flat_map(|i| [(1u64 << i) - 1, (1 << i) + 1, (1 << i) + (1 << (i / 2))]))
        .chain([10, 1000, 1_000_000_007, 641, 6_700_417, u64::MAX / 3, u64::MAX / 5 * 2])
        .filter(|d| !d.is_power_of_two())
        .collect();
    for n in [8, 16, 32, 64] {
        for &d in ds.iter().filter(|d| n == 64 || **d >> n == 0) {
            let max = u64::MAX >> (64 - n);
            let xs = [
                0,
                1,
                d - 1,
                d,
                d.wrapping_add(1),
                max,
                max - 1,
                max / d * d,
                (max / d * d).wrapping_sub(1),
                max / 2,
                max / 2 + 1,
                12345678912345 & max,
            ];
            if let Some((m, s)) = magic(d, n) {
                for x in xs {
                    let x = x & max;
                    let h = x as u128 * (m & max as u128) >> n;
                    let q = if m >> n != 0 { (h + x as u128) >> s } else { h >> s };
                    assert_eq!(q as u64, x / d, "{x} / {d}, {n} bits");
                }
            }
            if d > max / 2 {
                continue;
            }
            let (m, s) = smagic(d, n);
            for x in xs {
                let x = ((x << (64 - n)) as i64 >> (64 - n)) as i128;
                assert_eq!((x * m as i128 >> (n + s)) + (x < 0) as i128, x / d as i128, "{x} / {d}, {n} bits");
            }
        }
    }
}

#[test]
fn levels() {
    let on = |n: &str| Opt::level(Level::of(n).unwrap()).on;
    assert_eq!(on("0") & (INLINE | FLOATS), FLOATS);
    assert_eq!(on("quick"), on("2"));
    assert_eq!(on("max"), on("3"));
    assert_eq!(on("max") & on("quick"), on("quick"));
    assert!(Level::of("4").is_none());
}
