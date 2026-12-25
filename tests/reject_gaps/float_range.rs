// A literal that is infinite in its type is an error, as one of an integer.
fn main() {
    let a: f32 = 1e39; //~ ERROR literal out of range for `f32`
    let b = 1e309; //~ ERROR literal out of range for `f64`
    let c = -1e39f32; //~ ERROR literal out of range for `f32`
    let d = 1e39;
    println!("{a} {b} {c} {d} {}", f32::MAX);
}
