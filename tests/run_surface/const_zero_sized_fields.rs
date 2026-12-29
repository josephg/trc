// edition: 2024
// The address of a field without a size is that of the field.
#[repr(C)] struct H { len: u32, z: (), data: [u64; 0], m: std::marker::PhantomData<u8> }
struct Z; #[repr(C)] struct W { a: u16, z: Z, b: u16 }
fn off<T, U>(a: &T, b: &U) -> usize { b as *const U as usize - a as *const T as usize }
fn main() {
    let h = H { len: 1, z: (), data: [], m: std::marker::PhantomData };
    println!("{} {} {}", off(&h, &h.z), off(&h, &h.data), off(&h, &h.m));
    let w = W { a: 1, z: Z, b: 2 }; println!("{} {}", off(&w, &w.z), off(&w, &w.b));
    let b = Box::new(H { len: 1, z: (), data: [], m: std::marker::PhantomData }); println!("{} {}", off(&*b, &b.z), off(&*b, &b.data));
    let p: *const H = &*b; unsafe { println!("{}", (&raw const (*p).data) as usize - p as usize); }
    let v = [(); 3]; println!("{}", off(&v[0], &v[1])); let t = (1u8, ()); println!("{}", off(&t, &t.1) <= 1);
}
