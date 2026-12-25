// What a macro takes and throws away has to be Rust.
macro_rules! gone { ($($x:item)*) => {} }
gone! {
    fn fine() {}
    trait T { fn bar(c self) } //~ ERROR
}
fn main() {}
