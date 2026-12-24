trait Lend {
    type Item<'a>; //~ ERROR
    fn next(&mut self) -> Option<Self::Item<'_>>;
    fn other<'l>(&'l self, n: u8) -> Self::Item<'l> { let _ = n; loop {} }
}
fn main() {}
