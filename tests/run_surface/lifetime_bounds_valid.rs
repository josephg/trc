// Bounds of impls that have only lifetimes as parameters: `&'a [u8]: Archive` may hold for no type at all, and what
// is in the impl takes it for granted.
pub trait Archive {
    type Archived;
}
pub struct Archived<'a>
where
    &'a [u8]: Archive,
{
    pub bytes: <&'a [u8] as Archive>::Archived,
}
pub struct Shelf<'a>(pub &'a u8);
impl<'a> Shelf<'a>
where
    &'a [u8]: Archive,
{
    pub fn put(self, _: Archived<'a>) -> u8 {
        *self.0
    }
}
pub trait Store {
    type Kept;
    fn keep(self, kept: Self::Kept) -> u8;
}
impl<'a> Store for Shelf<'a>
where
    &'a [u8]: Archive,
{
    type Kept = Archived<'a>;
    fn keep(self, kept: Self::Kept) -> u8 {
        self.put(kept)
    }
}

// The same where they do hold.
pub trait Known {
    fn len(&self) -> usize;
}
impl Known for &[u8] {
    fn len(&self) -> usize {
        <[u8]>::len(self)
    }
}
pub struct Of<'a>(&'a [u8]);
pub trait Count {
    type Out;
    fn count(&self) -> Self::Out;
}
impl<'a> Count for Of<'a>
where
    &'a [u8]: Known,
{
    type Out = usize;
    fn count(&self) -> Self::Out {
        Known::len(&self.0)
    }
}

fn main() {
    println!("{}", Of(b"four").count());
}
