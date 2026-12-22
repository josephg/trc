mod m {
    pub trait A {}
}
use m::Nope as _;
fn main() {}
