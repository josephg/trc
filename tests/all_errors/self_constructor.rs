// `Self` as a constructor with arguments of its own.
struct Gcm<E>(E);

impl<E> Gcm<E> {
    fn new(e: E) -> Self {
        Self::<E>(e)
    }
}

fn main() {
    let _ = Gcm::new(1u8).0;
}
