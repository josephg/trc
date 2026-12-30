// edition: 2018
// The panic of editions before 2021: a message alone is no format, and may be any value.
fn t(f: fn()) { let r = std::panic::catch_unwind(f).unwrap_err(); println!("{:?} {:?} {:?}", r.downcast_ref::<&str>(), r.downcast_ref::<String>(), r.downcast_ref::<i32>()); }
const fn k(x: u8) -> u8 { if x == 0 { panic!("zero {}") } x }
const Q: u8 = k(3);
fn main() {
    std::panic::set_hook(Box::new(|p| println!("hook {}", p)));
    t(|| panic!("plain {} text")); t(|| panic!(String::from("s"))); t(|| panic!(7i32)); t(|| panic!("a {}", std::process::id() * 0)); t(|| unreachable!("u {}")); t(|| unreachable!("v {}", std::process::id() * 0));
    t(|| { let m = "msg"; panic!(m) }); t(|| assert!(1 == 2, "as {}")); t(|| assert!(1 == 2)); t(|| panic!(concat!("x", 1))); t(|| panic!());
    println!("{}", Q);
}
