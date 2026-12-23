// Maps, sets, queues, heaps and lists.
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque, btree_map::Entry}; use std::cmp::Reverse;
struct D(&'static str, i32); impl Drop for D { fn drop(&mut self) { println!("drop {}{}", self.0, self.1); } }
fn main() {
    let mut m = BTreeMap::new(); for i in 0..200u32 { m.insert(i * 37 % 211, i.to_string()); } println!("{} {:?} {:?}", m.len(), m.first_key_value(), m.last_key_value());
    for i in (0..200).step_by(3) { m.remove(&(i * 37 % 211)); } println!("{:?}", m.range(20..40).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>()); println!("{:?}", m.iter().rev().take(4).collect::<Vec<_>>());
    *m.entry(5).or_insert_with(|| "x".into()) += "!"; m.entry(5).and_modify(|s| s.push('?')); println!("{:?} {:?}", m.get(&5), m.contains_key(&6)); if let Entry::Occupied(e) = m.entry(5) { println!("{:?}", e.remove_entry()); }
    let t = m.split_off(&100); println!("{} {}", m.len(), t.len()); m.append(&mut t.clone()); println!("{} {}", m.len(), m == t); m.retain(|k, _| k % 10 == 0); println!("{m:?}"); let s: u32 = m.into_iter().map(|x| x.0).sum(); println!("{s}");
    let mut c: BTreeMap<String, Vec<usize>> = BTreeMap::new(); for (i, w) in "the cat and the dog and the bird".split(' ').enumerate() { c.entry(w.to_string()).or_default().push(i); } println!("{c:#?}"); println!("{:?} {}", c["the"], c.keys().cloned().collect::<Vec<_>>().join("/")); for v in c.values_mut() { v.clear(); } println!("{c:?}");
    let a: BTreeSet<i32> = [3, 1, 2, 9].into(); let b: BTreeSet<i32> = (2..5).collect(); println!("{:?} {:?} {:?} {:?} {:?}", a.union(&b).collect::<Vec<_>>(), a.intersection(&b).collect::<Vec<_>>(), &a - &b, a.symmetric_difference(&b).count(), a.is_subset(&b)); println!("{:?}", a.iter().next_back());
    { let mut d = BTreeMap::new(); for i in 0..20 { d.insert(i, D("m", i)); } d.remove(&3); let mut it = d.into_iter(); it.next(); it.next_back(); println!("rest"); }
    let mut q: VecDeque<i32> = (1..6).collect(); q.push_front(0); q.push_back(9); q.rotate_left(2); println!("{q:?} {:?} {:?} {}", q.pop_front(), q.pop_back(), q[1]); q.extend([7, 8]); q.make_contiguous().sort(); println!("{q:?} {:?}", q.iter().rev().max()); println!("{:?}", q.drain(1..3).collect::<Vec<_>>()); println!("{:?} {:?}", q, Vec::from(q.clone())); q.truncate(2); q.insert(1, 100); println!("{q:?} {:?}", q.contains(&100));
    { let mut q = VecDeque::new(); for i in 0..5 { q.push_back(D("q", i)); if i % 2 == 0 { q.push_front(D("f", i)); } } q.pop_front(); println!("q"); }
    let mut h: BinaryHeap<_> = vec![3, 1, 4, 1, 5, 9, 2, 6].into(); h.push(7); println!("{:?} {:?} {}", h.pop(), h.peek(), h.len()); println!("{:?}", h.into_sorted_vec()); let mut h = BinaryHeap::new(); for x in [5, 2, 8] { h.push(Reverse((x, "a"))); } while let Some(Reverse((x, _))) = h.pop() { print!("{x} "); } println!();
    let mut l: LinkedList<i32> = LinkedList::new(); l.push_back(2); l.push_front(1); l.push_back(3); println!("{l:?} {} {:?}", l.len(), l.iter().map(|x| x * 2).collect::<Vec<_>>()); let mut o = l.split_off(1); o.append(&mut l); println!("{o:?} {l:?}");
}
