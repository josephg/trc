// The blocks of an `if` are not told what the whole is cast to.
fn main() {
    let f = (if true { |x| *x } else { |x| *x + 1 }) as fn(&u32) -> u32; //~ type annotations needed
    println!("{}", f(&1));
}
