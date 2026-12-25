// What became stable in the library with 1.101.
use std::{cell::Cell, collections::*, num::NonZero, sync::SyncView};
thread_local! { static NAME: Cell<&str> = Cell::new("a"); static PAIR: (&str, &[u8]) = const { ("b", &[1, 2]) }; }
const Q: &VecDeque<u8> = &VecDeque::new(); const M: &BTreeMap<u8, u8> = &BTreeMap::new(); const S: &BTreeSet<u8> = &BTreeSet::new();
const L: &LinkedList<u8> = &LinkedList::new(); const H: &BinaryHeap<u8> = &BinaryHeap::new();
const N: usize = Q.len() + M.len() + S.len() + L.len() + H.len() + Q.is_empty() as usize + H.is_empty() as usize;
struct D; impl std::fmt::Debug for D { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.debug_struct("D").field_with("x", |f| f.write_str("<x>")).finish() } }
fn main() {
    println!("{:?}", "aé z".to_string().into_chars().rev().collect::<String>());
    let mut v = vec![1, 2, 3];
    println!("{:?} {:?} {v:?}", v.try_remove(1), v.try_remove(7));
    println!("{:?} {:?}", [1, 0, 2, 0, 3].split_once(|x| *x == 0), [1, 0, 2, 0, 3].rsplit_once(|x| *x == 0));
    println!("{:x} {:x}", 0x12u8.funnel_shl(0x34, 4), 0x1234u16.funnel_shr(0x5678, 8));
    let p: *const u8 = [0u32; 2].as_ptr().cast();
    println!("{} {}", p.try_cast_aligned::<u32>().is_some(), p.wrapping_add(1).try_cast_aligned::<u32>().is_some());
    println!("{}", unsafe { (&*([1u8, 2, 3].as_ptr().cast_slice(2))).len() });
    let n = NonZero::new(5u8).unwrap(); let r: &u8 = (&n).into(); let a: [u8; 2] = [n, n].into();
    println!("{r} {a:?} {:?} {:?}", <&NonZero<u8>>::try_from(&0u8).is_err(), <&[NonZero<u8>]>::try_from(&[1u8, 2][..]));
    println!("{} {D:?} {}", c"hi".display(), SyncView::new(3).into_inner());
    NAME.with(|n| n.set("c")); println!("{} {:?} {N}", NAME.get(), PAIR.with(|p| *p));
}
