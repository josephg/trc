// E0220: the bound has no such associated type
trait Tr {
    type Out;
}
fn f<T: Tr>(t: T::In) {}
fn main() {}
