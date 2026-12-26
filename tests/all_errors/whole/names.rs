// How types are named: closures by where they are, `dyn Fn` as it is written.
fn callable(a: &dyn FnMut((u8, u8))) {
    let _: [u8; 2] = [a];
}
fn copied<T: Copy>(_: T) {}
fn mapped() {
    let _: Option<u8> = Some(|| 1).map(|f| f);
    // What a closure holds is not known beside another error.
    let text = String::new();
    copied(move || text);
}
fn main() {}
