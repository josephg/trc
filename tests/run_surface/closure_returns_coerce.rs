// A later value that a closure returns becomes what the first one was, also within a tuple.
fn main() { let s: &[u8] = &[1]; let c = |i: u8| { if i == 1 { return (i, s); } if let Some(v) = Some(b"x") { return (i, v); } (i, b"yy") }; println!("{:?} {:?} {:?}", c(1), c(2), c(3)); 
 let c = |i: u8| { if i == 1 { return Ok((i, s)); } if let Some(v) = Some(b"x") { return Ok((i, v)); } Err("a") }; println!("{:?} {:?} {:?}", c(1), c(2), c(3)); }
