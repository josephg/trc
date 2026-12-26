//! Where small loops lie relative to the lines of the cache, with the optimisation `place`.
//!  A CPU reads its code in lines of 64 bytes, about one per cycle: a loop of few bytes that lies across two of them
//! takes up to twice as long. The code of a fn says from which bytes of a line it may begin so that none of its small
//! innermost loops does (`Fit`), and the linker takes the next such byte. Only if there is none are there `nop`s in
//! front of a loop, and then the code of the fn is made again.
use crate::cg::Reloc;

pub const LINE: u32 = 64;
/// x86-64 reads half a line at a time of what is not in its cache of decoded instructions. There is nothing to gain by
/// it on arm64.
const HEAD: u32 = 32;
const LONG: u32 = 256;
/// Bit `n`: code may begin `n` bytes behind the start of a line. 0 is also: anywhere.
pub type Fit = u64;

/// A jump back: the label, where that is, and the end of the jump.
#[derive(Clone, Copy)]
pub struct Back {
    pub label: u32,
    pub top: u32,
    pub end: u32,
}

pub struct Nudge {
    pub on: bool,
    /// Where code of the machine may begin at all.
    all: Fit,
    /// The longest loop that is looked at.
    most: u32,
    pub backs: Vec<Back>,
    /// Bytes to put in front of a label, in the order of the code, and how many of them are done.
    pub pads: Vec<(u32, u32)>,
    pub done: usize,
    /// Where the batch begins, and what the fns in it need so far.
    start: u32,
    fit: Fit,
}
/// From where code may begin that has a loop of `n` bytes at `at`: a small one stays in its line, a longer one begins
/// at a multiple of `HEAD`.
fn fit_of(at: u32, n: u32) -> Fit {
    (if n > LINE { 1 | 1 << HEAD } else { u64::MAX >> (n - 1) }).rotate_right(at % LINE)
}

impl Nudge {
    /// `step`: 4 if all instructions have 4 bytes.
    pub fn new(step: u32) -> Self {
        let (all, most) = if step == 4 {
            (0x1111_1111_1111_1111, LINE)
        } else {
            (u64::MAX, LONG)
        };
        Nudge { on: false, all, most, backs: vec![], pads: vec![], done: 0, start: 0, fit: 0 }
    }
    pub fn begin(&mut self, at: u32) {
        (self.start, self.fit) = (at, 0);
    }
    /// What the batch needs, two halves.
    pub fn need(&self) -> [u32; 2] {
        [self.fit as u32, (self.fit >> 32) as u32]
    }
    /// The code at `at` has to be at a multiple of `align`. How many bytes have to be before it for that, if there is
    /// no place for the whole batch where that is so.
    pub fn align(&mut self, at: u32, align: u32) -> u32 {
        let every = |k: u32| {
            (0..LINE)
                .filter(|n| (n + at - self.start + k) % align == 0)
                .fold(0, |l, n| l | 1 << n)
        };
        let now = if self.fit == 0 { self.all } else { self.fit };
        let pad = (0..align).find(|k| now & every(*k) != 0).unwrap_or(0);
        self.fit = now & every(pad);
        pad
    }
    /// Leaves only the innermost loops that are not too long and call nothing, each once.
    fn innermost(&mut self, calls: &[Reloc]) {
        self.backs.sort_unstable_by_key(|b| (b.top, std::cmp::Reverse(b.end)));
        self.backs.dedup_by_key(|b| b.top);
        let mut n = 0;
        for i in 0..self.backs.len() {
            let b = self.backs[i];
            let inner = self.backs.get(i + 1).is_none_or(|x| x.top >= b.end);
            let called = || calls.get(calls.partition_point(|r| r.at < b.top)).is_some_and(|r| r.at < b.end);
            if inner && b.end - b.top <= self.most && !called() {
                self.backs[n] = b;
                n += 1;
            }
        }
        self.backs.truncate(n);
    }
    /// The code of a fn is there. Is it to be made again, with `pads`?
    pub fn again(&mut self, calls: &[Reloc]) -> bool {
        if self.backs.is_empty() {
            return false;
        }
        self.innermost(calls);
        let (mut fit, mut moved, last) = (if self.fit == 0 { self.all } else { self.fit }, 0, !self.pads.is_empty());
        for b in &self.backs {
            let want = fit_of(b.top - self.start + moved, b.end - b.top);
            if fit & want != 0 {
                fit &= want;
                continue;
            }
            if last {
                continue;
            }
            let k = (1..LINE).find(|k| fit & want.rotate_right(*k) != 0).unwrap_or(0);
            fit &= want.rotate_right(k);
            moved += k;
            self.pads.push((b.label, k));
        }
        if moved == 0 {
            self.fit = if fit == self.all { 0 } else { fit };
        }
        moved != 0
    }
}
/// The next place from `at` on that is good for code with `need`.
#[inline(always)]
pub fn next(at: usize, need: [u32; 2]) -> usize {
    let fit = need[0] as u64 | (need[1] as u64) << 32;
    if fit == 0 {
        return at;
    }
    at + fit.rotate_right(at as u32 % LINE).trailing_zeros() as usize
}

#[test]
fn loops_stay_in_a_line() {
    for n in 1..=LINE + 3 {
        for at in 0..200 {
            let f = fit_of(at, n);
            for from in 0..300 {
                let p = next(from, [f as u32, (f >> 32) as u32]);
                assert!(p >= from && p < from + 64);
                let top = p as u32 + at;
                assert!(
                    if n > LINE {
                        top % HEAD == 0
                    } else {
                        top / LINE == (top + n - 1) / LINE
                    },
                    "{n} bytes at {at}, from {from}"
                );
            }
        }
    }
}
