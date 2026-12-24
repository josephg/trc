fn main() {
    let mut a = std::mem::ManuallyDrop::new(String::new());
    unsafe { std::ptr::drop_in_place(&raw mut a); } //~ ERROR
}
