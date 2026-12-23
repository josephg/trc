// Closures in generic fns of the library, for arguments without a size: their body is one of the image.
use std::{borrow::Borrow, collections::{BTreeMap, HashMap, HashSet}, ffi::{OsStr, OsString}, path::{Path, PathBuf}, rc::Rc};
fn get<'a, K: Borrow<Q> + std::hash::Hash + Eq, Q: ?Sized + std::hash::Hash + Eq>(m: &'a HashMap<K, i32>, q: &Q) -> Option<&'a i32> { m.get(q) }
fn main() {
    let mut m: HashMap<&'static str, u32> = HashMap::new(); m.insert("a", 1); println!("{:?} {:?} {:?}", m.get("a"), m.get("b"), m.contains_key("a"));
    let mut m: HashMap<String, i32> = [("x", 1), ("y", 2)].map(|(a, b)| (a.to_string(), b)).into(); *m.get_mut("x").unwrap() += 5; println!("{:?} {:?}", get(&m, "x"), m.get(&"y".to_string()[..])); println!("{:?}", m.remove("y")); println!("{:?} {}", m.remove_entry("x"), m.len());
    let s: HashSet<Vec<u8>> = [vec![1, 2], vec![3]].into(); println!("{} {} {:?}", s.contains(&[1u8, 2][..]), s.contains(&[1u8][..]), s.get(&[3u8][..]));
    let b: BTreeMap<Rc<str>, u8> = [(Rc::from("k"), 1)].into(); println!("{:?} {:?} {}", b.get("k"), b.get("l"), b.contains_key("k"));
    let m: HashMap<PathBuf, u8> = [(PathBuf::from("/a"), 1)].into(); println!("{:?}", m.get(Path::new("/a")));
    let m: HashMap<OsString, u8> = [(OsString::from("o"), 1)].into(); println!("{:?}", m.get(OsStr::new("o")));
}
