//! Errors, a fast hasher and the string interner.
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A compile error at a byte offset in the source.
#[derive(Debug)]
pub struct Error {
    pub pos: u32,
    pub msg: String,
}
pub type Res<T> = Result<T, Box<Error>>;

macro_rules! bail {
    ($pos:expr, $($arg:tt)*) => {
        return Err(Box::new($crate::util::Error { pos: $pos, msg: format!($($arg)*) }))
    };
}
pub(crate) use bail;

/// The multiply-rotate hash used by rustc ("FxHash").
#[derive(Default, Clone, Copy)]
pub struct FxHasher(u64);
impl FxHasher {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let mut tail = 0;
        for &b in chunks.remainder() {
            tail = tail << 8 | b as u64;
        }
        self.add(tail);
    }
    fn write_u8(&mut self, v: u8) {
        self.add(v as u64);
    }
    fn write_u32(&mut self, v: u32) {
        self.add(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.add(v);
    }
    fn write_usize(&mut self, v: usize) {
        self.add(v as u64);
    }
    fn finish(&self) -> u64 {
        // The table index comes from the low bits, which a multiply mixes worst.
        self.0.rotate_left(26)
    }
}
pub type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;
pub type FxSet<K> = HashSet<K, BuildHasherDefault<FxHasher>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Symbol(pub u32);

#[derive(Default)]
pub struct Interner<'a> {
    map: FxMap<&'a str, Symbol>,
    names: Vec<&'a str>,
}
impl<'a> Interner<'a> {
    pub fn intern(&mut self, s: &'a str) -> Symbol {
        let next = Symbol(self.names.len() as u32);
        let sym = *self.map.entry(s).or_insert(next);
        if sym == next {
            self.names.push(s);
        }
        sym
    }
    pub fn name(&self, s: Symbol) -> &'a str {
        self.names[s.0 as usize]
    }
}

pub fn align_up(x: u64, a: u64) -> u64 {
    (x + a - 1) & !(a - 1)
}
