// The calling convention of Windows on x86-64, seen from code in assembler on both sides.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::naked_asm;
    #[repr(C)] #[derive(Clone, Copy, PartialEq, Debug)] pub struct Big(u64, u64, u32);
    #[repr(C)] #[derive(Clone, Copy, PartialEq, Debug)] pub struct Small(u8, u8, u16);
    #[repr(C)] #[derive(Clone, Copy, PartialEq, Debug)] pub struct Odd(u8, u8, u8);

    /// Each argument has a place of its own: 1 is in rcx, 2.0 in xmm1, `Small` in r8, the address of `Odd` in r9, 5 at rsp + 40, the address of `Big` at rsp + 48.
    #[unsafe(naked)]
    unsafe extern "win64" fn places(a: u8, b: f64, c: Small, d: Odd, e: i64, f: Big) -> u64 {
        naked_asm!("movzx eax, cl", "cvttsd2si r10, xmm1", "lea rax, [rax + 8 * r10]", "shr r8, 16", "add rax, r8", "movzx r10, byte ptr [r9 + 2]", "add rax, r10",
            "add rax, [rsp + 40]", "mov r10, [rsp + 48]", "mov r10d, [r10 + 16]", "add rax, r10",
            // The room above the return address is that of the callee, and it may change the registers that hold arguments.
            "mov qword ptr [rsp + 8], -1", "mov qword ptr [rsp + 16], -1", "mov qword ptr [rsp + 24], -1", "mov qword ptr [rsp + 32], -1", "xor ecx, ecx", "xor edx, edx", "xorps xmm0, xmm0", "ret")
    }
    /// The address for the result comes first.
    #[unsafe(naked)]
    unsafe extern "win64" fn give(a: u64) -> Big { naked_asm!("mov [rcx], rdx", "mov qword ptr [rcx + 8], 8", "mov dword ptr [rcx + 16], 9", "mov rax, rcx", "ret") }
    #[unsafe(naked)]
    unsafe extern "win64" fn wide(a: u128) -> u128 { naked_asm!("movups xmm0, [rcx]", "ret") }
    /// Floats behind the parameters are in both registers.
    #[unsafe(naked)]
    unsafe extern "win64" fn rest(n: u32, _: ...) -> f64 { naked_asm!("movq xmm0, rdx", "addsd xmm0, xmm2", "movq xmm1, r9", "addsd xmm0, xmm1", "addsd xmm0, [rsp + 40]", "ret") }

    extern "win64" fn uses(a: f64, b: f64, c: Big, d: &str, e: i8) -> f64 {
        // Enough to need every register.
        let mut l = [a, b, c.0 as f64, c.2 as f64, d.len() as f64, e as f64, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0];
        for i in 0..12 { l[i] = std::hint::black_box(l[i]) * 2.0 + l[(i + 1) % 12]; }
        let s = format!("{d}{e}{a}");
        l.iter().sum::<f64>() + s.len() as f64
    }
    /// Puts something into the registers that a fn of this convention has to leave alone, calls `f` and says whether they still have it.
    #[unsafe(naked)]
    unsafe extern "sysv64" fn kept(f: extern "win64" fn(f64, f64, Big, &str, i8) -> f64, b: *const Big, s: *const &str, to: *mut f64) -> bool {
        naked_asm!("push rbx", "push rbp", "push r12", "sub rsp, 48", "mov rbx, rcx", "mov rax, rdi", "mov r8, rsi", "mov r9, rdx", "mov rdi, 11", "mov rsi, 12", "mov rbp, 13", "mov r12, 14",
            "movq xmm6, rdi", "movq xmm7, rsi", "movq xmm8, rbp", "movq xmm9, r12", "movq xmm10, rdi", "movq xmm11, rsi", "movq xmm12, rbp", "movq xmm13, r12", "movq xmm14, rdi", "movq xmm15, rsi",
            "punpcklqdq xmm6, xmm7", "punpcklqdq xmm15, xmm8",
            "mov rcx, 0x3ff8000000000000", "movq xmm0, rcx", "addsd xmm0, xmm0", "movq xmm1, rcx", "mov qword ptr [rsp + 32], -3",
            "call rax", "movsd [rbx], xmm0",
            "sub rdi, 11", "sub rsi, 12", "sub rbp, 13", "sub r12, 14", "or rdi, rsi", "or rdi, rbp", "or rdi, r12",
            "movq rax, xmm6", "xor rax, 11", "or rdi, rax", "psrldq xmm6, 8", "movq rax, xmm6", "xor rax, 12", "or rdi, rax", "movq rax, xmm7", "xor rax, 12", "or rdi, rax",
            "movq rax, xmm8", "xor rax, 13", "or rdi, rax", "movq rax, xmm9", "xor rax, 14", "or rdi, rax", "movq rax, xmm10", "xor rax, 11", "or rdi, rax", "movq rax, xmm11", "xor rax, 12", "or rdi, rax",
            "movq rax, xmm12", "xor rax, 13", "or rdi, rax", "movq rax, xmm13", "xor rax, 14", "or rdi, rax", "movq rax, xmm14", "xor rax, 11", "or rdi, rax",
            "psrldq xmm15, 8", "movq rax, xmm15", "xor rax, 13", "or rdi, rax", "test rdi, rdi", "sete al", "movzx eax, al", "add rsp, 48", "pop r12", "pop rbp", "pop rbx", "ret")
    }
    trait T { extern "win64" fn m(&self, a: f32, b: Odd) -> f32; }
    impl T for u8 { extern "win64" fn m(&self, a: f32, b: Odd) -> f32 { *self as f32 + a + b.1 as f32 } }
    extern "efiapi" fn sum<A: Into<i64> + Copy>(a: A, b: (), c: A) -> i64 { a.into() + c.into() }
    fn call<F: Fn(u8) -> R, R>(f: F) -> R { f(3) }
    #[repr(align(32))] #[derive(Clone, Copy)] pub struct Far(u8);
    extern "win64" fn far(a: Far, b: Far) -> (usize, u8) { (&raw const a as usize % 32 + &raw const b as usize % 32, a.0 + b.0) }

    pub fn show() {
        let big = Big(1, 2, 3000);
        unsafe {
            println!("{}", places(1, 2.0, Small(9, 9, 300), Odd(7, 7, 40), 50000, big));
            println!("{:?} {:x} {}", give(7), wide(0x0123456789abcdef_fedcba9876543210), rest(4, 1.5f64, 2.25f64, 3.0f64, 4.0f64));
            let p: unsafe extern "win64" fn(u32, ...) -> f64 = rest;
            println!("{}", std::hint::black_box(p)(4, 1.5f64, 2.0f64, 3.0f64, 4.0f64));
            let mut x = 0.0;
            println!("{} {x} {}", kept(uses, &big, &"abc", &mut x), uses(3.0, 1.5, big, "abc", -3));
        }
        let d: &dyn T = &5u8;
        println!("{} {}", d.m(1.5, Odd(1, 2, 3)), sum(3i32, (), -5));
        println!("{} {:?}", call(|x| sum::<u8>(x, (), x)), far(Far(3), Far(4)));
        let q: extern "efiapi" fn(i8, (), i8) -> i64 = sum;
        println!("{}", [(1, 2), (-3, 4)].iter().map(|x| q(x.0, (), x.1)).sum::<i64>());
    }
}
#[cfg(target_arch = "x86_64")]
fn main() { x::show(); }
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
