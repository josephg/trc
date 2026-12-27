// `..` twice in what an assignment takes apart, and a declared type that ends as an expression could.
struct Pair<T, const N: usize>([T; N]);
fn main() {
    let (mut _a, mut _b) = (1, 2);
    [_a, .., _b, ..] = [0, 1];
    (_a, .., _b, ..) = (0, 1);
    let _: Pair<u32, 13> = ();
}
fn of_let() {
    let [_a, .., _b, ..] = [0, 1];
    let (_a, .., _b, ..) = (0, 1);
}
