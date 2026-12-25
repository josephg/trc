// Panics: attempt to negate with overflow. The type of the operand is known only after the closure is read.
fn main() {
    let k = |a| -a;
    println!("{}", k(std::hint::black_box(5i8)));
    println!("{}", k(std::hint::black_box(i8::MIN)));
}
