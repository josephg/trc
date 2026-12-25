// `use core::str;` names the module: what that does not have the type has, also with type arguments (rune).
use core::{f64, str};
fn main() {
    println!("{:?} {:?}", str::parse::<usize>("12").ok(), str::parse::<u8>("x").is_err());
    println!("{:?} {} {}", str::from_utf8(b"ab"), str::len("abc"), f64::max(1.0, f64::MAX) > f64::consts::PI);
    println!("{}", str::eq_ignore_ascii_case("A", "a") && str::contains::<char>("abc", 'b'));
}
