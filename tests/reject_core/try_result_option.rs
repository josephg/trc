fn f(x: Result<u8, u8>) -> Option<u8> {
    let y = x?;
    Some(y) } fn main() { let _ = f(Ok(1)); }
