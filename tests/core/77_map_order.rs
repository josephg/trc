use std::collections::BTreeMap; struct T(u32); impl Drop for T { fn drop(&mut self) { print!("{} ", self.0); } }
fn mk() -> BTreeMap<u32, T> { (0..30).map(|i| (i, T(i))).collect() }
fn main() { drop(mk().into_iter()); println!(); let mut i = mk().into_iter(); i.next(); drop(i); println!(); let mut a = mk(); a.remove(&29); a.remove(&28); println!(); drop(a); println!(); let mut a = mk(); while let Some(e) = a.first_entry() { e.remove(); } println!(); let mut a = BTreeMap::new(); for i in 0..30 { a.insert(i, T(i)); } drop(a); println!(); }
