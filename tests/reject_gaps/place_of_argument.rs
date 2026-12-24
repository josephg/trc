// The one argument of a call that lacks a trait is blamed, not the end of the call.
fn send<T: Send>(_: T) {}

fn main() {
    send( //~ ERROR
        std::ptr::null::<u8>(), //~ ERROR
    );
}
