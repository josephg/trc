struct Wow<const N: usize>;
fn main() {
    let _: Wow<|| ()>; //~ ERROR
}
