// A `.` belongs to a number with a radix only right behind its digits; behind a suffix it is a token of its own.
macro_rules! n { ($($t:tt)*) => { [$(stringify!($t)),*] } }
fn main() {
    println!("{:?}", n!(0b0x. 0o7u8. 0x1g. 0b0x.1 0x_1i32. ));
    println!("{:?}", n!(0b0x.. 0x1f.max 0b1.x));
}
