// `&raw const *p` is safe, whatever `p` is and with whatever parentheses; a field behind it is not.
use std::ptr::{addr_of, addr_of_mut};
struct S { a: u8, b: [u8; 3] }
static mut T: [u8; 2] = [1, 2];
fn main() {
    let k = 5u64; let mut s = S { a: 1, b: [2; 3] }; let m = &raw mut s; let p = &raw const s;
    let c = move || &raw const *(&raw const k as *const u128); println!("{}", c() as usize != 0);
    let l = [&raw const *p, &raw const (*p), &raw const ((*p)), addr_of!(*p), addr_of!((*p)), addr_of!(*addr_of!(s)), &raw const *&raw const *p, &raw const *{ let z = &raw const s; z }, &raw const *addr_of!(*m), &raw mut *(&raw mut *m), addr_of_mut!(*m)];
    println!("{}", l.iter().all(|q| *q == p));
    let q = &raw const *(&raw const *(p as *const u8)).cast::<u32>(); println!("{}", q as usize == p as usize);
    let t = &raw const (T); println!("{}", unsafe { (*t)[1] + (*addr_of!((*p).b))[0] });
}
