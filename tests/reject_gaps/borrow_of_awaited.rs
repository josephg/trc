//@ edition:2021
//! `&e.await` for a `&T`: the awaited value has to be a `T`, a `Deref` does not help. If `T` has no size it does.
fn take<T: ?Sized>(_: &T) {}
async fn boxed() -> Box<i32> { Box::new(1) }
async fn text() -> String { String::new() }
async fn right() { let b = boxed().await; take::<i32>(&b); take::<str>(&text().await); take::<Box<i32>>(&boxed().await); }
async fn wrong() { take::<i32>(&boxed().await); } //~ ERROR mismatched types
fn main() { let _ = (right(), wrong()); }
