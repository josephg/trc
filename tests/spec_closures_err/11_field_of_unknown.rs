// E0282: a field is used before the type of the parameter is known
struct S {
    a: i64,
}
fn main() {
    let f = |s| s.a;
    f(S { a: 1 });
}
