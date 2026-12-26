// `[T; N]: Bits` with `trait Bits: 'static` says that `T` lives for ever (`get_data` in wgpu-hal).
trait Bits: Copy + 'static {
    fn read(b: &[u8]) -> Self;
}
impl Bits for [u16; 2] {
    fn read(b: &[u8]) -> Self {
        [b[0] as u16, b[1] as u16]
    }
}
fn read_any<T: Bits>(b: &[u8]) -> T {
    T::read(b)
}
fn get<T, const N: usize>(data: &[u8]) -> [T; N]
where
    [T; N]: Bits,
{
    let raw = &data[1..];
    read_any(raw)
}
fn main() {
    println!("{:?}", get::<u16, 2>(&[1, 2, 3]));
}
