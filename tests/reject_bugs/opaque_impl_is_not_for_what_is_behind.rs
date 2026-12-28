// The impl for `Num` is none for `u8`, though that is behind it. rustc: E0277.
#![feature(type_alias_impl_trait)]
trait Name {}
impl Name for u8 {}
type Num = impl Name;
#[define_opaque(Num)]
fn num() -> Num {
    3u8
}
trait Kind {
    fn kind(&self) -> &str;
}
impl Kind for Num {
    fn kind(&self) -> &str {
        "opaque"
    }
}
fn of<T: Kind>(x: T) -> String {
    x.kind().to_uppercase()
}
fn main() {
    println!("{}", of(num()));
    println!("{}", of(5u8)); //~ ERROR the trait bound `u8: Kind` is not satisfied
}
