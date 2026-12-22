// Ways to count and to number arguments, in constants, array lengths and discriminants.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

macro_rules! replace {
    ($_t:tt $e:expr) => { $e };
}
macro_rules! count_sum {
    ($($t:tt)*) => { 0usize $(+ replace!($t 1usize))* };
}
macro_rules! count_array {
    ($($t:tt)*) => { [$(replace!($t 0u8)),*].len() };
}
macro_rules! count_halves {
    () => { 0usize };
    ($one:tt) => { 1usize };
    ($($a:tt $b:tt)*) => { count_halves!($($a)*) << 1usize };
    ($odd:tt $($a:tt $b:tt)*) => { count_halves!($($a)*) << 1usize | 1usize };
}
macro_rules! numbered {
    ($e:ident: $($v:ident),*) => {
        #[derive(Clone, Copy)]
        enum $e { $($v),*, Last }
        impl $e {
            const COUNT: usize = $e::Last as usize;
            const ALL: [$e; count_sum!($($v)*)] = [$($e::$v),*];
        }
    };
}
macro_rules! indices {
    (@go $i:expr;) => {};
    (@go $i:expr; $h:ident $($t:ident)*) => {
        const $h: usize = $i;
        indices!(@go $i + 1; $($t)*);
    };
    ($($t:ident)*) => { indices!(@go 0; $($t)*); };
}
numbered!(Day: Mon, Tue, Wed, Thu, Fri);
indices!(RED GREEN BLUE);
const SIZE: usize = count_sum!(a b c);
static TABLE: [i64; count_array!(1 2 3 4)] = [5; count_halves!(x x x x)];
struct Regs {
    r: [i64; count_sum!((a b) [c] {d e} f) + SIZE],
}
fn main() {
    p(count_sum!() as i64);
    p(count_sum!(a, b, c) as i64);
    p(count_array!(a (b c) d) as i64);
    p(count_halves!() as i64);
    p(count_halves!(a) as i64);
    p(count_halves!(a b c d e f g) as i64);
    p(count_halves!(a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a) as i64);
    nl();
    p(Day::COUNT as i64);
    p(Day::ALL.len() as i64);
    p(Day::ALL[3] as i64);
    p(RED as i64);
    p(GREEN as i64);
    p(BLUE as i64);
    p(TABLE.len() as i64 * TABLE[3]);
    let r = Regs { r: [2; 7] };
    p(r.r.len() as i64 + r.r[BLUE]);
    nl();
}
