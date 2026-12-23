// Operands of `asm!` whose value is known only when the code is made: `sym`, and constants of generic fns.
use std::arch::asm;
#[inline(never)] extern "C" fn f1() -> i32 { 111 }
#[inline(never)] extern "C" fn twice<const N: i32>() -> i32 { N * 2 }
trait Tr { const K: u32; extern "C" fn it() -> i32; }
impl Tr for u8 { const K: u32 = 7; extern "C" fn it() -> i32 { 8 } }
impl Tr for u16 { const K: u32 = 300; extern "C" fn it() -> i32 { 16 } }
static S1: u32 = 12;
static mut S2: [u16; 3] = [4, 5, 6];

#[cfg(target_arch = "aarch64")]
macro_rules! call { ($f:path) => { unsafe { let r: i32; asm!("bl {}", sym $f, out("w0") r, clobber_abi("C")); r } } }
#[cfg(target_arch = "x86_64")]
macro_rules! call { ($f:path) => { unsafe { let r: i32; asm!("call {}", sym $f, out("eax") r, clobber_abi("C")); r } } }
#[cfg(target_arch = "wasm32")]
macro_rules! call { ($f:path) => { $f() } }

#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
macro_rules! addr { ($s:path) => { unsafe { let r: usize; asm!("adrp {r}, {s}@PAGE", "add {r}, {r}, {s}@PAGEOFF", r = out(reg) r, s = sym $s); r } } }
#[cfg(all(target_arch = "aarch64", not(target_vendor = "apple")))]
macro_rules! addr { ($s:path) => { unsafe { let r: usize; asm!("adrp {r}, {s}", "add {r}, {r}, :lo12:{s}", r = out(reg) r, s = sym $s); r } } }
#[cfg(target_arch = "x86_64")]
macro_rules! addr { ($s:path) => { unsafe { let r: usize; asm!("lea {}, [rip + {}]", out(reg) r, sym $s); r } } }
#[cfg(target_arch = "wasm32")]
macro_rules! addr { ($s:path) => { &raw const $s as usize } }

#[cfg(target_arch = "aarch64")]
macro_rules! imm { ($($c:tt)*) => { unsafe { let r: u64; asm!("mov {}, #{}", out(reg) r, const $($c)*); r } } }
#[cfg(target_arch = "x86_64")]
macro_rules! imm { ($($c:tt)*) => { unsafe { let r: u64; asm!("mov {}, {}", out(reg) r, const $($c)*); r } } }
#[cfg(target_arch = "wasm32")]
macro_rules! imm { ($($c:tt)*) => { ($($c)*) as u64 } }

fn of<T: Tr, const N: usize>() -> (i32, u64, u64, u64) { (call!(T::it), imm!(T::K), imm!(N + 1), imm!({ let a = [N; 2]; a[0] + a[1] })) }
struct W<const N: u8>;
impl<const N: u8> W<N> { const M: u8 = N ^ 1; fn get() -> u64 { imm!(Self::M) } }
#[inline(always)] fn small<const N: u16>() -> u64 { imm!(N) }

fn main() {
    println!("{} {} {}", call!(f1), call!(twice::<21>), call!(u8::it));
    println!("{:?} {:?}", of::<u8, 3>(), of::<u16, 40>());
    println!("{} {} {}", W::<5>::get(), small::<9>(), small::<65535>());
    let mut sum = 0; for _ in 0..3 { sum += call!(f1); } println!("{sum}");
    unsafe {
        println!("{} {}", addr!(S1) == &raw const S1 as usize, *(addr!(S1) as *const u32));
        *(addr!(S2) as *mut u16).add(1) += 10;
        println!("{} {:?}", addr!(S2) == &raw const S2 as usize, *&raw const S2);
        #[cfg(not(target_arch = "wasm32"))]
        println!("{}", std::mem::transmute::<usize, extern "C" fn() -> i32>(addr!(f1))());
        #[cfg(target_arch = "wasm32")]
        println!("111");
    }
}
