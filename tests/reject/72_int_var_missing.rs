trait A {}
impl A for bool {}
fn f<T: A>(t: T) {}
fn main() {
    f(1);
}
