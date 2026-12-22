// E0277: the bound of a struct is not satisfied by what its field gets
struct S<F: Fn(i64) -> i64> {
    f: F,
}
fn main() {
    let s = S { f: 1i64 };
}
