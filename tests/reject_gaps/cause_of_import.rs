//! An import that finds nothing only because another one does is not told of.
use inner::missing;
mod inner {
    pub use crate::other::missing; //~ ERROR unresolved import
}
mod other {}
use missing::deeper;
fn main() { missing(); deeper(); }
