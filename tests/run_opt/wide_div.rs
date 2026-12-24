// `u128` divided by powers of two, and by small constants where the upper half is known to be 0.
macro_rules! by { ($($n:ident $v:expr),*) => { $( #[inline(never)] fn $n(x: u128) -> (u128, u128) { (x / $v, x % $v) } )* } }
by!(one 1, two 2, sixteen 16, half 1 << 63, whole 1 << 64, more 1 << 65, most 1 << 127, ten 10);
#[inline(never)] fn small(x: u64) -> (u128, u128) { (x as u128 / 10, x as u128 % 10) }
#[inline(never)] fn signed(x: i128) -> (i128, i128) { (x / 16, x % 16) }
#[inline(never)] fn zero(x: u64, y: u128) -> u128 { x as u128 / y }
const C: u128 = (u128::MAX / 32) % (1 << 100);
fn main() {
    for x in [0, 1, 15, 16, 17, u64::MAX as u128, 1 << 64, (1 << 64) + 5, u128::MAX, u128::MAX / 3] {
        println!("{:?} {:?} {:?} {:?}", one(x), two(x), sixteen(x), half(x));
        println!("{:?} {:?} {:?} {:?}", whole(x), more(x), most(x), ten(x));
        println!("{:?} {:?} {:?}", small(x as u64), signed(x as i128), signed(-(x as i128 >> 1)));
        println!("{x} {x:x} {x:o} {x:b} {x:#X}");
    }
    println!("{C} {}", zero(9, 4));
    if cfg!(not(target_family = "wasm")) { println!("{}", std::panic::catch_unwind(|| zero(9, 0)).is_err()); }
}
