use lab::*; fn g(n: i32) -> Result<i32, &'static str> { if n < 0 { Err("neg") } else { Ok(n) } }
fn f(n: i32) -> Result<i32, &'static str> { let r = g(1)? + g(n)? * g(2)?; Ok(r) }
fn main() { show!(f(3).unwrap_or(0)); show!(f(-3).err()); }
