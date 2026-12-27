use std::mem::size_of;
trait Named {
    const LEN: usize;
}
fn of_type<T>() {
    let _ = [0; size_of::<T>()]; //~ ERROR
}
fn of_trait<T: Named>() {
    let _ = [0; T::LEN]; //~ ERROR
}
fn of_constant<const N: usize>() {
    let _ = [0; size_of::<*const [u8; N]>()]; //~ ERROR
}
fn as_type<T>() {
    let _: [u8; size_of::<*const T>()]; //~ ERROR
}
fn without_size<T: ?Sized>() {
    let _ = [0; size_of::<&T>()]; //~ ERROR
}
fn of_drops<T>() {
    let _ = [0; std::mem::needs_drop::<T>() as usize]; //~ ERROR
}
fn of_item<T: Has>() {
    let _ = [0; size_of::<*const T::Item>()]; //~ ERROR
}
trait Has {
    type Item: ?Sized;
}
fn main() {}
