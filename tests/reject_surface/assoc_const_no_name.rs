struct S;
impl S {
    const _: () = (); //~ ERROR `const` items in this context need a name
}
fn main() {}
