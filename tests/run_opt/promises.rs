// What `&` and `&mut` promise is used, and nothing beyond it: cells change behind `&`, raw pointers made of a `&mut` lead to the same place, a
// callee writes through what it is given, and whoever catches a panic sees what was written before it.
use std::{cell::Cell, hint::black_box, marker::PhantomPinned, panic, ptr::addr_of_mut};
struct Two { a: u64, c: Cell<u64>, l: [u64; 4] }
#[inline(never)] fn set(c: &Cell<u64>, n: u64) { c.set(n) }
#[inline(never)] fn cell(t: &Two) -> (u64, u64, u64) { let x = t.c.get(); set(&t.c, x + 1); let y = t.c.get(); set(&t.c, y * 2); (x, y, t.c.get() + t.a) }
#[inline(never)] fn plain(p: *mut u64, n: u64) { unsafe { *p += n } }
#[inline(never)] fn through(x: &mut u64) -> u64 { let a = *x; plain(x, 5); let b = *x; let p = x as *mut u64; plain(p, 7); unsafe { a * 10000 + b * 100 + *p } }
#[inline(never)] fn nothing(n: u64) -> u64 { black_box(n) + 1 }
#[inline(never)] fn count(l: &[u64], out: &mut [u64; 3]) { for x in l { out[0] += *x; out[1] = out[0] ^ nothing(*x); out[2] += l.len() as u64; } }
#[inline(never)] fn stop(x: &mut u64, n: u64) { *x = 1; nothing(1); *x = 2; if n == nothing(1) { panic!("two") } *x = 3; nothing(3); *x = 4; }
struct List { n: u64, next: Option<Box<List>> }
#[inline(never)] fn walk(l: &mut List, sum: &mut u64) { *sum += l.n; l.n = *sum; if let Some(x) = &mut l.next { walk(x, sum) } }
struct Pinned { n: u64, me: *mut u64, _p: PhantomPinned }
#[inline(never)] fn pinned(p: &mut Pinned, me: *mut u64) -> u64 { p.n = 1; unsafe { *me = 9 }; p.n }
#[inline(never)] fn swap(a: &mut [u64], b: &mut [u64]) { for (x, y) in a.iter_mut().zip(b) { std::mem::swap(x, y) } }
#[derive(Clone, Copy, Debug, PartialEq)] struct Big { l: [u64; 9] }
#[inline(never)] fn turn(b: &Big) -> Big { let mut r = Big { l: [0; 9] }; for i in 0..9 { r.l[i] = b.l[8 - i] + b.l[0] } r }
#[inline(never)] fn by_value(mut b: Big, c: &Big) -> u64 { b.l[0] = 100; nothing(1); b.l[0] + c.l[0] }
#[inline(never)] fn refs<'a>(a: &mut &'a u64, b: &'a u64) -> u64 { let x = **a; *a = b; nothing(0); x * 10 + **a }
#[inline(never)] fn frees(b: &mut Vec<u64>) -> usize { let n = b.len(); b.clear(); b.shrink_to_fit(); b.push(3); n + b.len() + b[0] as usize }
fn main() {
    let t = Two { a: 3, c: Cell::new(4), l: [1; 4] };
    println!("{:?} {}", cell(&t), t.l[3]);
    let mut x = 1; println!("{} {x}", through(&mut x));
    let mut out = [0; 3]; count(&[1, 2, 3], &mut out); println!("{out:?}");
    panic::set_hook(Box::new(|_| {}));
    for n in [1, 2] { let mut x = 0; let r = panic::catch_unwind(panic::AssertUnwindSafe(|| stop(&mut x, n))); println!("{} {x}", r.is_err()); }
    let mut l = List { n: 1, next: Some(Box::new(List { n: 2, next: Some(Box::new(List { n: 3, next: None })) })) };
    let mut sum = 0; walk(&mut l, &mut sum); println!("{sum} {} {}", l.n, l.next.as_ref().unwrap().n);
    let mut p = Pinned { n: 0, me: std::ptr::null_mut(), _p: PhantomPinned }; let me = addr_of_mut!(p.n); p.me = me; println!("{}", pinned(&mut p, me));
    let (mut a, mut b) = ([1, 2, 3, 4, 5], [6, 7, 8, 9, 10]); swap(&mut a, &mut b); println!("{a:?} {b:?}");
    let mut b = Big { l: [1, 2, 3, 4, 5, 6, 7, 8, 9] }; b = turn(&b); b = turn(&b); println!("{b:?} {}", by_value(b, &b));
    let (x, y) = (3, 4); let mut r = &x; println!("{} {r}", refs(&mut r, &y));
    println!("{}", frees(&mut vec![1, 2, 3]));
}
