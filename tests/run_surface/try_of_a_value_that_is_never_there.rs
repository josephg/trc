#![feature(try_blocks, never_type)]
fn never(r: Result<impl Into<!>, u32>) -> u32 { match r { Ok(n) => n.into(), Err(e) => e } }
fn wide(r: Result<impl Into<u16>, u32>) -> u32 { match r { Ok(n) => n.into() as u32, Err(e) => e } }
fn empty(x: Result<!, u32>) -> u32 { never(try { x? }) }
fn some(x: Result<u8, u32>) -> u32 { wide(try { x? }) }
fn main() {
    println!("{} {} {}", empty(Err(3)), some(Ok(4)), some(Err(5)));
}
