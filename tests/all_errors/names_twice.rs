//! Behind a name that is defined twice rustc looks at names only, and tells all of those.
struct S;
struct S;
struct S;
struct Field {
    a: Missing,
}
use nothing::x;

mod outer {
    pub mod inner {
        pub struct Deep;
    }
}
mod uses {
    use crate::outer::inner::{self, Deep, self};
}
mod defines {
    use crate::outer::inner::Deep;
    struct Deep;
}

impl Vec<u8> {}
fn main() {
    let _x: u8 = "a";
    missing();
}
