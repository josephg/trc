trait A {
    const N: u8;
    const M: u8 = Self::N + 200;
}
impl A for u8 {
    const N: u8 = 100;
}
fn main() {
    let x = <u8 as A>::M;
}
