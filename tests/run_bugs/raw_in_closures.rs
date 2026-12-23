// What one body says of its raw pointers is not said of the references of another: a place behind a reference has no checks, wherever it is.
#[repr(align(16))] struct Al(i64);
fn show(n: i64) { println!("{n}"); }
fn main() {
    let c = 4i64; let mut q = 3i64; let pq = &mut q as *mut i64;
    let f = || unsafe { *pq }; let rr = &&c; let g = move || **rr;
    show(g() + f()); show(g());
    // The same with an alignment that references do not have on any target.
    let a = Al(5); let pa = &raw const a; let b = [1u8, 2, 3, 4]; let r = &b[1];
    let f = || unsafe { (*pa).0 }; let rb = &r; let g = move || **rb;
    show(g() as i64 + f()); show(g() as i64);
    let k: Vec<i64> = (0..3).map(|i| { let p = &b[i] as *const u8; let h = |x: &u8| *x as i64; (unsafe { *p }) as i64 + h(&b[i + 1]) }).collect(); println!("{k:?}");
    let mut t = [0u8; 3]; let pt = &raw mut t; let mut w = |i: usize, v: u8| unsafe { (*pt)[i] = v; };
    w(0, 7); w(2, 9); let s = &t; let l = move || s.iter().map(|x| *x as i64).sum::<i64>(); show(l());
}
