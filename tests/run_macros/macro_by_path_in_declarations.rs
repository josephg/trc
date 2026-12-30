// A macro that is called by a path, in the types of declarations: aliases, fields, signatures, headers and bounds.
mod inner {
    pub mod types {
        macro_rules! Pick {
            (,) => { u8 };
            (;) => { u16 };
            ($t:ty) => { Vec<$t> };
        }
        pub(crate) use Pick;
    }
}
use inner::types;
type Pair<T = u8> = (T, inner::types::Pick![,], Option<crate::inner::types::Pick![;]>);
struct Holds<T: Into<Option<u8>>=types::Pick![,]>(types::Pick!(T), Pair);
trait Of<T> {
    fn of(&self) -> T;
}
impl Of<types::Pick![;]> for types::Pick!(u8) {
    fn of(&self) -> types::Pick![;] {
        self.len() as u16
    }
}
fn sum<T: Of<inner::types::Pick![;]>>(all: &T, more: types::Pick![,]) -> types::Pick![;] {
    all.of() + more as u16
}
fn main() {
    let holds: Holds = Holds(vec![1, 2, 3], (4, 5, Some(600)));
    println!("{} {:?} {}", holds.0.len(), holds.1, sum(&holds.0, 7));
}
