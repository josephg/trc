// Only the guard of the library itself is meant, also in a `let _` that is allowed.
struct DropGuard(u8);
impl Drop for DropGuard { fn drop(&mut self) { println!("own {}", self.0); } }
fn result() -> Result<std::mem::DropGuard<u8, fn(u8)>, ()> { Ok(std::mem::DropGuard::new(3, |x| println!("in a result {x}"))) }
fn main() {
    let _ = DropGuard(1);
    let _ = result();
    #[allow(let_underscore_drop_guard)]
    let _ = std::mem::DropGuard::new(2, |x| println!("allowed {x}"));
    let _kept = std::mem::DropGuard::new(4, |x| println!("kept {x}"));
    println!("end");
}
