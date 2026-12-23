// An attribute of the crate in a place where it does nothing must be well formed.
mod a {
    #![feature(3)]
}
fn main() {}
