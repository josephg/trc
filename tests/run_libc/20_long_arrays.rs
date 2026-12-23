// Arrays whose length needs more than 31 bits; their elements take no memory, or only their size is asked for. Not on machines of 32 bits.
use std::mem::{size_of, size_of_val, align_of};
struct Z; #[derive(Clone, Copy, PartialEq, Debug)] struct U;
struct G<const N: usize>([U; N]);
trait L { const N: usize; } impl<T, const N: usize> L for [T; N] { const N: usize = N; }
fn n<T: L>(_: &T) -> usize { T::N }
static S: [U; 1 << 35] = [U; 1 << 35];
const K: [[u64; 0]; 1 << 33] = [[]; 1 << 33];
fn main() {
    let a = [U; 1 << 34]; let b = a; println!("{} {} {}", b.len(), size_of_val(&b), n(&b));
    println!("{} {}", S.len(), K.len()); let s: &[U] = &a; println!("{} {:?}", s.len(), s.get(1 << 33));
    println!("{}", b[(1 << 34) - 1] == U); let g = G([U; usize::MAX]); println!("{} {}", g.0.len(), size_of::<G<{ 1 << 40 }>>());
    println!("{} {}", size_of::<[u16; 1 << 33]>(), size_of::<[[u8; 1 << 20]; 1 << 20]>()); println!("{}", align_of::<[u32; 7]>());
    let v = std::hint::black_box(3usize); println!("{}", a[v..].len()); println!("{}", size_of::<Option<[Z; 1 << 32]>>());
    let p: *const [u8; 1 << 36] = std::ptr::null(); println!("{:?}", p); println!("{}", std::any::type_name::<[u8; 1 << 36]>());
    let r: Result<&[U; 1 << 32], _> = s[..1 << 32].try_into(); println!("{}", r.is_ok());
}
