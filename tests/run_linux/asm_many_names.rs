// One text with several names: they are places in the same code, which reads its own tables, and knows the others.
use std::arch::global_asm;

global_asm!(
    ".globl twice",
    ".globl thrice",
    ".globl table_at",
    ".p2align 4",
    "helper:",
    "add rax, rdi",
    "ret",
    "thrice:",
    "call twice",
    "jmp helper",
    ".p2align 5",
    "table:",
    ".octa 11, 12",
    "table_at:",
    "lea rax, [rip + table]",
    "ret",
    "twice:",
    "mov rax, rdi",
    "jmp helper",
);
extern "C" {
    fn twice(x: u64) -> u64;
    fn thrice(x: u64) -> u64;
    fn table_at() -> *const u128;
}

fn main() {
    unsafe {
        println!("{} {}", twice(7), thrice(7));
        println!("{} {} {}", *table_at(), *table_at().add(1), table_at() as usize % 32);
        let fns: [unsafe extern "C" fn(u64) -> u64; 2] = [twice, thrice];
        println!("{:?}", fns.map(|f| f(5)));
    }
}
