use smallvec::SmallVec;
struct D(u32);
impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0) } }
fn main() {
    let mut v: SmallVec<[D; 4]> = SmallVec::new();
    for i in 0..9 { v.push(D(i)); if i % 4 == 3 { println!("{} {} {}", v.len(), v.capacity(), v.spilled()) } }
    drop(v.remove(3)); drop(v.swap_remove(0)); v.insert(2, D(77)); println!();
    for d in v.drain(1..4) { print!("<{}> ", d.0) } println!();
    v.truncate(3); println!(); v.retain(|d| d.0 != 77); println!("{:?}", v.iter().map(|d| d.0).collect::<Vec<_>>());
    let mut it = v.into_iter(); println!("{:?}", it.next().map(|d| d.0)); drop(it); println!();
    let mut s: SmallVec<[u8; 8]> = SmallVec::from_slice(b"hello"); s.extend_from_slice(b" world, longer"); s.insert_from_slice(5, b"!!"); println!("{:?} {}", std::str::from_utf8(&s), s.spilled());
    s.dedup(); s.shrink_to_fit(); s.resize(30, b'x'); println!("{:?} {:?}", s, s.clone().into_vec().len());
    let mut l: SmallVec<[String; 2]> = ["b", "a", "c"].iter().map(|s| s.to_string()).collect(); l.sort(); println!("{l:?} {} {:?}", l == l.clone(), l.cmp(&l.clone())); l.grow(20); println!("{:?}", l.pop());
    let r = std::panic::catch_unwind(|| { let mut v: SmallVec<[D; 2]> = SmallVec::new(); v.push(D(1)); v.push(D(2)); v.push(D(3)); v.remove(7) }); println!("{}", r.is_err());
}
