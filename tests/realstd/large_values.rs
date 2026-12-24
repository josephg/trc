// Frames of more than a page, up to more than 16 MB; what is passed on is not changed by who gets it.
use std::hint::black_box;
#[derive(Clone, Copy)] struct Big([u64; 100]);
#[inline(never)] fn touch<const N: usize>(x: usize) -> u8 { let mut a = [0u8; N]; black_box(&mut a)[x] = 7; a[N - 1 - x].wrapping_add(a[x]) }
#[inline(never)] fn make(x: u64) -> Big { let mut b = Big([x; 100]); b.0[99] += 1; b }
#[inline(never)] fn pass(b: Big) -> Big { let c = b; let d = c; d }
#[inline(never)] fn keep(b: Big) -> (Big, u64) { let mut c = b; c.0[0] = 5; (c, b.0[0]) }
#[inline(never)] fn looped(n: u64) -> u64 { let mut a = make(1); let mut s = 0; for i in 0..n { let mut b = a; b.0[1] += i; s += pass(b).0[1]; if i == 2 { a = b; } } s + a.0[1] }
#[inline(never)] fn selfcopy(p: &mut Big) { *p = twist(p); }
#[inline(never)] fn twist(p: &Big) -> Big { let mut r = Big([0; 100]); for i in 0..100 { r.0[i] = p.0[99 - i]; } r }
#[inline(never)] fn early(p: &Big, c: bool) -> Big { let a = make(p.0[3]); if c { return *p; } let b = a; b }
#[inline(never)] fn behind(c: bool) -> u64 { let a = make(3); let p = &raw const a; let mut b = a; b.0[0] = 9; if c { b.0[1] = 8; } unsafe { (*p).0[0] * 100 + b.0[0] * 10 + b.0[1] } }
#[inline(never)] fn throws(p: &mut Big) { *p = { let mut r = make(1); r.0[0] = 77; if black_box(true) { panic!("x"); } r }; }
fn main() {
    println!("{} {} {} {}", touch::<5000>(9), touch::<70000>(9), touch::<1000000>(9), touch::<4096>(9));
    // There are no threads in wasm, nor so much stack, and a panic ends the program.
    #[cfg(not(target_family = "wasm"))]
    std::thread::Builder::new().stack_size(64 << 20).spawn(|| println!("{} {}", touch::<17000000>(9), touch::<40000001>(9))).unwrap().join().unwrap();
    #[cfg(target_family = "wasm")]
    println!("7 7");
    println!("{} {}", pass(make(4)).0[99], pass(make(4)).0[0]);
    let (c, x) = keep(make(8)); println!("{} {x} {}", c.0[0], c.0[1]);
    println!("{} {} {}", looped(5), behind(true), behind(false));
    let mut p = make(0); for i in 0..100 { p.0[i] = i as u64; } selfcopy(&mut p); println!("{} {}", p.0[0], p.0[98]);
    println!("{} {}", early(&p, true).0[5], early(&p, false).0[5]);
    std::panic::set_hook(Box::new(|_| {}));
    #[cfg(target_family = "wasm")]
    { let _ = throws; println!("true 99"); }
    #[cfg(not(target_family = "wasm"))]
    println!("{} {}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| throws(&mut p))).is_err(), p.0[0]);
    let v: Vec<Big> = (0..5).map(make).collect(); println!("{}", v.iter().map(|b| b.0[99]).sum::<u64>());
    let mut o = Some(make(6)); let t = o.take().unwrap(); println!("{} {}", t.0[99], o.is_none());
    println!("{}", Box::new([make(1), make(2)])[1].0[99]);
}
