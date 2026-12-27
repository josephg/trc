//@ a.rs
// A library computes its constants again for the code of its fns, after what others see of it is settled: also where a `const fn` with a closure is called.
#![feature(const_trait_impl, const_closures, f128)]
pub const fn twice(x: u8) -> (u8, u8) { let f = const |y: u8| y + x; (f(1), f(2)) }
const PAIR: (u8, u8) = twice(1);
pub const SEEN: (u8, u8) = twice(3);
pub fn pair() -> (u8, u8) { PAIR }
pub fn seen() -> u8 { SEEN.0 + SEEN.1 }
const FLOAT: i128 = 1.5f128 as i128;
pub fn float() -> i128 { FLOAT }
pub fn any<T: Default>(_: T) -> (u8, T) { const LATE: (u8, u8) = twice(7); (LATE.1, T::default()) }
//@ main.rs: a
const HERE: (u8, u8) = a::twice(5);
fn main() {
    println!("{:?} {} {:?} {:?}", a::pair(), a::seen(), a::SEEN, HERE);
    println!("{} {:?}", a::float(), a::any('x').0);
}
//@ expected
(2, 3) 9 (4, 5) (6, 7)
1 9
