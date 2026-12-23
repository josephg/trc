// Also with abort.
// The hook without unwinding, for a program that ends.
struct D; impl Drop for D { fn drop(&mut self) { println!("D"); } }
fn main() {
    std::panic::set_hook(Box::new(|i| println!("hook: {i} {:?}", i.payload_as_str())));
    println!("{}", std::thread::panicking());
    let _d = D;
    let v = vec![1, 2];
    println!("{}", v[v.len()]);
}
