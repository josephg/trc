// E0308: panic! diverges, the code around it is still checked
fn f(b: bool) -> i64 {
    if b {
        panic!("no");
    }
    'a'
}
fn main() {
    f(false);
}
