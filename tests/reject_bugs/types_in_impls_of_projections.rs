// An associated type in an inherent impl is an error, also where the type of the impl has to be found out.
trait Same { type It; }
impl<T> Same for T { type It = T; }
struct Of<T>(T);
impl Of<<u8 as Same>::It> {
    type Inner = u8; //~ ERROR
    const SIZE: usize = 1;
    fn new() -> Self { Of(1) }
}
fn main() {
    Of::<u8>::new();
}
