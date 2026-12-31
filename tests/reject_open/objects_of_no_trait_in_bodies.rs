trait Bad { fn f<T>(&self, t: T); }
fn main() {
    let _a: Option<&dyn Bad> = None; //~ ERROR E0038
    let _b = |_x: Box<dyn Bad>| (); //~ ERROR E0038
    let _c = std::mem::size_of::<&dyn Bad>(); //~ ERROR E0038
}
