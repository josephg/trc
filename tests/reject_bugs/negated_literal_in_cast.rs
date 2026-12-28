// A literal is of the type of the cast, also through brackets and signs.
fn first() -> u8 {
    -(60) as u8 //~ ERROR cannot apply unary operator `-` to type `u8`
}
fn second() -> i32 {
    (-(-{ 60 })) as u8 as i32 //~ ERROR cannot apply unary operator `-` to type `u8`
}
fn third() -> usize {
    (!(-(60))) as usize //~ ERROR cannot apply unary operator `-` to type `usize`
}
fn main() {
    println!("{} {} {}", first(), second(), third());
}
