// The value tells what a pointer points to: `*p.cast() = 7u32`.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() {
    let mut x = [0u8; 4];
    let p = &mut x as *mut [u8; 4];
    unsafe { *p.cast() = 7u32; }
    println!("{:?}", x);
    unsafe { *p.cast() = [1u16, 2]; }
    println!("{:?}", x);
    let mut d = D(1);
    let q = &mut d as *mut D as *mut u8;
    unsafe { *q.cast() = D(2); }
    let mut t = (1u64, 2u64);
    let from = (5u64, 6u64);
    let r = &mut t as *mut (u64, u64) as *mut u8;
    unsafe { *r.cast() = from; }
    println!("{:?} {:?}", t, from);
}
