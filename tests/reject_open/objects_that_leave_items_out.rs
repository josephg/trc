trait It { type A; type B; }
trait Sub: It<A = u8> {}
fn main() {
    let _a: Option<&dyn It> = None; //~ ERROR E0191
    let _b: Option<Box<dyn Iterator>> = None; //~ ERROR E0191
    let _c = |_x: &dyn It<A = u8>| (); //~ ERROR E0191
    let _d = None::<&dyn It<A = u8, B = u8>>;
    let _e = std::mem::size_of::<&dyn It>(); //~ ERROR E0191
    let _f: Option<Box<dyn Iterator<Item = u8>>> = None;
    let _g: Option<&dyn Sub> = None; //~ ERROR E0191
    let _h: Option<&dyn Fn(u8)> = None;
}
