//! An interpreter of a small stack machine: a loop around a match on an enum.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 6000000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}

#[derive(Clone, Copy)]
enum Op { Push(i64), Load(u8), Store(u8), Add, Sub, Mul, Mod, Lt, Jump(u16), Unless(u16), Call(u16), Ret, Halt }
struct Vm { stack: [i64; 64], sp: usize, vars: [i64; 8], calls: [usize; 16], depth: usize, steps: u64 }
impl Vm {
    fn push(&mut self, v: i64) { self.stack[self.sp] = v; self.sp += 1; }
    fn pop(&mut self) -> i64 { self.sp -= 1; self.stack[self.sp] }
    fn run(&mut self, code: &[Op]) -> i64 {
        let mut pc = 0;
        loop {
            let op = code[pc];
            pc += 1;
            self.steps += 1;
            match op {
                Op::Push(v) => self.push(v),
                Op::Load(i) => { let v = self.vars[i as usize]; self.push(v); }
                Op::Store(i) => { let v = self.pop(); self.vars[i as usize] = v; }
                Op::Add => { let b = self.pop(); let a = self.pop(); self.push(a.wrapping_add(b)); }
                Op::Sub => { let b = self.pop(); let a = self.pop(); self.push(a.wrapping_sub(b)); }
                Op::Mul => { let b = self.pop(); let a = self.pop(); self.push(a.wrapping_mul(b)); }
                Op::Mod => { let b = self.pop(); let a = self.pop(); self.push(if b == 0 { 0 } else { a.wrapping_rem(b) }); }
                Op::Lt => { let b = self.pop(); let a = self.pop(); self.push((a < b) as i64); }
                Op::Jump(t) => pc = t as usize,
                Op::Unless(t) => if self.pop() == 0 { pc = t as usize; },
                Op::Call(t) => { self.calls[self.depth] = pc; self.depth += 1; pc = t as usize; }
                Op::Ret => { self.depth -= 1; pc = self.calls[self.depth]; }
                Op::Halt => return self.vars[1],
            }
        }
    }
}
fn main() {
    // i = 0; s = 0; while i < n { s = f(s, i); i = i + 1 }     f: (s * 31 + i) % 1000003
    let code = [
        Op::Push(0), Op::Store(0), Op::Push(0), Op::Store(1),
        Op::Load(0), Op::Push(size() as i64), Op::Lt, Op::Unless(14),
        Op::Call(15), Op::Load(0), Op::Push(1), Op::Add, Op::Store(0), Op::Jump(4),
        Op::Halt,
        Op::Load(1), Op::Push(31), Op::Mul, Op::Load(0), Op::Add, Op::Push(1000003), Op::Mod, Op::Push(0), Op::Sub, Op::Store(1), Op::Ret,
    ];
    let mut vm = Vm { stack: [0; 64], sp: 0, vars: [0; 8], calls: [0; 16], depth: 0, steps: 0 };
    let v = vm.run(&code);
    show(v as u64); show(vm.steps);
}
