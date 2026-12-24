// Patterns of parameters and loops with a comma in the arguments of their type.
struct P<A, B>(A, B);
fn f(P::<u8, u16>(a, b): P<u8, u16>, (c, d): (u8, u8)) -> u32 { a as u32 + b as u32 + c as u32 + d as u32 }
fn main() {
    println!("{}", f(P(1, 2), (3, 4)));
    for P::<i32, i32>(a, b) in [P(1, 2), P(3, 4)] { println!("{a} {b}"); }
    let mut n = 0;
    let mut inc = |k| { n += k; n };
    println!("{} {}", inc(2), inc(3));
}
