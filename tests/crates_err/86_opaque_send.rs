// E0277: the type behind an opaque type of another crate is not Send
//@ a.rs
pub trait T {}
pub struct Raw(*const u8);
impl T for Raw {}
pub fn raw() -> impl T { Raw(0 as *const u8) }
//@ main.rs: a
fn send<T: Send>(_: T) {}
fn main() {
    send(a::raw()); //~
}
