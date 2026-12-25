// A number that waits as an operand is no operand of another type of what is between.
fn floats(x: u8) -> f32 { (0u64 as f32) - (0u8.wrapping_sub(x) as f32) }
fn doubles(x: i32) -> f64 { (0i32 as f64) - (0i32.wrapping_sub(x) as f64) }
fn longs(x: u32) -> u64 { 0u64.wrapping_sub(0u32.wrapping_sub(x) as u64) }
fn words(x: u64) -> u32 { 0u32.wrapping_sub(0u64.wrapping_sub(x) as u32) }

fn main() { println!("{} {} {} {}", floats(3), doubles(3), longs(3), words(3)); }
