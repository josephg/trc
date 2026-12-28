// Only a literal has the type of the cast: a sum is an `i32`, which may be negated.
fn main() {
    let c = std::env::args().count() == 1;
    println!("{} {} {}", (-(60 + 1)) as u8, (!(5)) as u8, -(60) as i8 as u8);
    println!("{} {}", (if c { -1 } else { 1 }) as u8, (-(3000000000)) as i64);
    let a = 60;
    println!("{} {}", (-a) as u16, (-(a)) as u64);
    println!("{}", (-(60i16)) as u8);
}
