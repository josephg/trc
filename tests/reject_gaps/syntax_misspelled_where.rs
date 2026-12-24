fn code<T>() -> u8
wheree //~ ERROR
    T: Copy,
{
    0
}
fn main() {}
