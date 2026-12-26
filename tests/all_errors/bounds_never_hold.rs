// The bounds of the impl hold for nothing: its fns are read all the same.
pub trait Archive {
    type Archived;
}
pub struct Shelf<'a>(pub &'a u8);
impl<'a> Shelf<'a>
where
    &'a [u8]: Archive,
{
    pub fn put(self) -> u8 {
        self.zorp()
    }
    pub fn got(self) -> u8 {
        self.next()
    }
    pub fn fine(self) -> u8 {
        *self.0
    }
    pub fn text(self) -> u8 {
        "text"
    }
}
fn main() {}
