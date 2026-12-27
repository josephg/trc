// Attributes are looked at as a whole also where a `cfg` cuts out what they are in.
#[cfg(any())]
mod a {
    #[(inline)] //~ ERROR expected identifier, found `(`
    fn f() {}
}
fn main() {}
