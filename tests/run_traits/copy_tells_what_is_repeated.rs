// Which type an element has is told only by `Copy`, which a repeated one must be.
#[derive(Clone, Default)] struct MaybeCopy<T>(T); impl Copy for MaybeCopy<u8> {}
fn main() { let a = [MaybeCopy::default(); 13]; println!("{}", std::mem::size_of_val(&a)); }
