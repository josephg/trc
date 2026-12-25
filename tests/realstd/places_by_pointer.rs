// Whoever calls a `#[track_caller]` fn through a pointer tells no place, so it is that of the fn; through a vtable it is told. A place that was told for one call is not there for the next.
use std::hint::black_box;
use std::panic::Location;

#[track_caller]
fn place() -> u32 { Location::caller().line() }
#[track_caller]
fn through() -> u32 { place() }
trait Told { #[track_caller] fn told(&self) -> u32; }
impl Told for u8 { #[track_caller] fn told(&self) -> u32 { Location::caller().line() } }
trait Untold { fn untold(&self) -> u32; }
impl Untold for u8 { #[track_caller] fn untold(&self) -> u32 { Location::caller().line() } }

fn main() {
    let f = black_box(place as fn() -> u32);
    let d: &dyn Told = black_box(&1u8);
    let u: &dyn Untold = black_box(&1u8);
    // Overflow in a routine would tell a place as well.
    let big = black_box(3i128) * black_box(1 << 90);
    println!("{} {} {}", f(), place(), f());
    println!("{} {} {}", through(), black_box(through as fn() -> u32)(), f());
    println!("{} {} {}", d.told(), 1u8.told(), f());
    println!("{} {} {}", u.untold(), f(), big % black_box(7));
    println!("{:?}", [1, 2].map(|x| x + f()));
}
