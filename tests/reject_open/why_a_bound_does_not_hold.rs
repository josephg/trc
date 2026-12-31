// The reason that rustc gives: of a future, of the kind of a closure, of what a fn takes; and only once.
use std::rc::Rc;
async fn wait() {}
async fn holds() { let r = Rc::new(1); wait().await; drop(r); }
fn send<T: Send>(_: T) {}
fn sync<T: Sync>(_: T) {}
fn takes(_: impl Fn(i32)) {}
fn unsigned(_: u8) {}
fn main() {
    send(holds()); //~ ERROR future cannot be sent between threads safely
    sync(holds()); //~ ERROR future cannot be shared between threads safely
    takes(unsigned); //~ ERROR type mismatch in
    for _ in 5u8 {} //~ ERROR
}
