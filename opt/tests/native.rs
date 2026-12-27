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
use std::{
    arch::global_asm,
    cell::RefCell,
    ffi::c_void,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
};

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
/// `run_code` keeps its stack pointer in one place, so only one test runs at a time.
static ONE: Mutex<()> = Mutex::new(());
const ROOM: usize = 1 << 20;
impl Place {
    fn new() -> Place {
        // Tests run side by side.
        static PLACES: AtomicUsize = AtomicUsize::new(1);
        let near = (run_code as *const () as usize & !0xf_ffff) + (PLACES.fetch_add(1, Relaxed) << 28);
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
/// `f` has to do what the interpreter says of `like`.
fn check(p: &Place, name: &str, seed: u64, f: &Func, like: &Func) {
    check_with(p, name, seed, f, like, &|_| {});
}
/// All NaNs in memory that is full of floats become the same one: which bits they have, Rust does not say.
fn one_nan(t: Type) -> impl Fn(&mut Vec<u8>) {
    move |memory| {
        for x in memory.chunks_exact_mut(t.bytes() as usize) {
            let is_nan = match t {
                Type::F32 => f32::from_le_bytes(x.try_into().expect("4 bytes")).is_nan(),
                Type::F64 => f64::from_le_bytes(x.try_into().expect("8 bytes")).is_nan(),
                _ => false,
            };
            if is_nan {
                x.fill(0xff);
            }
        }
    }
}
/// The same, with what is to be done to the memory before it is compared.
fn check_with(p: &Place, name: &str, seed: u64, f: &Func, like: &Func, plain: &dyn Fn(&mut Vec<u8>)) {
    p.put(f);
    for n in 0..4 {
        let mut r = Random((seed * 8 + n) | 1);
        let mut world = World { memory: (0..6000).map(|_| r.next() as u8).collect(), calls: vec![], seen: vec![] };
        let mut native = world.clone();
        let odd = [0, 1, 2, 255, 1 << 31, u64::MAX];
        let mut l: Vec<u64> = (0..18).map(|_| if r.below(3) == 0 { r.of(&odd) } else { r.next() }).collect();
        l.push(MEMORY);
        let should = run(like, &l, &mut world, 200_000);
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
        plain(&mut native.memory);
        plain(&mut world.memory);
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
    let _one = ONE.lock();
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
        check(&p, "as it came", seed, &f, &f);
        check(&p, "simplified", seed, &optimise(&f), &f);
        done += 1;
    }
    println!("{done} bodies ran as machine code");
}

/// A loop that goes through some arrays and does something with each element.
fn array_loop(r: &mut Random) -> Func {
    use Type::*;
    let mut f = Func::default();
    let (entry, top, end) = (f.block(), f.block(), f.block());
    // As the bodies of `common` have them, so that they can be called the same way.
    for t in [I8, I16, I32, I64, F32, F64] {
        (0..3).for_each(|_| {
            f.parameter(entry, t);
        });
    }
    let given = f.blocks[entry].parameters.clone();
    let memory = f.parameter(entry, I64);
    let few = f.number(I32, 127);
    let some = f.pure(Pure::Binary(Binary::And, given[6], few));
    let one32 = f.number(I32, 1);
    let some = f.pure(Pure::Binary(Binary::Add, some, one32));
    let times = f.pure(Pure::Convert(Convert::ZeroExtend, I64, some));
    let (zero, one) = (f.number(I64, 0), f.number(I64, 1));
    let i = f.parameter(top, I64);
    let sums: Vec<Value> = (0..r.below(3)).map(|_| f.parameter(top, r.of(&[I32, I64]))).collect();
    let mut have: Vec<Value> = given[..18].to_vec();
    let place = |f: &mut Func, r: &mut Random, t: Type| {
        // Each array has 1,100 bytes, and some begin in the middle of others.
        let start = [0, 1100, 2200, 3300, 8, 1108][r.below(6)] / t.bytes() as i32 * t.bytes() as i32;
        let by = f.number(I64, t.bytes().trailing_zeros() as i64);
        let at = f.pure(Pure::Binary(Binary::Shl, i, by));
        let base = f.pure(Pure::Binary(Binary::Add, memory, at));
        derust_opt::func::Place { base, offset: 320 + start }
    };
    for _ in 0..1 + r.below(3) {
        let t = r.of(&[I8, I16, I32, I64, I32, I64, F32, F64]);
        let p = place(&mut f, r, t);
        have.push(f.step(top, Effect::Load(t, p))[0]);
    }
    let pick = |f: &mut Func, r: &mut Random, have: &[Value], t: Type| {
        let l: Vec<Value> = have.iter().copied().filter(|v| f.type_of(*v) == t).collect();
        // Mostly the latest.
        if r.below(5) == 0 && !t.is_float() {
            let n = r.of(&[0, 1, 3, 10, 127, -1, -128]);
            f.number(t, n)
        } else if r.below(3) > 0 {
            l[l.len() - 1]
        } else {
            r.of(&l)
        }
    };
    let is_nan_free = |f: &mut Func, v: Value| {
        let t = f.type_of(v);
        let bits = if t == F32 {
            f32::NAN.to_bits() as u64
        } else {
            f64::NAN.to_bits()
        };
        let _ = (f, bits);
        v
    };
    for _ in 0..r.below(7) {
        use Binary::*;
        let t = r.of(&[I8, I16, I32, I64, I32, I64]);
        let (x, y) = (pick(&mut f, r, &have, t), pick(&mut f, r, &have, t));
        let compare = |f: &mut Func, r: &mut Random| {
            use Compare::*;
            let s = r.of(&[I8, I16, I32, I64]);
            let (x, y) = (pick(f, r, &have, s), pick(f, r, &have, s));
            let o = r.of(&[Equal, NotEqual, LessSigned, LessUnsigned, LessEqualSigned, LessEqualUnsigned]);
            f.pure(Pure::Compare(o, x, y))
        };
        let p = match r.below(8) {
            0..=2 => Pure::Binary(r.of(&[Add, Sub, And, Or, Xor, Mul]), x, y),
            3 => {
                let by = f.number(t, r.below(t.bits() as usize) as i64);
                Pure::Binary(r.of(&[Shl, ShrUnsigned, ShrSigned, RotateRight]), x, by)
            }
            4 => Pure::Select(compare(&mut f, r), x, y),
            5 => Pure::Convert(Convert::ZeroExtend, r.of(&[I16, I32, I64]), compare(&mut f, r)),
            _ => {
                let from = r.of(&[I8, I16, I32]);
                let to = r.of(&[I16, I32, I64]);
                if to.bits() <= from.bits() {
                    continue;
                }
                let x = pick(&mut f, r, &have, from);
                Pure::Convert(r.of(&[Convert::ZeroExtend, Convert::SignExtend]), to, x)
            }
        };
        let v = f.pure(p);
        have.push(is_nan_free(&mut f, v));
    }
    for _ in 0..r.below(3) {
        let t = r.of(&[I8, I16, I32, I64, F32, F64]);
        let (p, v) = (place(&mut f, r, t), pick(&mut f, r, &have, t));
        f.step(top, Effect::Store(p, v));
    }
    let next = f.pure(Pure::Binary(Binary::Add, i, one));
    let mut back = vec![next];
    for s in &sums {
        let t = f.type_of(*s);
        let x = pick(&mut f, r, &have, t);
        let sum = f.pure(Pure::Binary(r.of(&[Binary::Add, Binary::Add, Binary::And, Binary::Or, Binary::Xor]), *s, x));
        let sum = if r.below(3) == 0 {
            // The larger or smaller of the two, in each of the ways to say that.
            let o = r.of(&[
                Compare::LessSigned,
                Compare::LessEqualSigned,
                Compare::LessUnsigned,
                Compare::LessEqualUnsigned,
            ]);
            let (a, b) = if r.below(2) == 0 { (*s, x) } else { (x, *s) };
            let q = f.pure(Pure::Compare(o, a, b));
            let (a, b) = if r.below(2) == 0 { (*s, x) } else { (x, *s) };
            f.pure(Pure::Select(q, a, b))
        } else {
            sum
        };
        let c = pick(&mut f, r, &have, I32);
        let zero = f.number(I32, 0);
        let c = f.pure(Pure::Compare(Compare::LessSigned, c, zero));
        back.push(if r.below(3) == 0 {
            f.pure(Pure::Select(c, sum, *s))
        } else {
            sum
        });
    }
    let start: Vec<Value> = std::iter::once(zero)
        .chain(sums.iter().map(|s| f.type_of(*s)).map(|t| given[if t == I32 { 7 } else { 10 }]))
        .collect();
    f.blocks[entry].end = End::Jump(Edge { to: top, arguments: start });
    let ends = match r.below(2) {
        0 => f.pure(Pure::Compare(Compare::Equal, next, times)),
        _ => f.pure(Pure::Compare(Compare::LessUnsigned, next, times)),
    };
    let (go, stop) = (Edge { to: top, arguments: back.clone() }, Edge { to: end, arguments: vec![] });
    let is_equal = matches!(f.values[ends].def, Def::Pure(Pure::Compare(Compare::Equal, ..)));
    f.blocks[top].end = if is_equal {
        End::Branch(ends, stop, go)
    } else {
        End::Branch(ends, go, stop)
    };
    // What it collected, in a type that is the same always.
    let mut l: Vec<Value> = back[1..].to_vec();
    l.push(next);
    l.push(next);
    for (n, v) in l.iter().enumerate() {
        f.step(end, Effect::Store(derust_opt::func::Place { base: memory, offset: 8 * n as i32 }, *v));
    }
    f.blocks[end].end = End::Return(l[l.len() - 2..].to_vec());
    f
}
#[test]
fn loops_in_vectors_do_the_same() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (start, n) = (number("START", 1), number("SEEDS", 3000));
    let _one = ONE.lock();
    let p = Place::new();
    let mut in_vectors = 0;
    for seed in start..start + n {
        let mut r = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let f = array_loop(&mut r);
        assert!(derust_opt::verify::verify(&f).is_empty(), "seed {seed}: {:?}\n{f}", derust_opt::verify::verify(&f));
        let g = optimise(&f);
        in_vectors += g.blocks.iter().any(|b| {
            b.1.steps.iter().any(|s| {
                matches!(&s.effect, Effect::Load(..) | Effect::Store(..))
                    && s.effect.operands().iter().chain(&s.results).any(|v| g.type_of(*v).is_vector())
            })
        }) as usize;
        check(&p, "in vectors", seed, &g, &f);
    }
    println!("{n} loops, {in_vectors} of them in vectors");
}

/// Rows of numbers, side by side in memory, on which the same is done column by column, mostly.
fn rows(r: &mut Random) -> (Func, Type) {
    use Type::*;
    let mut f = Func::default();
    let entry = f.block();
    for t in [I8, I16, I32, I64, F32, F64] {
        (0..3).for_each(|_| {
            f.parameter(entry, t);
        });
    }
    let given = f.blocks[entry].parameters.clone();
    let memory = f.parameter(entry, I64);
    let t = r.of(&[I64, I64, I64, I32, I32, F64, F32]);
    let bytes = t.bytes() as i32;
    let odd = given.iter().copied().find(|v| f.type_of(*v) == t).expect("three of each");
    // Rows may lie in each other, or a pointer from outside may lead into them.
    let some = f.number(I64, 0x78);
    let any = f.pure(Pure::Binary(Binary::And, given[9], some));
    let any = f.pure(Pure::Binary(Binary::Add, memory, any));
    let lies_apart = r.below(3) > 0;
    let starts: Vec<i32> = (0..4)
        .map(|n| if lies_apart { 64 * n } else { bytes * r.below(12) as i32 })
        .map(|n| 1024 + n)
        .collect();
    let in_pairs = r.below(4) == 0;
    let at = |row: usize, lane: usize| {
        let far = if in_pairs && lane >= 2 { 512 } else { 0 };
        derust_opt::func::Place { base: memory, offset: starts[row] + far + bytes * lane as i32 }
    };
    let other = |r: &mut Random| derust_opt::func::Place { base: any, offset: 1024 + bytes * r.below(24) as i32 };
    let few = f.number(I64, u32::MAX as i64);
    let mut now: Vec<Vec<Value>> = vec![vec![]; 4];
    if r.below(2) == 0 {
        for lane in 0..4 {
            (0..4).for_each(|row| now[row].push(f.step(entry, Effect::Load(t, at(row, lane)))[0]));
        }
    } else {
        for (row, l) in now.iter_mut().enumerate() {
            l.extend((0..4).map(|lane| f.step(entry, Effect::Load(t, at(row, lane)))[0]));
            if r.below(8) == 0 {
                f.step(entry, Effect::Store(other(r), odd));
            }
        }
    }
    let ints = [Binary::Add, Binary::Sub, Binary::Xor, Binary::And, Binary::Or, Binary::Mul];
    let floats = [Binary::FloatAdd, Binary::FloatSub, Binary::FloatMul];
    for _ in 0..1 + r.below(12) {
        let o = if t.is_float() { r.of(&floats) } else { r.of(&ints) };
        let (to, from, third) = (r.below(4), r.below(4), r.below(4));
        // As in the second half of a round of BLAKE2: one row is moved on against the other.
        let moved = if r.below(3) == 0 { r.below(4) } else { 0 };
        let by = r.of(&[1i64, 7, 16, 24, 31, 32, 63]) % t.bits() as i64;
        let turn = r.of(&[
            None,
            Some(Binary::RotateRight),
            Some(Binary::Shl),
            Some(Binary::ShrUnsigned),
            Some(Binary::ShrSigned),
        ]);
        let is_mixed = r.below(10) == 0;
        for lane in 0..4 {
            let (mut a, mut b) = (now[to][lane], now[from][(lane + moved) % 4]);
            if r.below(3) == 0 && o.commutes() && !o.is_float() {
                std::mem::swap(&mut a, &mut b);
            }
            let v = match (o, t) {
                (Binary::Mul, I64) => {
                    let (a, b) = (f.pure(Pure::Binary(Binary::And, a, few)), f.pure(Pure::Binary(Binary::And, b, few)));
                    let v = f.pure(Pure::Binary(Binary::Mul, a, b));
                    f.pure(Pure::Binary(Binary::Add, v, now[third][lane]))
                }
                _ if is_mixed && lane == 2 => {
                    f.pure(Pure::Binary(if t.is_float() { Binary::FloatMul } else { Binary::Xor }, a, odd))
                }
                _ => f.pure(Pure::Binary(o, a, b)),
            };
            now[to][lane] = match turn {
                Some(o) if !t.is_float() => {
                    let by = f.number(t, by);
                    f.pure(Pure::Binary(o, v, by))
                }
                _ => v,
            };
        }
        if r.below(12) == 0 {
            // Seen from outside in the middle of it all.
            f.step(entry, Effect::Store(other(r), now[to][1]));
            now[from][3] = f.step(entry, Effect::Load(t, other(r)))[0];
        }
    }
    let mut stores: Vec<(usize, usize)> = (0..4).flat_map(|row| (0..4).map(move |lane| (row, lane))).collect();
    if r.below(2) == 0 {
        (1..stores.len()).for_each(|n| stores.swap(n, r.below(n + 1)));
    }
    let turned = if r.below(3) == 0 { r.below(4) } else { 0 };
    for (row, lane) in stores {
        f.step(entry, Effect::Store(at(row, lane), now[row][(lane + turned * row) % 4]));
        if r.below(40) == 0 {
            let v = f.step(entry, Effect::Load(t, other(r)))[0];
            f.step(entry, Effect::Store(derust_opt::func::Place { base: memory, offset: 4000 }, v));
        }
    }
    let zero = f.number(I64, 0);
    f.blocks[entry].end = End::Return(vec![zero, zero]);
    (f, t)
}
#[test]
fn rows_in_vectors_do_the_same() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (start, n) = (number("START", 1), number("SEEDS", 3000));
    let _one = ONE.lock();
    let p = Place::new();
    let mut in_vectors = 0;
    for seed in start..start + n {
        let mut r = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let (f, t) = rows(&mut r);
        assert!(derust_opt::verify::verify(&f).is_empty(), "seed {seed}: {:?}\n{f}", derust_opt::verify::verify(&f));
        let g = optimise(&f);
        in_vectors += g.values.iter().any(|v| matches!(v.1.def, Def::Pure(Pure::Vector(..)))) as usize;
        check_with(&p, "rows", seed, &g, &f, &one_nan(t));
    }
    println!("{n} bodies with rows, {in_vectors} with vectors");
}
