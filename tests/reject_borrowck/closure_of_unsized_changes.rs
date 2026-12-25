// E0501
fn both<T: ?Sized + AsMut<[u8]>>(s: &mut T) {
    let mut c = || s.as_mut()[0] = 1;
    s.as_mut()[0] = 2; //~ ERROR
    c();
}
fn main() { both::<[u8]>(&mut [1]); }
