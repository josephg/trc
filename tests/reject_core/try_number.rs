fn f(x: u8) -> Option<u8> {
    let y = x?;
    Some(y) } fn main() { let _ = f(1); }
