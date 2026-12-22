// A program without a `Drop` of its own: moves are not tracked for the one of core, but `needs_drop` tells of it.
use std::array::IntoIter;
use std::mem::{needs_drop, ManuallyDrop};
struct P(u8);
struct Q { a: u8, i: IntoIter<P, 2> }
enum E { A(u8), B(IntoIter<u8, 2>) }
fn part(i: IntoIter<P, 3>) -> u8 { let mut i = i; let r = i.next().unwrap().0; let j = i; r + j.len() as u8 }
fn rest(q: Q) -> u8 { let i = q.i; let mut s = q.a; for p in i { s += p.0; } s }
fn main() {
    assert!(needs_drop::<IntoIter<i32, 3>>() && needs_drop::<(u8, [IntoIter<P, 2>; 2])>() && needs_drop::<Option<IntoIter<i32, 3>>>());
    assert!(needs_drop::<Q>() && needs_drop::<E>() && needs_drop::<[E; 1]>());
    assert!(!needs_drop::<[IntoIter<P, 2>; 0]>() && !needs_drop::<P>() && !needs_drop::<&IntoIter<P, 2>>() && !needs_drop::<ManuallyDrop<IntoIter<i32, 3>>>());
    assert!(part([P(5), P(6), P(7)].into_iter()) == 7);
    assert!(rest(Q { a: 1, i: [P(2), P(3)].into_iter() }) == 6);
    let e = [E::A(4), E::B([1, 2].into_iter())];
    let mut n = 0;
    for x in e { n += match x { E::A(a) => a as usize, E::B(i) => i.len() }; }
    assert!(n == 6);
}
