// Attributes are looked at as a whole also where a `cfg` cuts out what they are in.
#[cfg(any())]
mod a {
    #[unsafe(naked) x] //~ ERROR expected `]`, found `x`
    fn f() {}
}
fn main() {}
