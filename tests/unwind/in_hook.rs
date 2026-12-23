// flags: -C panic=unwind
fn main() {
    std::panic::set_hook(Box::new(|i| { println!("hook {}", i.location().unwrap().line()); let v: Vec<u8> = vec![]; println!("{}", v[0]); }));
    let _ = std::panic::catch_unwind(|| panic!("a"));
    println!("not here");
}
