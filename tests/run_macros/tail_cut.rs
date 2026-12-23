// A macro call that is the value of a block, of which a `cfg` leaves nothing.
macro_rules! log { ($($t:tt)*) => { #[cfg(feature = "logging")] { $($t)* } } }
macro_rules! warn { ($($t:tt)*) => { log!(println!($($t)*)) } }
macro_rules! say { ($($t:tt)*) => { #[cfg(not(feature = "logging"))] { println!($($t)*) } } }
fn one(i: u32) { warn!("a {}", i) }
fn main() {
    one(1);
    for i in 0..3 { if i == 1 { warn!("b {}", i) } else { say!("c {}", i) } }
    let x = 3;
    if x == 3 { log!(println!("d")) }
    if x == 3 { warn!("e"); }
    println!("end");
}
