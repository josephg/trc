use std::cell::Cell;
struct Own<'a>(Vec<Cell<&'a u32>>);
fn same<T>(_: Option<T>) {}
fn main() {
    same::<for<'a, 'b> fn(Own<'a>, Own<'b>)>(None::<for<'a> fn(Own<'a>, Own<'a>)>);
}
