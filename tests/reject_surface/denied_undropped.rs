fn main() {
    let a = std::mem::ManuallyDrop::new(String::new());
    drop(a); //~ ERROR
}
