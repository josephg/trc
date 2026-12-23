// A float that is an operand waits while a later one changes a variable: it was copied with an operation that floats do not have.
extern "C" { fn exit(c: i32) -> !; }
fn two(x: &u64, y: f64, w: f32, z: u64) -> u64 { *x * 100 + (y * 10.0) as u64 + w as u64 + z * 1000 }
fn f<'a>(mut p: &'a u64, q: &'a u64, mut y: f64, w: f32) -> u64 { two(p, y, w, { let mut n = 0; loop { n += 1; p = q; y += 1.0; if n > 1 { break n + y as u64; } } }) }
// `(literal as f32) as f64`: the first cast gives the literal its type, the second must not.
fn main() {
    let e = (2.5 as f32) as f64; let a = ((0.1 as f32) as f64) as f32; let b = (-0.1 as f64) as f32;
    unsafe { exit((!(f(&1, &2, 0.5, 3.0) == 4108 && e == 2.5 && a == 0.1 && b == -0.1 && (2.5 as f32) as f64 as i128 == 2)) as i32) }
}
