struct A<const N: usize>;
fn in_args<'a>(_: &'a u8) {
    let _ = A::<{ let _: &'a (); 3 }>; //~ ERROR
}
fn in_repeat<'a>(_: &'a u8) {
    [(); (|_: &'a u8| (), 0).1]; //~ ERROR
}
fn main() {}
