// What a closure captures where a reference to a place is made and read through later: that place. How large the closure is, whether it is `Sync`, what is dropped when.
#![allow(unused)]
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct P(*mut u8);
unsafe impl Sync for P {}
unsafe impl Send for P {}
impl P {
    fn g(&self) -> usize { 0 }
    fn m(&mut self) -> usize { 1 }
}
static B: u8 = 0;
fn new() -> P { P(&raw const B as *mut u8) }
macro_rules! show {
    ($n:expr, $c:expr) => {{
        let c = $c;
        print!("{}: {} {} ", $n, size_of_val(&c), (&ProbeOf(&c)).sync());
        drop(c);
        println!("| ");
    }};
}
struct ProbeOf<'a, T>(&'a T);
trait NoSync { fn sync(&self) -> bool { false } }
impl<T> NoSync for &ProbeOf<'_, T> {}
impl<T: Sync> ProbeOf<'_, T> { fn sync(&self) -> bool { true } }
// The source of derust has this.
fn each() {
    fn run(f: impl Fn(usize) + Sync) { f(0) }
    let mut v = [1u8, 2];
    let p = P(v.as_mut_ptr());
    let put = |i: usize| unsafe { *p.0.add(i) = 5 };
    put(1);
    run(|i| unsafe { *{ let r = &p; r.0 }.add(i) = 7 });
    println!("{v:?}");
}
fn p_0() { let mut x = new(); show!("p_0", || -> usize { { let r = &x; r.0 as usize & 0 } }); }
fn p_0m() { let mut x = new(); show!("p_0m", move || -> usize { { let r = &x; r.0 as usize & 0 } }); }
fn p_1() { let mut x = new(); show!("p_1", || -> usize { { let r = &mut x; r.0 as usize & 0 } }); }
fn p_1m() { let mut x = new(); show!("p_1m", move || -> usize { { let r = &mut x; r.0 as usize & 0 } }); }
fn p_2() { let mut x = new(); show!("p_2", || -> usize { { let ref r = x; r.0 as usize & 0 } }); }
fn p_2m() { let mut x = new(); show!("p_2m", move || -> usize { { let ref r = x; r.0 as usize & 0 } }); }
fn p_3() { let mut x = new(); show!("p_3", || -> usize { { let ref mut r = x; r.0 as usize & 0 } }); }
fn p_3m() { let mut x = new(); show!("p_3m", move || -> usize { { let ref mut r = x; r.0 as usize & 0 } }); }
fn p_5() { let mut x = new(); show!("p_5", || -> usize { x.g() }); }
fn p_5m() { let mut x = new(); show!("p_5m", move || -> usize { x.g() }); }
fn p_6() { let mut x = new(); show!("p_6", || -> usize { x.m() }); }
fn p_6m() { let mut x = new(); show!("p_6m", move || -> usize { x.m() }); }
fn p_7() { let mut x = new(); show!("p_7", || -> usize { { let r = &x; let s = &r.0; *s as usize & 0 } }); }
fn p_7m() { let mut x = new(); show!("p_7m", move || -> usize { { let r = &x; let s = &r.0; *s as usize & 0 } }); }
fn p_9() { let mut x = new(); show!("p_9", || -> usize { (&x).0 as usize & 0 }); }
fn p_9m() { let mut x = new(); show!("p_9m", move || -> usize { (&x).0 as usize & 0 }); }
fn p_10() { let mut x = new(); show!("p_10", || -> usize { (&mut x).0 as usize & 0 }); }
fn p_10m() { let mut x = new(); show!("p_10m", move || -> usize { (&mut x).0 as usize & 0 }); }
fn p_12() { let mut x = new(); show!("p_12", || -> usize { { let c = || { let r = &x; r.0 as usize & 0 }; c() } }); }
fn p_12m() { let mut x = new(); show!("p_12m", move || -> usize { { let c = || { let r = &x; r.0 as usize & 0 }; c() } }); }
fn p_13() { let mut x = new(); show!("p_13", || -> usize { { let c = || x.g(); c() } }); }
fn p_13m() { let mut x = new(); show!("p_13m", move || -> usize { { let c = || x.g(); c() } }); }
fn p_14() { let mut x = new(); show!("p_14", || -> usize { match &x { r => r.0 as usize & 0 } }); }
fn p_14m() { let mut x = new(); show!("p_14m", move || -> usize { match &x { r => r.0 as usize & 0 } }); }
fn p_15() { let mut x = new(); show!("p_15", || -> usize { match x { ref r => r.0 as usize & 0 } }); }
fn p_15m() { let mut x = new(); show!("p_15m", move || -> usize { match x { ref r => r.0 as usize & 0 } }); }
fn p_16() { let mut x = new(); show!("p_16", || -> usize { { let r = &x; let c = || r.0 as usize & 0; c() } }); }
fn p_16m() { let mut x = new(); show!("p_16m", move || -> usize { { let r = &x; let c = || r.0 as usize & 0; c() } }); }
fn p_17() { let mut x = new(); show!("p_17", || -> usize { { let _ = x; 1 } }); }
fn p_17m() { let mut x = new(); show!("p_17m", move || -> usize { { let _ = x; 1 } }); }
fn p_18() { let mut x = new(); show!("p_18", || -> usize { { let _ = &x; 1 } }); }
fn p_18m() { let mut x = new(); show!("p_18m", move || -> usize { { let _ = &x; 1 } }); }
fn p_19() { let mut x = new(); show!("p_19", || -> usize { { let r = &x; let _ = r.0; 1 } }); }
fn p_19m() { let mut x = new(); show!("p_19m", move || -> usize { { let r = &x; let _ = r.0; 1 } }); }
fn p_20() { let mut x = new(); show!("p_20", || -> usize { { let r = &raw const x; unsafe { (*r).0 as usize & 0 } } }); }
fn p_20m() { let mut x = new(); show!("p_20m", move || -> usize { { let r = &raw const x; unsafe { (*r).0 as usize & 0 } } }); }
fn p_22() { let mut x = new(); show!("p_22", || -> usize { { let r = &mut x; r.0 = &raw const B as *mut u8; 1 } }); }
fn p_22m() { let mut x = new(); show!("p_22m", move || -> usize { { let r = &mut x; r.0 = &raw const B as *mut u8; 1 } }); }
fn p_23() { let mut x = new(); show!("p_23", || -> usize { { let r = &x; x.0 as usize & 0 + r.g() } }); }
fn p_23m() { let mut x = new(); show!("p_23m", move || -> usize { { let r = &x; x.0 as usize & 0 + r.g() } }); }
fn p_24() { let mut x = new(); show!("p_24", || -> usize { if let r = &x { r.0 as usize & 0 } else { 0 } }); }
fn p_24m() { let mut x = new(); show!("p_24m", move || -> usize { if let r = &x { r.0 as usize & 0 } else { 0 } }); }
fn p_25() { let mut x = new(); show!("p_25", || -> usize { size_of_val(&x) }); }
fn p_25m() { let mut x = new(); show!("p_25m", move || -> usize { size_of_val(&x) }); }
fn tup_0() { let mut x = (new(), D("d")); show!("tup_0", || -> usize { { let r = &x.0; r.0 as usize & 0 } }); }
fn tup_0m() { let mut x = (new(), D("d")); show!("tup_0m", move || -> usize { { let r = &x.0; r.0 as usize & 0 } }); }
fn tup_1() { let mut x = (new(), D("d")); show!("tup_1", || -> usize { { let r = &mut x.0; r.0 as usize & 0 } }); }
fn tup_1m() { let mut x = (new(), D("d")); show!("tup_1m", move || -> usize { { let r = &mut x.0; r.0 as usize & 0 } }); }
fn tup_2() { let mut x = (new(), D("d")); show!("tup_2", || -> usize { { let ref r = x.0; r.0 as usize & 0 } }); }
fn tup_2m() { let mut x = (new(), D("d")); show!("tup_2m", move || -> usize { { let ref r = x.0; r.0 as usize & 0 } }); }
fn tup_3() { let mut x = (new(), D("d")); show!("tup_3", || -> usize { { let ref mut r = x.0; r.0 as usize & 0 } }); }
fn tup_3m() { let mut x = (new(), D("d")); show!("tup_3m", move || -> usize { { let ref mut r = x.0; r.0 as usize & 0 } }); }
fn tup_5() { let mut x = (new(), D("d")); show!("tup_5", || -> usize { x.0.g() }); }
fn tup_5m() { let mut x = (new(), D("d")); show!("tup_5m", move || -> usize { x.0.g() }); }
fn tup_6() { let mut x = (new(), D("d")); show!("tup_6", || -> usize { x.0.m() }); }
fn tup_6m() { let mut x = (new(), D("d")); show!("tup_6m", move || -> usize { x.0.m() }); }
fn tup_7() { let mut x = (new(), D("d")); show!("tup_7", || -> usize { { let r = &x.0; let s = &r.0; *s as usize & 0 } }); }
fn tup_7m() { let mut x = (new(), D("d")); show!("tup_7m", move || -> usize { { let r = &x.0; let s = &r.0; *s as usize & 0 } }); }
fn tup_9() { let mut x = (new(), D("d")); show!("tup_9", || -> usize { (&x.0).0 as usize & 0 }); }
fn tup_9m() { let mut x = (new(), D("d")); show!("tup_9m", move || -> usize { (&x.0).0 as usize & 0 }); }
fn tup_10() { let mut x = (new(), D("d")); show!("tup_10", || -> usize { (&mut x.0).0 as usize & 0 }); }
fn tup_10m() { let mut x = (new(), D("d")); show!("tup_10m", move || -> usize { (&mut x.0).0 as usize & 0 }); }
fn tup_12() { let mut x = (new(), D("d")); show!("tup_12", || -> usize { { let c = || { let r = &x.0; r.0 as usize & 0 }; c() } }); }
fn tup_12m() { let mut x = (new(), D("d")); show!("tup_12m", move || -> usize { { let c = || { let r = &x.0; r.0 as usize & 0 }; c() } }); }
fn tup_13() { let mut x = (new(), D("d")); show!("tup_13", || -> usize { { let c = || x.0.g(); c() } }); }
fn tup_13m() { let mut x = (new(), D("d")); show!("tup_13m", move || -> usize { { let c = || x.0.g(); c() } }); }
fn tup_14() { let mut x = (new(), D("d")); show!("tup_14", || -> usize { match &x.0 { r => r.0 as usize & 0 } }); }
fn tup_14m() { let mut x = (new(), D("d")); show!("tup_14m", move || -> usize { match &x.0 { r => r.0 as usize & 0 } }); }
fn tup_15() { let mut x = (new(), D("d")); show!("tup_15", || -> usize { match x.0 { ref r => r.0 as usize & 0 } }); }
fn tup_15m() { let mut x = (new(), D("d")); show!("tup_15m", move || -> usize { match x.0 { ref r => r.0 as usize & 0 } }); }
fn tup_16() { let mut x = (new(), D("d")); show!("tup_16", || -> usize { { let r = &x.0; let c = || r.0 as usize & 0; c() } }); }
fn tup_16m() { let mut x = (new(), D("d")); show!("tup_16m", move || -> usize { { let r = &x.0; let c = || r.0 as usize & 0; c() } }); }
fn tup_17() { let mut x = (new(), D("d")); show!("tup_17", || -> usize { { let _ = x.0; 1 } }); }
fn tup_17m() { let mut x = (new(), D("d")); show!("tup_17m", move || -> usize { { let _ = x.0; 1 } }); }
fn tup_18() { let mut x = (new(), D("d")); show!("tup_18", || -> usize { { let _ = &x.0; 1 } }); }
fn tup_18m() { let mut x = (new(), D("d")); show!("tup_18m", move || -> usize { { let _ = &x.0; 1 } }); }
fn tup_19() { let mut x = (new(), D("d")); show!("tup_19", || -> usize { { let r = &x.0; let _ = r.0; 1 } }); }
fn tup_19m() { let mut x = (new(), D("d")); show!("tup_19m", move || -> usize { { let r = &x.0; let _ = r.0; 1 } }); }
fn tup_20() { let mut x = (new(), D("d")); show!("tup_20", || -> usize { { let r = &raw const x.0; unsafe { (*r).0 as usize & 0 } } }); }
fn tup_20m() { let mut x = (new(), D("d")); show!("tup_20m", move || -> usize { { let r = &raw const x.0; unsafe { (*r).0 as usize & 0 } } }); }
fn tup_22() { let mut x = (new(), D("d")); show!("tup_22", || -> usize { { let r = &mut x.0; r.0 = &raw const B as *mut u8; 1 } }); }
fn tup_22m() { let mut x = (new(), D("d")); show!("tup_22m", move || -> usize { { let r = &mut x.0; r.0 = &raw const B as *mut u8; 1 } }); }
fn tup_23() { let mut x = (new(), D("d")); show!("tup_23", || -> usize { { let r = &x.0; x.0.0 as usize & 0 + r.g() } }); }
fn tup_23m() { let mut x = (new(), D("d")); show!("tup_23m", move || -> usize { { let r = &x.0; x.0.0 as usize & 0 + r.g() } }); }
fn tup_24() { let mut x = (new(), D("d")); show!("tup_24", || -> usize { if let r = &x.0 { r.0 as usize & 0 } else { 0 } }); }
fn tup_24m() { let mut x = (new(), D("d")); show!("tup_24m", move || -> usize { if let r = &x.0 { r.0 as usize & 0 } else { 0 } }); }
fn tup_25() { let mut x = (new(), D("d")); show!("tup_25", || -> usize { size_of_val(&x.0) }); }
fn tup_25m() { let mut x = (new(), D("d")); show!("tup_25m", move || -> usize { size_of_val(&x.0) }); }
fn main() {
    each();
    p_0(); p_0m(); p_1(); p_1m(); p_2(); p_2m(); p_3(); p_3m(); p_5(); p_5m();
    p_6(); p_6m(); p_7(); p_7m(); p_9(); p_9m(); p_10(); p_10m(); p_12(); p_12m();
    p_13(); p_13m(); p_14(); p_14m(); p_15(); p_15m(); p_16(); p_16m(); p_17(); p_17m();
    p_18(); p_18m(); p_19(); p_19m(); p_20(); p_20m(); p_22(); p_22m(); p_23(); p_23m();
    p_24(); p_24m(); p_25(); p_25m(); tup_0(); tup_0m(); tup_1(); tup_1m(); tup_2(); tup_2m();
    tup_3(); tup_3m(); tup_5(); tup_5m(); tup_6(); tup_6m(); tup_7(); tup_7m(); tup_9(); tup_9m();
    tup_10(); tup_10m(); tup_12(); tup_12m(); tup_13(); tup_13m(); tup_14(); tup_14m(); tup_15(); tup_15m();
    tup_16(); tup_16m(); tup_17(); tup_17m(); tup_18(); tup_18m(); tup_19(); tup_19m(); tup_20(); tup_20m();
    tup_22(); tup_22m(); tup_23(); tup_23m(); tup_24(); tup_24m(); tup_25(); tup_25m();
}
