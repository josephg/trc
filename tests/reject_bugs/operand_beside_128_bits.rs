// That the right operand has 128 bits says nothing of an open left one.
trait To<T> {
    fn to(self) -> T;
}
impl To<u128> for i32 {
    fn to(self) -> u128 {
        self as u128
    }
}
impl To<u8> for i32 {
    fn to(self) -> u8 {
        self as u8
    }
}
fn product(b: u128) {
    let _ = 3.to() * b; //~ ERROR type annotations needed
}
fn greater(b: u128) {
    let _ = 3.to() > b; //~ ERROR type annotations needed
}
fn main() {
    product(3);
    greater(3);
}
