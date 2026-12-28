// Two forms that the reader of core/body refused, found by tests/door.py: of two bounds of one trait the argument tells
// which is meant, and a float without a type of its own can be cast.
trait Has<T> {
    fn has(&self, what: T) -> u32;
}
struct Both;
impl Has<u8> for Both {
    fn has(&self, what: u8) -> u32 {
        what as u32
    }
}
impl Has<char> for Both {
    fn has(&self, what: char) -> u32 {
        what as u32 + 1000
    }
}
fn second<B: Has<u8> + Has<char>>(b: &B) -> u32 {
    b.has('a')
}
fn first<B: Has<u8> + Has<char>>(b: &B) -> u32 {
    b.has(7u8)
}
fn open_float(i: usize) -> i64 {
    let list = [1.5, -2.25];
    (list[i] * 4.0) as i64 + 1.75 as i64
}
fn narrow() -> f32 {
    let x = 0.1;
    x as f32
}
fn main() {
    assert_eq!((first(&Both), second(&Both)), (7, 1097));
    assert_eq!((open_float(0), open_float(1)), (7, -8));
    assert_eq!(narrow(), 0.1f32);
}
