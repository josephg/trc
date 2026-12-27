// The supertrait of an object is applied to an opaque type, which is not `Self`.
#![feature(type_alias_impl_trait)]
type Hidden = impl Copy + std::fmt::Debug;
trait Gives<T> {
    fn give(&self) -> T;
}
trait Named: Gives<Hidden> {
    fn name(&self) -> &str;
}
struct Seven;
#[define_opaque(Hidden)]
fn hidden() -> Hidden {
    7u8
}
impl Gives<Hidden> for Seven {
    fn give(&self) -> Hidden {
        hidden()
    }
}
impl Named for Seven {
    fn name(&self) -> &str {
        "seven"
    }
}
fn upcast(x: &dyn Named) -> &dyn Gives<Hidden> {
    x
}
fn main() {
    let named: &dyn Named = &Seven;
    println!("{} {:?}", named.name(), upcast(named).give());
}
