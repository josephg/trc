struct S;
fn f() -> S { S }
fn main() {
    for i in 5 {}
    for i in &5 {}
    for (a, b) in f() {}
    for i in S {}
    for i in 1u8 {}
    let x = S;
    for i in x {}
    for i in x.y {}
    for i in "abc" {}
    for i in (1, 2) {}
    for i in Some(S) {}
    for i in true {}
    for i in &x {}
    for i in String::new() {}
    for i in 1.0 {}
    for i in 0..5.0 {}
    for i in S..S {}
}
