// `pub use parser::*` at the root does not bring the private `parser::filter`, not even for the modules in `parser` that see it.
#![allow(warnings)]
mod parser {
    mod converter {
        use super::{marker, Error};
        use crate::*;
        use std::sync::Arc;
        pub struct C {
            pub filters: Vec<Arc<filter::Filter>>,
        }
        pub fn c() -> C {
            let _: Error = Error;
            marker::m();
            C {
                filters: vec![Arc::new(filter::Filter(3))],
            }
        }
    }
    mod filter {
        pub fn convert() -> u8 {
            crate::filter::Filter(1).0
        }
    }
    mod marker {
        pub fn m() {}
    }
    mod text {
        pub use super::filter::convert;
    }
    pub struct Error;
    pub use converter::{c, C};
    pub fn d() -> u8 {
        text::convert()
    }
}
mod text {
    pub mod flatten {
        pub struct B;
    }
    pub struct T;
}
mod tree {
    pub mod filter {
        pub struct Filter(pub u8);
    }
    mod geom {
        pub struct G;
    }
    mod text {
        pub struct Text;
    }
    pub use self::geom::*;
    pub use self::text::*;
}
pub use parser::*;
pub use text::*;
pub use tree::*;
fn main() {
    println!("{} {}", c().filters[0].0, d());
}
