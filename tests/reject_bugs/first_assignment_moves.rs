// The first assignment to `let x;` tells the type, so nothing is lent on there.
struct T(u8);
struct Holder<'t> { of: &'t mut T }
impl<'t> Holder<'t> {
    fn a(&mut self) -> u8 {
        let x;
        x = self.of; //~ ERROR
        x.0
    }
}
fn main() { println!("{}", Holder { of: &mut T(1) }.a()); }
