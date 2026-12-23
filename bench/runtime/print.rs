//! A program that prints a lot: lines with integers and strings, some with a width, a table as `{:?}`.
static mut SIZE: u32 = 300000;
/// The size of the work, read so that no compiler knows it.
fn size() -> u32 { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
#[derive(Debug, Clone, Copy)]
enum Kind { Fruit, Root(u8), Leaf { green: bool } }
#[derive(Debug)]
struct Row { id: u32, name: &'static str, kind: Kind }
fn main() {
    let names = ["apple", "fig", "red cabbage", "leek"];
    let kinds = [Kind::Fruit, Kind::Root(7), Kind::Leaf { green: true }];
    let mut total = 0u64;
    for n in 0..size() {
        let x = n.wrapping_mul(2654435761) >> (n & 31);
        let name = names[(n & 3) as usize];
        println!("{} {}", x, name);
        total += x as u64;
        if n % 4 == 0 { println!("{name:>12}|{x:<10}|{:5}%", n % 101); }
        if n % 16 == 0 { println!("{:?}", Row { id: n, name, kind: kinds[(n / 16 % 3) as usize] }); }
    }
    println!("total {total}");
}
