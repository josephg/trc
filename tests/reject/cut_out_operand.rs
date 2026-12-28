// The attribute is not about the statement but about its first operand, and that cannot go.
fn main() {
    let mut a = 1;
    #[cfg(any())]
    a = 2; //~^ ERROR
    #[cfg(any())]
    a + 1; //~^ ERROR
    #[cfg(any())]
    unsafe { a }.b = 1; //~^ ERROR
    #[cfg(any())]
    a as u8 //~^ ERROR
}
