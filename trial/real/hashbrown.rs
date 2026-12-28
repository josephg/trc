use hashbrown::{HashMap, HashSet, HashTable};
use std::hash::{BuildHasherDefault, Hasher};
#[derive(Default, Clone)] struct H(u64);
impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for b in b { self.0 = (self.0 ^ *b as u64).wrapping_mul(0x100000001b3).rotate_left(23) } } }
type B = BuildHasherDefault<H>;
struct D(u32, String);
impl Drop for D { fn drop(&mut self) { if self.0 % 50 == 0 { print!("d{} ", self.0) } } }
fn main() {
    let mut m: HashMap<String, D, B> = HashMap::default();
    for i in 0..1000u32 { m.insert(format!("k{}", i * 7 % 613), D(i, i.to_string())); }
    println!("\n{} {:?}", m.len(), m.get("k5").map(|d| (d.0, d.1.clone())));
    for i in 0..300 { m.remove(&format!("k{i}")); } println!("\n{}", m.len());
    m.retain(|_, d| d.0 % 3 != 0); println!("\n{}", m.len());
    *m.entry("new".into()).or_insert_with(|| D(1, "x".into())) = D(2, "y".into()); m.entry("new".into()).and_modify(|d| d.1.push('!')); println!("{}", m["new"].1);
    m.reserve(5000); m.shrink_to_fit(); let mut k: Vec<_> = m.iter().map(|(k, v)| (k.clone(), v.0)).collect(); k.sort(); println!("{:?}", &k[..9]);
    let c = m.drain().filter(|x| x.1.0 > 500).count(); println!("\n{c} {}", m.is_empty());
    let a: HashSet<u32, B> = (0..40).collect(); let b: HashSet<u32, B> = (30..60).map(|x| x * 2 / 2).collect();
    let mut l: Vec<_> = a.intersection(&b).copied().collect(); l.sort(); println!("{l:?} {} {}", a.union(&b).count(), a.difference(&b).count()); let mut l: Vec<_> = (&a ^ &b).into_iter().collect(); l.sort(); println!("{l:?} {}", a.is_subset(&b));
    let mut t: HashTable<(u64, &str)> = HashTable::new(); for (i, w) in ["a", "b", "c", "d"].iter().enumerate() { t.insert_unique(i as u64 * 99, (i as u64 * 99, *w), |x| x.0); }
    println!("{:?} {:?}", t.find(198, |x| x.0 == 198), t.find(7, |x| x.0 == 7)); println!("{:?}", t.find_entry(99, |x| x.0 == 99).map(|e| e.remove().0).ok()); println!("{} {:?}", t.len(), a == a.clone());
}
