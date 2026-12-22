// E0425: a call of a fn that is off
#[cfg(any())] fn f() {}
fn main() {
    f(); //~
}
