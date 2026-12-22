struct S { a: i64 }
fn main() {
    let f = |s| s.a;
    f(S { a: 1 });
}
