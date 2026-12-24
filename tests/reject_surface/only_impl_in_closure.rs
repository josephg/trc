fn main() { let _x = |a: (), b: ()| { Err(a)?; Ok(b) }; }
