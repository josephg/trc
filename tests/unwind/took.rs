// Also with abort.
// The default one again.
struct D; impl Drop for D { fn drop(&mut self) { println!("D"); } }
fn main() {
    std::panic::set_hook(Box::new(|i| println!("hook: {i} {:?}", i.payload_as_str())));
    println!("{}", std::thread::panicking());
    let _old = std::panic::take_hook();
    let _d = D;
    let v = vec![1, 2];
    println!("{}", v[v.len()]);
}
