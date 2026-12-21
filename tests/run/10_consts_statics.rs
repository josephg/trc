// Const evaluation, statics, static mut, data with relocations, promoted constants.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
const BITS: u32 = 5;
const SIZE: usize = 1 << BITS;
const MASK: usize = SIZE - 1;
const NEG: i32 = -(7 * 3) + LATER as i32;
const LATER: u8 = b'a' - 0x60;
const FLAG: bool = SIZE > 16 && !(NEG > 0);
const ORIGIN: Pt = Pt { x: 3, y: NEG };
const NAMES: [&str; 3] = ["ab", "cde", "f"];

#[derive(Clone, Copy)]
struct Pt {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
enum Op {
    Nop,
    Push(i64),
    Add,
}

static PRIMES: [u16; 8] = [2, 3, 5, 7, 11, 13, 17, 19];
static PROGRAM: [Op; 5] = [Op::Push(40), Op::Push(2), Op::Nop, Op::Add, Op::Push(-1)];
static GREETING: &str = "static str";
static TABLE: &[Pt] = &[ORIGIN, Pt { x: 1, y: 2 }];
static ZEROED: [u64; 1024] = [0; 1024];
static mut COUNTER: u64 = 100;
static mut BUF: [u8; SIZE] = [7; SIZE];

impl Pt {
    const UNIT: Pt = Pt { x: 1, y: 1 };
}

fn next() -> u64 {
    unsafe {
        COUNTER += 1;
        COUNTER
    }
}

fn run() -> i64 {
    let mut stack = [0i64; 8];
    let mut sp = 0;
    for i in 0..4 {
        match PROGRAM[i] {
            Op::Nop => {}
            Op::Push(v) => {
                stack[sp] = v;
                sp += 1;
            }
            Op::Add => {
                sp -= 1;
                stack[sp - 1] += stack[sp];
            }
        }
    }
    stack[0]
}

fn main() {
    p(SIZE as i64);
    p(MASK as i64);
    p(NEG as i64);
    p(FLAG as i64);
    p(ORIGIN.y as i64);
    p(Pt::UNIT.x as i64);
    nl();
    let mut t = 0;
    for i in 0..PRIMES.len() {
        t += PRIMES[i] as i64;
    }
    p(t);
    p(run());
    p(GREETING.len() as i64);
    put(GREETING.as_bytes()[7]);
    p(NAMES[1].len() as i64);
    p(TABLE[1].y as i64 + TABLE[0].x as i64);
    p(TABLE.len() as i64);
    p(ZEROED[1023] as i64);
    nl();
    next();
    next();
    p(next() as i64);
    unsafe {
        BUF[3] = 1;
        let i = SIZE - 1;
        BUF[i] += BUF[3];
        p(BUF[i] as i64);
        p(BUF[4] as i64);
    }
    // A const is a fresh value at each use.
    let mut o = ORIGIN;
    o.x = 50;
    p(ORIGIN.x as i64 + o.x as i64);
    nl();
}
