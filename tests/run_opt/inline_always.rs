// `#[inline(always)]` on fns longer than what is taken in otherwise, with large frames, that call themselves or each other, that
// panic and say where, and with things to drop.
#[inline(always)]
fn long(x: u64, a: &mut [u64; 40]) -> u64 {
    let mut b = [0u64; 40];
    for i in 0..40 { b[i] = a[i].wrapping_mul(x | 1).rotate_left(i as u32); }
    let mut s = x;
    for i in 0..40 {
        s = s.wrapping_add(b[i]) ^ b[39 - i];
        if s % 7 == 0 { a[i] = s; } else if s % 5 == 0 { a[39 - i] ^= s; } else { a[(s % 40) as usize] = i as u64; }
        s = match s % 11 { 0 => s / 3, 1 => s ^ 0xff, 2 => s << 3, 3 => s >> 5, 4 => !s, 5 => s.swap_bytes(), 6 => s.reverse_bits(), _ => s.wrapping_mul(31) };
    }
    s
}
#[inline(always)] fn twice(x: u64, a: &mut [u64; 40]) -> u64 { let y = long(x, a); long(y, a) ^ long(y + 1, a) }
#[inline(always)] fn down(n: u32) -> u32 { if n == 0 { 0 } else { n + down(n - 1) } }
#[inline(always)] fn even(n: u32) -> bool { n == 0 || odd(n - 1) }
#[inline(always)] fn odd(n: u32) -> bool { n != 0 && even(n - 1) }
struct Loud(u32);
impl Drop for Loud { fn drop(&mut self) { print!("{} ", self.0); } }
#[inline(always)] fn drops(n: u32) -> Option<Loud> { let a = Loud(n); let _b = Loud(n + 1); if n % 2 == 0 { return None; } Some(a) }
#[inline(always)] #[track_caller] fn place(x: Option<u32>) -> u32 { match x { Some(x) => x, None => std::panic::Location::caller().line() } }
trait Op { fn go(self, x: u64) -> u64; }
struct A; struct B;
impl Op for A { #[inline(always)] fn go(self, x: u64) -> u64 { let mut a = [x; 40]; twice(x, &mut a) } }
impl Op for B { #[inline(always)] fn go(self, x: u64) -> u64 { x + 1 } }
#[inline(always)] fn generic<T: Op>(t: T, x: u64) -> u64 { t.go(x) }
fn main() {
    let mut a = [3; 40];
    for x in 0..5 { println!("{:x} {:x} {:x}", twice(x, &mut a), generic(A, x), generic(B, x)); }
    let f: fn(u64, &mut [u64; 40]) -> u64 = twice;
    println!("{:x} {} {} {}", f(9, &mut a), down(20), even(31), odd(31));
    for n in 0..4 { let r = drops(n); println!("{}", r.is_some()); }
    println!("\n{} {}", place(Some(1)), place(None));
}
