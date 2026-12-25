// Fns that are only the text of a `naked_asm!`.
#![cfg_attr(target_arch = "wasm32", allow(unused))]
use std::arch::naked_asm;
trait Tr { const K: u32; extern "C" fn it() -> u32; }
struct E<const C: u32>;
impl<const C: u32> Tr for E<C> { const K: u32 = C + 1; #[inline(never)] extern "C" fn it() -> u32 { C * 2 } }
static S: u32 = 77;

#[cfg(target_arch = "aarch64")]
mod f {
    use super::*;
    /// Adds.
    #[unsafe(naked)]
    #[cold]
    pub extern "C" fn add(_a: u64, _b: u64) -> u64 { naked_asm!("add x0, x0, x1", "ret") }
    #[unsafe(naked)] pub unsafe extern "C" fn jumps<T: Tr>() -> u32 { core::arch::naked_asm!("b {f}", f = sym T::it); }
    #[unsafe(naked)] pub extern "C" fn plus<T: Tr>(x: u32) -> u32 { unsafe { naked_asm!("add w0, w0, #{}", "ret", const T::K) } }
    #[unsafe(naked)] pub extern "C" fn sum(_n: u64) -> u64 { naked_asm!("mov x1, #0", "2:", "add x1, x1, x0", "subs x0, x0, #1", "b.ne 2b", "mov x0, x1", "ret") }
    #[cfg(target_vendor = "apple")]
    #[unsafe(naked)] pub extern "C" fn load() -> u32 { naked_asm!("adrp x0, {s}@PAGE", "add x0, x0, {s}@PAGEOFF", "ldr w0, [x0]", "ret", s = sym S) }
    #[cfg(not(target_vendor = "apple"))]
    #[unsafe(naked)] pub extern "C" fn load() -> u32 { naked_asm!("adrp x0, {s}", "add x0, x0, :lo12:{s}", "ldr w0, [x0]", "ret", s = sym S) }
}
#[cfg(target_arch = "x86_64")]
mod f {
    use super::*;
    /// Adds.
    #[unsafe(naked)]
    #[cold]
    pub extern "C" fn add(_a: u64, _b: u64) -> u64 { naked_asm!("lea rax, [rdi + rsi]", "ret") }
    #[unsafe(naked)] pub unsafe extern "C" fn jumps<T: Tr>() -> u32 { core::arch::naked_asm!("push rax", "call {f}", "pop rcx", "ret", f = sym T::it); }
    #[unsafe(naked)] pub extern "C" fn plus<T: Tr>(x: u32) -> u32 { unsafe { naked_asm!("lea eax, [rdi + {}]", "ret", const T::K) } }
    #[unsafe(naked)] pub extern "C" fn sum(_n: u64) -> u64 { naked_asm!("xor eax, eax", "2:", "add rax, rdi", "dec rdi", "jnz 2b", "ret") }
    #[unsafe(naked)] pub extern "C" fn load() -> u32 { naked_asm!("mov eax, [rip + {}]", "ret", sym S) }
}
#[cfg(target_arch = "wasm32")]
mod f {
    use super::*;
    pub extern "C" fn add(a: u64, b: u64) -> u64 { a + b }
    pub unsafe extern "C" fn jumps<T: Tr>() -> u32 { T::it() }
    pub extern "C" fn plus<T: Tr>(x: u32) -> u32 { x + T::K }
    pub extern "C" fn sum(n: u64) -> u64 { (1..=n).sum() }
    pub extern "C" fn load() -> u32 { S }
}

fn main() {
    println!("{} {} {}", f::add(40, 2), f::sum(100), f::load());
    unsafe { println!("{} {}", f::jumps::<E<21>>(), f::jumps::<E<4>>()); }
    println!("{} {}", f::plus::<E<8>>(1), f::plus::<E<99>>(1));
    let g: extern "C" fn(u64, u64) -> u64 = f::add;
    println!("{}", (0..5).map(|i| g(i, i)).sum::<u64>());
}
