fn call(f: for<'a> fn(u8) -> &'a u8) -> u8 { //~ ERROR return type references lifetime `'a`
    *f(1)
}
fn main() { call(|_| &1); }
