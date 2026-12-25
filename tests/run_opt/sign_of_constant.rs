// A `u32` that is read as an `i32` and then widened, also where the call is replaced by the body and the number is known.
fn wide(x: u32) -> i128 { (x as i32) as i128 }
fn long(x: u32) -> i64 { (x as i32) as i64 }
fn back(x: i32) -> u64 { (x as u32) as u64 }
fn float(x: u32) -> f64 { (x as i32) as f64 }
fn or(x: u32) -> i32 { (0xfffffffeu32 | x) as i32 }
fn below(x: u32) -> bool { ((x ^ 1) as i32) < 0 }
fn above(x: i32) -> bool { ((x ^ 1) as u32) > 5 }

fn main() {
    let closure = |x: u32| (x as i32) as i64;
    println!("{} {} {} {} {}", wide(4294967294), long(4294967294), back(-2), float(4294967294), closure(4294967294));
    println!("{} {} {} {}", or(0xfffffffe), or(0xfffffffe) as i128, below(0xffffffff), above(-2));
    println!("{} {}", (4294967294u32 as i32) < 0, (-2i32 as u32) > 5);
}
