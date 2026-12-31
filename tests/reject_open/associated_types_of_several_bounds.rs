trait V { type Color; }
trait B { type Color; }
fn a<C: V + B>(_: C::Color) {} //~ ERROR E0221
trait T1 {}
trait My: std::str::FromStr {
    type Err: T1;
    fn test() {
        let _: Self::Err; //~ ERROR E0221
    }
}
fn main() {}
