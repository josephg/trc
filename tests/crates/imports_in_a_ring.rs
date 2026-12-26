//@ lp.rs
pub mod path {
    #[derive(Debug)]
    pub struct Path;
}
pub use path::*;
#[derive(Debug)]
pub enum Side {
    Positive,
    Negative,
}
pub struct EndpointId;
pub mod geom {
    pub struct Pt;
}
pub mod math {
    pub use crate::geom::Pt;
}
//@ main.rs: lp
// Globs of modules that import by a path through the renamed library, and an import that hides what one of the globs brings.
pub use lp as path;
mod ev {
    use crate::fill::is_after;
    use crate::math::Pt;
    use crate::path::EndpointId;
    pub fn q(_: Pt, _: EndpointId) -> bool {
        is_after()
    }
}
mod fill {
    use crate::ev::*;
    use crate::math::*;
    use crate::mono::*;
    #[derive(Debug, Clone, Copy)]
    pub(crate) enum Side {
        Left,
        Right,
    }
    pub fn is_after() -> bool {
        matches!(Side::Left, Side::Left) && m(Side::Right)
    }
}
mod mono {
    use crate::fill::{is_after, Side};
    pub fn m(s: Side) -> bool {
        matches!(s, Side::Right) || is_after()
    }
}
mod stroke {
    use crate::path::EndpointId;
    use crate::{Order, Side};
    pub fn s() -> Side {
        let _ = (EndpointId, Order);
        Side::Positive
    }
}
pub use crate::ev::*;
pub use crate::fill::*;
pub use crate::path::geom;
pub use crate::path::math;
use crate::path::EndpointId;
pub use crate::path::Side;
pub use crate::stroke::*;
pub struct Order;
fn main() {
    println!("{:?} {} {:?}", s(), is_after(), Side::Negative);
    let _ = EndpointId;
}
//@ expected
Positive true Negative
