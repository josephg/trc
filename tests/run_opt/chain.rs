// Values in memory that go from local to local become one; what is looked at in between, or later, does not.
use std::hint::black_box;

type Big = [u64; 12];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pair { a: Big, n: u32 }

#[inline(always)]
fn same<T>(x: T) -> T { let y = x; let z = y; z }

#[inline(never)]
fn make(n: u64) -> Big { let mut b = [n; 12]; b[3] = n * 2; b }

#[inline(never)]
fn total(b: &Big) -> u64 { b.iter().sum() }

fn both_live(n: u64) -> (u64, u64) {
    let a = make(n);
    let mut b = a;
    b[0] = 100;
    (total(&a), total(&b))
}

fn old_value_seen(n: u64) -> u64 {
    let mut kept = make(n);
    let look = &raw mut kept;
    let mut sum = 0;
    for i in 0..4 {
        let next = make(n + i);
        // The old one, through its address, after the new one was made.
        sum = sum * 3 + unsafe { total(&*look) };
        kept = next;
    }
    sum + total(&kept)
}

fn to_itself(n: u64) -> u64 {
    let mut a = make(n);
    let p = black_box(&raw mut a);
    let copy = unsafe { *p };
    a = copy;
    a[1] += 1;
    total(&a) + unsafe { (*p)[1] }
}

fn swapped(n: u64) -> (u64, u64) {
    let (mut a, mut b) = (make(n), make(n + 1));
    for _ in 0..3 { let t = a; a = b; b = t; }
    (total(&a) * 10 + a[3], total(&b) * 10 + b[3])
}

fn fields(n: u64) -> Pair {
    let mut p = Pair { a: same(make(n)), n: 1 };
    let q = same(p);
    p.n = 7;
    let r = same(Pair { n: q.n + p.n, ..q });
    same(same(r))
}

struct Loud(Big);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0[3]); } }

fn dropped(n: u64) -> u64 {
    let mut x = Loud(make(n));
    for i in 1..3 { let y = same(Loud(make(n + i))); x = same(y); }
    total(&x.0)
}

fn mapped(n: u64) -> u64 {
    let a = make(n).map(|x| x * 3 + 1).map(|x| x ^ 5);
    let mut s = 0;
    for x in same(a) { s = s * 7 + x; }
    s
}

fn main() {
    let n = black_box(5);
    println!("{:?}", both_live(n));
    println!("{}", old_value_seen(n));
    println!("{}", to_itself(n));
    println!("{:?}", swapped(n));
    println!("{:?}", fields(n));
    println!("{}", dropped(n));
    println!("{}", mapped(n));
    // There a panic ends the program.
    if cfg!(target_family = "wasm") { return; }
    let caught = std::panic::catch_unwind(|| {
        let x = same(Loud(make(black_box(9))));
        let y = same(x);
        if black_box(true) { panic!("on the way {}", y.0[3]); }
        total(&y.0)
    });
    println!("{}", caught.is_err());
}
