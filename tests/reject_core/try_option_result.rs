fn f(x: Option<u8>) -> Result<u8, u8> {
    let y = x?;
    Ok(y) } fn main() { let _ = f(None); }
