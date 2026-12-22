trait A {
    type T;
}
impl A for u8 {
    type T = <u16 as A>::T;
}
impl A for u16 {
    type T = <u8 as A>::T;
}
fn main() {}
