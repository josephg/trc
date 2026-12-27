//! The random bodies again, as machine code: it has to do what the interpreter says. Only where the code can run.
#![cfg(all(target_arch = "x86_64", target_os = "linux"))]
use derust_opt::{
    allocate::allocate,
    allocated::check as check_allocation,
    entity::Key,
    func::*,
    interp::{run, Outcome, World, MEMORY},
    optimise,
    place::place,
    x64::{compile, encode::Goes, select::select},
};
use std::{arch::global_asm, cell::RefCell, ffi::c_void};

mod common;
use common::{body, Random};

// `run_code(code, registers, stack, words, results)` calls `code` with values in all registers that it must keep, and gives 0 if they
// are still there, 1000 if not, and 1 more than its number if a trap was called.
global_asm!(
    ".globl run_code",
    "run_code:",
    "push rbx; push rbp; push r12; push r13; push r14; push r15; push r8; sub rsp, 16",
    "mov [rip + saved_sp], rsp",
    "mov r11, rdi",
    "mov r10, rsi",
    "lea rax, [rcx * 8 + 15]; and rax, -16; sub rsp, rax",
    "2: test rcx, rcx; jz 3f; mov rax, [rdx + rcx * 8 - 8]; mov [rsp + rcx * 8 - 8], rax; dec rcx; jmp 2b",
    "3:",
    "mov rdi, [r10]; mov rsi, [r10 + 8]; mov rdx, [r10 + 16]; mov rcx, [r10 + 24]; mov r8, [r10 + 32]; mov r9, [r10 + 40]",
    "mov ebx, 1001; mov ebp, 1002; mov r12d, 1003; mov r13d, 1004; mov r14d, 1005; mov r15d, 1006",
    "call r11",
    "mov rcx, [rip + saved_sp]; mov r8, [rcx + 16]; mov [r8], rax; mov [r8 + 8], rdx",
    "xor eax, eax; mov edx, 1000",
    "cmp rbx, 1001; cmovne eax, edx; cmp rbp, 1002; cmovne eax, edx; cmp r12, 1003; cmovne eax, edx",
    "cmp r13, 1004; cmovne eax, edx; cmp r14, 1005; cmovne eax, edx; cmp r15, 1006; cmovne eax, edx",
    "4: mov rsp, [rip + saved_sp]",
    "add rsp, 16; pop r8; pop r15; pop r14; pop r13; pop r12; pop rbp; pop rbx",
    "ret",
    "trap_0: mov eax, 1; jmp 4b",
    "trap_1: mov eax, 2; jmp 4b",
    "trap_2: mov eax, 3; jmp 4b",
    "trap_3: mov eax, 4; jmp 4b",
    "trap_4: mov eax, 5; jmp 4b",
    // Calls leave nothing where they need not.
    ".macro callee n",
    "callee_\\n: test rsp, 8; jz 5f; mov edx, \\n; sub rsp, 8; call {called}; add rsp, 8",
    "jmp 6f",
    "5: ud2",
    ".endm",
    "callee 0", "callee 1", "callee 2",
    "callee_3: push [rsp + 24]; push [rsp + 24]; push [rsp + 24]; call {called_with_nine}; add rsp, 24",
    "6: mov ecx, 0x7eadbeef; mov edx, ecx; mov esi, ecx; mov edi, ecx; mov r8, rcx; mov r9, rcx; mov r10, rcx; mov r11, rcx",
    "vmovq xmm0, rcx; vmovq xmm1, rcx; vmovq xmm2, rcx; vmovq xmm3, rcx; vmovq xmm7, rcx; vmovq xmm15, rcx",
    "ret",

    ".bss", ".balign 8", "saved_sp: .quad 0", ".text",
    called = sym called,
    called_with_nine = sym called_with_nine,
);
extern "C" {
    fn run_code(code: *const c_void, registers: *const u64, stack: *const u64, words: usize, results: *mut u64) -> u64;
    fn trap_0();
    fn trap_1();
    fn trap_2();
    fn trap_3();
    fn trap_4();
    fn callee_0();
    fn callee_1();
    fn callee_2();
    fn callee_3();
    fn mmap(at: *mut c_void, n: usize, protect: i32, flags: i32, file: i32, offset: i64) -> *mut c_void;
}
thread_local!(static CALLS: RefCell<Vec<(Callee, Vec<u64>)>> = const { RefCell::new(vec![]) });
/// As `interp` has it.
fn call(n: usize, l: Vec<u64>) -> u64 {
    CALLS.with_borrow_mut(|calls| {
        let start = calls.len() as u64 + 1;
        let mix = l
            .iter()
            .fold(start, |h, x| (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29));
        calls.push((Callee::Symbol(Symbol::new(n)), l));
        // Above its type may be anything.
        mix & Type::I32.mask() | 0xabcd_0000_0000_0000
    })
}
extern "C" fn called(a: u64, b: u64, n: u64) -> u64 {
    call(n as usize, vec![a, b])
}
#[allow(clippy::too_many_arguments)]
extern "C" fn called_with_nine(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64) -> u64 {
    call(3, vec![a, b, c, d, e, f, g, h, i])
}
/// Memory for code, near to this program so that calls reach.
struct Place(*mut u8);
const ROOM: usize = 1 << 20;
impl Place {
    fn new() -> Place {
        let near = (run_code as *const () as usize & !0xf_ffff) + (1 << 28);
        // Read, write, run; private, of nobody.
        let p = unsafe { mmap(near as *mut c_void, ROOM, 7, 0x22, -1, 0) } as *mut u8;
        assert!(!p.is_null() && p as isize != -1, "no memory");
        Place(p)
    }
    fn put(&self, f: &Func) {
        let code = select(f, &place(f));
        let wrong = check_allocation(&code, &allocate(&code));
        assert!(wrong.is_empty(), "{wrong:#?}\n{f}");
        let o = compile(f);
        assert!(o.bytes.len() < ROOM);
        unsafe { std::ptr::copy_nonoverlapping(o.bytes.as_ptr(), self.0, o.bytes.len()) };
        for r in &o.relocations {
            let to = match r.to {
                Goes::Symbol(s) => [callee_0 as *const (), callee_1 as _, callee_2 as _, callee_3 as _][s.index()],
                Goes::Trap(t) => [trap_0 as *const (), trap_1 as _, trap_2 as _, trap_3 as _, trap_4 as _][t.index()],
            };
            let at = self.0 as i64 + r.at as i64;
            let by = i32::try_from(to as i64 + r.add - at).expect("it is near");
            unsafe { (at as *mut i32).write_unaligned(by) };
        }
    }
    fn run(&self, registers: &[u64], world: &mut World) -> (u64, [u64; 2]) {
        let mut l = registers.to_vec();
        *l.last_mut().expect("the memory is last") = world.memory.as_mut_ptr() as u64;
        let mut results = [0; 2];
        CALLS.take();
        let end = unsafe { run_code(self.0 as _, l.as_ptr(), l[6..].as_ptr(), l.len() - 6, results.as_mut_ptr()) };
        world.calls = CALLS.take();
        (end, results)
    }
}
/// All that it would return goes to memory, but for two.
fn with_results_in_memory(mut f: Func) -> Func {
    // The interpreter begins with a frame of zeros, a real one has anything in it.
    let (entry, zero) = (f.entry(), f.number(Type::I64, 0));
    let before = f.blocks[entry].steps.len();
    for s in f.slots.keys().collect::<Vec<_>>() {
        let base = f.pure(Pure::SlotAddress(s, 0));
        for n in 0..f.slots[s].bytes / 8 {
            f.step(entry, Effect::Store(derust_opt::func::Place { base, offset: 8 * n as i32 }, zero));
        }
    }
    f.blocks[entry].steps.rotate_left(before);
    let memory = *f.blocks[f.entry()].parameters.last().expect("the memory is last");
    for b in f.blocks.keys() {
        if let End::Return(l) = &mut f.blocks[b].end {
            let all = l.split_off(2);
            for (n, v) in all.into_iter().enumerate() {
                f.step(b, Effect::Store(derust_opt::func::Place { base: memory, offset: 128 + 8 * n as i32 }, v));
            }
        }
    }
    f
}
fn gives_an_address_away(f: &Func) -> bool {
    f.blocks.iter().any(|b| {
        b.1.steps
            .iter()
            .any(|s| matches!(&s.effect, Effect::Call { arguments, .. } if arguments.len() == 3))
    })
}
fn check(p: &Place, name: &str, seed: u64, f: &Func) {
    p.put(f);
    for n in 0..4 {
        let mut r = Random((seed * 8 + n) | 1);
        let mut world = World { memory: (0..320).map(|_| r.next() as u8).collect(), calls: vec![], seen: vec![] };
        let mut native = world.clone();
        let odd = [0, 1, 2, 255, 1 << 31, u64::MAX];
        let mut l: Vec<u64> = (0..18).map(|_| if r.below(3) == 0 { r.of(&odd) } else { r.next() }).collect();
        l.push(MEMORY);
        let should = run(f, &l, &mut world, 200_000);
        world.seen.clear(); // nobody looks there in the machine code
        let (end, results) = p.run(&l, &mut native);
        let is = match end {
            0 => {
                let types = f.blocks.iter().find_map(|b| match &b.1.end {
                    End::Return(l) => Some(l.iter().map(|v| f.type_of(*v)).collect::<Vec<_>>()),
                    _ => None,
                });
                Outcome::Returned(
                    types
                        .expect("it has returned")
                        .iter()
                        .zip(results)
                        .map(|(t, v)| v & t.mask())
                        .collect(),
                )
            }
            1000 => Outcome::Wrong("a register was not kept".into()),
            n => Outcome::Trapped(Trap::new(n as usize - 1)),
        };
        if native != world {
            for (n, (is, should)) in native.memory.chunks(8).zip(world.memory.chunks(8)).enumerate() {
                if is != should {
                    println!("memory at {}: {is:x?}, but it should be {should:x?}", 8 * n);
                }
            }
            for (n, (is, should)) in native.calls.iter().zip(&world.calls).enumerate().filter(|x| x.1 .0 != x.1 .1) {
                println!("call {n}: {is:x?}, but it should be {should:x?}");
            }
        }
        assert!(is == should && native == world, "seed {seed}, {name}: {is:?}, but it should be {should:?}\n{f}");
    }
}
#[test]
fn machine_code_does_the_same() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (start, n) = (number("START", 1), number("SEEDS", 1500));
    let p = Place::new();
    let mut done = 0;
    for seed in start..start + n {
        let f = with_results_in_memory(body(seed));
        if gives_an_address_away(&f) {
            continue;
        }
        if std::env::var("TELL").is_ok() {
            eprintln!("seed {seed}\n{f}");
        }
        check(&p, "as it came", seed, &f);
        check(&p, "simplified", seed, &optimise(&f));
        done += 1;
    }
    println!("{done} bodies ran as machine code");
}
