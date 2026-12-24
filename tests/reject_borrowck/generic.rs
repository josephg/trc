fn f<T>(t: T) -> (T, T) {
 (t, t) //~ use of moved value
}
fn main() {}
