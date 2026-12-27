// A variant with braces, of an enum with arguments, as a value.
enum Struct<const N: usize> {
    Variant { x: [(); N] },
}

impl<const N: usize> Struct<N> {
    fn own() {
        let x = Self::Variant;
    }
}

fn main() {
    let x = Struct::<0>::Variant;
}
