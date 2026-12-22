// E0308: a closure is not generic: its first call fixes the type of the parameter
fn main() {
    let id = |a| a;
    id(1i64);
    id(true);
}
