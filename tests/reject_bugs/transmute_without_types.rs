// Declared by the program, and without its two types. rustc only survives this if the feature is not on.
fn main() {
    transmute(); //~ ERROR
}
#[rustc_intrinsic] //~ ERROR
unsafe fn transmute() {}
