// (none): an array length may not depend on a parameter. rustc: "generic parameters may not be used in const operations"
trait Tr {
    const N: usize;
}
fn f<T: Tr>() -> i64 {
    let a = [1i64; T::N];
    a[0]
}
fn main() {}
