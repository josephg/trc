trait Lend {
    type Item<'a, 'b>; //~ ERROR
    fn next<'l, 'm>(&'m mut self, x: &'l u8) -> Self::Item<'l, 'm>;
}
fn main() {}
