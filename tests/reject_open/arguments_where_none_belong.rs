struct G<E>(E);
impl<E> G<E> {
    fn new(e: E) -> Self {
        Self::<E>(e) //~ ERROR E0109
    }
}
type Alias<T> = Option<T>;
fn main() {
    let _ = Option::None::<u8>;
    let _ = Alias::<u8>::None;
    let _ = Alias::None::<u8>; //~ ERROR E0109
    let c = ();
    c::<()>; //~ ERROR E0109
}
