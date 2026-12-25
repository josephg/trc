// `extern "custom"`: only assembly calls these fns. `global_asm!` with symbols, `.globl {0}` too.
#[cfg(target_arch = "x86_64")]
mod x {
    use std::arch::{asm, global_asm, naked_asm};
    #[unsafe(naked)]
    unsafe extern "custom" fn double() { naked_asm!("add rax, rax", "ret") }
    global_asm!(".globl {0}", "{0}:", "add rax, 1", "ret", sym increment);
    unsafe extern "custom" { fn increment(); }
    struct S;
    impl S { #[unsafe(naked)] unsafe extern "custom" fn negate() -> () { naked_asm!("neg rax", "ret") } }
    fn call(f: unsafe extern "custom" fn(), mut x: u64) -> u64 { unsafe { asm!("call {}", in(reg) f, inout("rax") x) }; x }
    // Three symbols of one text, with data between them; none is at its start.
    global_asm!("nop", ".balign 8", "99: .quad 40", ".globl one, two; .type one, @function", "one: mov eax, 1", "ret", ".global three", "three: call two", "inc eax", "ret", "two:", "mov rax, [rip + 99b]", "sub eax, 38", "ret");
    unsafe extern "C" { fn one() -> i32; fn two() -> i32; safe fn three() -> i32; }
    mod m { std::arch::global_asm!(".globl own_name", "own_name:", "lea eax, [rdi + {}]", "ret", const 7 * 6); }
    unsafe extern "sysv64" { #[link_name = "own_name"] fn plus(x: i32) -> i32; }
    pub fn main() {
        let mut x = 21u64;
        unsafe { asm!("call {}", sym double, inout("rax") x) };
        println!("{x}");
        unsafe { asm!("call {}", sym increment, inout("rax") x) };
        println!("{x} {} {}", call(double, 4), call(S::negate, 5) as i64);
        println!("{}", type_name_of(&(double as unsafe extern "custom" fn())));
        unsafe { println!("{} {} {} {}", one(), two(), three(), plus(8)) }
    }
    fn type_name_of<T>(_: &T) -> &'static str { std::any::type_name::<T>() }
    // expect: 42
    // expect: 43 8 -5
    // expect: unsafe extern "custom" fn()
    // expect: 1 2 3 50
}
#[cfg(target_arch = "x86_64")]
use x::main;
#[cfg(not(target_arch = "x86_64"))]
fn main() {}
