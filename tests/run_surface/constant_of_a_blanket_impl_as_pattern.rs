trait Named { const N: usize; }
impl<T> Named for T { const N: usize = 10; }
fn is_it<T>(a: usize) -> bool {
    match a {
        <T as Named>::N => true,
        _ => false,
    }
}
fn main() {
    assert_eq!((is_it::<u8>(10), is_it::<u8>(9)), (true, false));
}
