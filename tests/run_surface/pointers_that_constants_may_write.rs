// A constant may not write through what comes from a `&`; of that nothing else is changed: a borrowed value in a
// length, and pointers to variables that are computed, kept over calls and in loops, and read beside a `&`.
const fn thirteen(_: &()) -> usize { 13 }
const fn length(x: &[u8], y: &(u8, u16)) -> usize { x.len() + y.1 as usize }
const fn same<T: Copy>(x: T) -> T { x }
const fn put(p: *mut u8, v: u8) { unsafe { *p = v } }
const COMPUTED: [u8; 4] = {
    let mut a = [0u8; 4];
    let p = a.as_mut_ptr();
    unsafe {
        let q = p.add(1);
        let r = q.add(same(3) - 2);
        put(q, 7);
        let mut i = 0;
        while i < 2 {
            let s = r.add(i);
            put(s, same(3) + i as u8);
            *s += 1;
            i += 1;
        }
    }
    a
};
struct Pair { a: u8, b: u8 }
impl Pair {
    const fn a(&self) -> *const u8 { &self.a }
    const fn b(&mut self) -> *mut u8 { &raw mut self.b }
}
const BESIDE: Pair = {
    let mut s = Pair { a: 1, b: 2 };
    let r = &s;
    let n = same(r.b);
    let p = s.b();
    unsafe {
        let q = same(p);
        *q = n + 1;
        if *s.a() == 1 { *same(p) += 1 }
    }
    s
};
const PARTS: [u16; 3] = {
    let mut x = [0; 3];
    let i = same(2);
    x[i] = 3;
    let (h, t) = x.split_at_mut(1);
    h[0] = 1;
    t[0] = same(3);
    x
};
fn main() {
    let x: [u8; thirteen(&())] = [0; { let t = (); thirteen(&t) }];
    let y: [u8; length(&[1, 2], &(1, 3))] = [0; { let t = (0, 5); length(&[], &t) }];
    println!("{} {} {:?} {} {} {:?}", x.len(), y.len(), COMPUTED, BESIDE.a, BESIDE.b, PARTS);
}
