//! A hash map by hand with `Vec<Vec<(K, V)>>` for its buckets, keys of owned bytes; grows, counts words, removes.
static mut SIZE: usize = 600000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// A small random generator (xorshift).
struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s } }

trait Hash { fn hash(&self) -> u64; }
impl Hash for [u8] { fn hash(&self) -> u64 { self.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)) } }

struct Map<V> { buckets: Vec<Vec<(Vec<u8>, V)>>, len: usize }
impl<V> Map<V> {
    fn new() -> Self { Map { buckets: (0..8).map(|_| Vec::new()).collect(), len: 0 } }
    fn at(&self, key: &[u8]) -> usize { let h = key.hash(); (h ^ h >> 32) as usize & (self.buckets.len() - 1) }
    fn grow(&mut self) {
        let n = self.buckets.len() * 2;
        let old = std::mem::replace(&mut self.buckets, (0..n).map(|_| Vec::new()).collect());
        for b in old { for (k, v) in b { let i = self.at(&k); self.buckets[i].push((k, v)); } }
    }
    fn entry(&mut self, key: &[u8], new: impl FnOnce() -> V) -> &mut V {
        if self.len >= self.buckets.len() { self.grow(); }
        let i = self.at(key);
        let j = match self.buckets[i].iter().position(|x| x.0 == key) {
            Some(j) => j,
            None => { self.len += 1; self.buckets[i].push((key.to_vec(), new())); self.buckets[i].len() - 1 }
        };
        &mut self.buckets[i][j].1
    }
    fn get(&self, key: &[u8]) -> Option<&V> { self.buckets[self.at(key)].iter().find(|x| x.0 == key).map(|x| &x.1) }
    fn remove(&mut self, key: &[u8]) -> Option<V> {
        let i = self.at(key);
        let j = self.buckets[i].iter().position(|x| x.0 == key)?;
        self.len -= 1;
        Some(self.buckets[i].swap_remove(j).1)
    }
}
fn word(r: &mut Rng, out: &mut Vec<u8>) {
    out.clear();
    let mut k = r.next() % 40000;
    loop { out.push(b'a' + (k % 26) as u8); k /= 26; if k == 0 { break; } }
}
fn main() {
    let n = size();
    let mut r = Rng { s: 4711 };
    let mut m: Map<u32> = Map::new();
    let mut places: Map<Vec<u32>> = Map::new();
    let mut w = Vec::new();
    for i in 0..n { word(&mut r, &mut w); *m.entry(&w, || 0) += 1; if i % 4 == 0 { places.entry(&w, Vec::new).push(i as u32); } }
    let (mut found, mut gone) = (0u64, 0u64);
    for _ in 0..n { word(&mut r, &mut w); if let Some(x) = m.get(&w) { found += *x as u64; } }
    for _ in 0..n / 20 { word(&mut r, &mut w); if let Some(x) = m.remove(&w) { gone += x as u64; } }
    let far = places.buckets.iter().flat_map(|b| b.iter()).map(|x| x.1.last().copied().unwrap_or(0) as u64).sum::<u64>();
    println!("{found} {gone} {} {} {far}", m.len, places.len);
}
