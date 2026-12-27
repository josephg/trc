fn f(x: Result<u8, u8>) -> u8 {
    let Ok(y) | Err(y): Result<u8, u8>=x else { return 0 }; //~ ERROR or-patterns in parentheses
    y
}
fn main() {}
