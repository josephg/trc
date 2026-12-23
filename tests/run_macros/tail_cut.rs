// A macro call that is the value of a block, of which a `cfg` leaves nothing.
macro_rules! log { ($($t:tt)*) => { #[cfg(feature = "logging")] { $($t)* } } }
macro_rules! warn { ($($t:tt)*) => { log!(println!($($t)*)) } }
macro_rules! say { ($($t:tt)*) => { #[cfg(not(feature = "logging"))] { println!($($t)*) } } }
macro_rules! add { ($a:expr, $b:expr) => { #[allow(clippy::all)] unsafe { two($a, $b) } } }
unsafe fn two(a: u32, b: u32) -> u32 { a + b }
fn sum(a: u32) -> u32 { add!(a, 2) }
fn one(i: u32) { warn!("a {}", i) }
fn main() {
    one(1);
    for i in 0..3 { if i == 1 { warn!("b {}", i) } else { say!("c {}", i) } }
    let x = 3;
    if x == 3 { log!(println!("d")) }
    if x == 3 { warn!("e"); }
    println!("end {}", sum(3));
}
