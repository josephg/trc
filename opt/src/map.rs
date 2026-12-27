//! Maps whose order is the same in each run, so the same body always becomes the same code. The library's begin with random numbers.
//!
//! No result may depend on that order all the same: [`other_order`] gives another one, for tests.
use std::{
    hash::{BuildHasher, Hasher},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

pub type HashMap<K, V> = std::collections::HashMap<K, V, Order>;
pub type HashSet<K> = std::collections::HashSet<K, Order>;

static START: AtomicU64 = AtomicU64::new(0);
/// Maps made from now on have the order of this number.
pub fn other_order(n: u64) {
    START.store(n, Relaxed);
}
#[derive(Clone, Copy)]
pub struct Order(u64);
impl Default for Order {
    fn default() -> Self {
        Order(START.load(Relaxed))
    }
}
impl BuildHasher for Order {
    type Hasher = Mix;
    fn build_hasher(&self) -> Mix {
        Mix(self.0)
    }
}
/// Good enough for small numbers, which is what all keys here are made of.
pub struct Mix(u64);
impl Mix {
    fn add(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}
impl Hasher for Mix {
    fn write(&mut self, l: &[u8]) {
        l.iter().for_each(|b| self.add(*b as u64));
    }
    fn write_u8(&mut self, n: u8) {
        self.add(n as u64);
    }
    fn write_u16(&mut self, n: u16) {
        self.add(n as u64);
    }
    fn write_u32(&mut self, n: u32) {
        self.add(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }
    fn write_i32(&mut self, n: i32) {
        self.add(n as u32 as u64);
    }
    fn write_i64(&mut self, n: i64) {
        self.add(n as u64);
    }
    fn write_isize(&mut self, n: isize) {
        self.add(n as u64);
    }
    fn finish(&self) -> u64 {
        // The table takes its place from the low bits, and those are the poorest after a multiplication.
        self.0 ^ self.0 >> 32
    }
}
