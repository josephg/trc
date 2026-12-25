// What is changed by `DerefMut` or `IndexMut` is captured by `&mut`, so what the vector holds need not be `Sync`.
use std::cell::Cell;

struct Two { a: Vec<Cell<u8>>, b: Vec<u8> }
fn send<R, F: FnOnce() -> R + Send>(f: F) -> R { f() }
fn twice(mut f: impl FnMut()) { f(); f() }
fn sorted<T: Ord + Send>(mut v: Vec<T>) -> Vec<T> { send(|| v.sort()); v }

fn main() {
    let mut v = vec![Cell::new(1), Cell::new(2)];
    send(|| v.reverse());
    send(|| v[0] = Cell::new(4));
    println!("{v:?} {:?}", sorted(vec![3, 1, 2]));
    let mut t = Two { a: v, b: vec![7] };
    let b = &t.b;
    send(|| t.a[1] = Cell::new(9));
    println!("{b:?}");
    let r = &mut t;
    send(|| r.a.reverse());
    println!("{:?}", t.a);
    let mut n = vec![vec![1, 2], vec![3]];
    twice(|| { let mut c = || n[0][1] += 5; c() });
    println!("{n:?}");
}
