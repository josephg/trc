// The attribute is not about the statement but about its first operand, and that cannot go.
fn assigned() {
    let mut a = 1;
    #[cfg(any())]
    a = 2; //~^ ERROR
}
fn added(a: u8) {
    #[cfg(any())]
    a + 1; //~^ ERROR
}
fn of_block() {
    #[cfg(any())]
    unsafe { a }.b = 1; //~^ ERROR
}
fn last(a: u8) {
    #[cfg(any())]
    a as u8 //~^ ERROR
}
fn main() {}
