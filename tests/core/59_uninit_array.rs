// `[MaybeUninit::uninit(); N]` writes nothing, but what is only like it does.
use std::mem::MaybeUninit;
fn uninit() -> MaybeUninit<u8> { MaybeUninit::new(7) }
struct U; impl U { fn uninit() -> MaybeUninit<u32> { MaybeUninit::new(9) } }
fn count(n: &mut u32) -> MaybeUninit<u8> { *n += 1; MaybeUninit::uninit() }
fn all<T: Copy, const N: usize>(x: T) -> [T; N] { let mut a: [MaybeUninit<T>; N] = [MaybeUninit::uninit(); N]; for i in 0..N { a[i].write(x); } unsafe { (&raw const a).cast::<[T; N]>().read() } }
const C: [MaybeUninit<u8>; 3] = [MaybeUninit::uninit(); 3];
static mut S: [MaybeUninit<u16>; 4] = [const { MaybeUninit::uninit() }; 4];
fn main() {
    let a = [uninit(); 20]; let b = [U::uninit(); 5]; unsafe { println!("{} {}", a[19].assume_init(), b[4].assume_init()); }
    let mut n = 0; let c = [count(&mut n); 9]; println!("{n} {}", c.len());
    println!("{:?} {:?} {:?}", all::<u64, 5>(3), all::<&str, 3>("ab"), all::<(), 2>(()));
    let mut c = C; c[1].write(4); unsafe { println!("{}", c[1].assume_init()); S[2].write(6); println!("{}", S[2].assume_init()); }
    let mut z: [[MaybeUninit<u8>; 4]; 3] = [[MaybeUninit::uninit(); 4]; 3]; z[2][3].write(1); println!("{}", unsafe { z[2][3].assume_init() });
    let mut k = [const { MaybeUninit::<String2>::uninit() }; 6]; k[5].write(String2(8)); println!("{}", unsafe { k[5].assume_init_ref().0 });
    let v = [{ let x = MaybeUninit::<u8>::uninit(); x }; 7]; println!("{}", v.len()); let e: [MaybeUninit<u8>; 0] = [MaybeUninit::uninit(); 0]; println!("{}", e.len());
}
struct String2(i32); impl Drop for String2 { fn drop(&mut self) { println!("never"); } }
