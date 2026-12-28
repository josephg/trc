// The operand of a closure, whose type only the call tells.
fn main() {
    let shift = |x| x << 40; //~ ERROR this arithmetic operation will overflow
    println!("{}", shift(1u32));
    let by = |x| {
        let n = 33;
        x >> n //~ ERROR this arithmetic operation will overflow
    };
    println!("{}", by(1i32));
    let parts = |x| x / 0; //~ ERROR this operation will panic at runtime
    println!("{}", parts(1u8));
}
