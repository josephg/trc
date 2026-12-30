// The only panic of a program is that of a product of 64 bits: on wasm a routine finds it, which panics by itself.
fn main() {
    println!("before");
    let (x, y) = (std::hint::black_box(i64::MAX), std::hint::black_box(3i64));
    println!("{}", x * y);
}
