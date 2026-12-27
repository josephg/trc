// A fn calls a method of its own `Holder<impl Sized>`, whose impl is for one argument. That this is the one comes to
// light only when the call is looked at again.
struct Holder<T>(T);
impl Holder<u32> {
    fn twice(&self) -> u32 { self.0 * 2 }
}
fn number(again: bool) -> Holder<impl Sized> {
    if again {
        println!("{}", number(false).twice());
    }
    Holder(21u32)
}
fn main() {
    number(true);
}
