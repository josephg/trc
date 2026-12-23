// The address of a part of a constant: aligned as in the whole.
#[repr(C)] #[derive(Clone, Copy)] struct A { a: [u64; 0], t: [u8; 8], n: [[u8; 3]; 2] }
#[repr(align(64))] struct B([u8; 4]);
const X: A = A { a: [], t: [1; 8], n: [[1, 2, 3], [4, 5, 6]] };
const Y: B = B([9, 8, 7, 6]);
const fn e() -> &'static [u8; 8] { &X.t }
fn main() {
    println!("{} {}", e().as_ptr() as usize % 8, (&X.t[1] as *const u8 as usize) % 8);
    let y: &'static [u8; 4] = &Y.0; println!("{} {:?}", y.as_ptr() as usize % 64, y);
    let z: &'static u8 = &Y.0[2]; println!("{} {}", z as *const u8 as usize % 64, z);
    let w: &'static [u8; 3] = &X.n[1]; println!("{w:?}");
    let v: &'static [u8] = &X.n[1]; println!("{v:?}"); let _ = &mut { X }.t[0];
}
