// Which name of a path is not there.
mod inner {
    pub mod deep {}
}
use inner::deep::missing;
use inner::missing_too as other;
use inner::nowhere::anything;
use unknown::anything as another;
fn main() {}
