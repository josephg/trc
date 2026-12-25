use std::mem::DropGuard;
fn main() {
    let _ = DropGuard::new(1, |_| println!("dropped")); //~ ERROR
}
