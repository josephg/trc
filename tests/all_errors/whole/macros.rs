// A place in a macro of this file: each call is an error of its own.
macro_rules! one {
    ($a:expr) => {
        let _: u8 = "a";
        let _ = $a;
    };
}
macro_rules! two { ($a:ident) => { fn $a() { one!(1); } } }
fn first() {
    one!(1);
}
fn second() {
    one!("b");
}
two!(third);
fn main() {
    first();
    second();
    third();
}
